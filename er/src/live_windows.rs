#![cfg(windows)]
use crate::live_flags::{self,Flags,ReadMemory};
use std::{ffi::c_void,io,mem::{size_of,zeroed},path::Path,time::{Duration,SystemTime}};
type Handle=*mut c_void;
const INVALID:Handle=-1isize as Handle;
#[repr(C)] struct FileTime{low:u32,high:u32}
#[repr(C)] struct ProcessEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,pri:i32,flags:u32,name:[u16;260]}
#[repr(C)] struct ModuleEntry{size:u32,id:u32,pid:u32,global:u32,proc_count:u32,base:*mut u8,len:u32,module:Handle,name:[u16;256],path:[u16;260]}
#[link(name="kernel32")]
extern "system"{
 fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->Handle;
 fn Process32FirstW(h:Handle,e:*mut ProcessEntry)->i32;fn Process32NextW(h:Handle,e:*mut ProcessEntry)->i32;
 fn Module32FirstW(h:Handle,e:*mut ModuleEntry)->i32;fn Module32NextW(h:Handle,e:*mut ModuleEntry)->i32;
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->Handle;
 fn CloseHandle(h:Handle)->i32;
 fn ReadProcessMemory(h:Handle,address:*const c_void,b:*mut c_void,n:usize,got:*mut usize)->i32;
 fn QueryFullProcessImageNameW(h:Handle,flags:u32,name:*mut u16,size:*mut u32)->i32;
 fn GetExitCodeProcess(h:Handle,code:*mut u32)->i32;
 fn GetProcessTimes(h:Handle,creation:*mut FileTime,exit:*mut FileTime,kernel:*mut FileTime,user:*mut FileTime)->i32;
}
struct Owned(Handle);impl Drop for Owned{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn name(s:&[u16])->String{String::from_utf16_lossy(&s[..s.iter().position(|&x|x==0).unwrap_or(s.len())])}
fn snapshot(flags:u32,pid:u32)->Result<Owned,String>{let h=unsafe{CreateToolhelp32Snapshot(flags,pid)};if h==INVALID||h.is_null(){Err(io::Error::last_os_error().to_string())}else{Ok(Owned(h))}}
fn game_pid()->Result<Option<u32>,String>{
 let h=snapshot(2,0)?;let mut e:ProcessEntry=unsafe{zeroed()};e.size=size_of::<ProcessEntry>() as u32;
 let mut yes=unsafe{Process32FirstW(h.0,&mut e)};let mut game=None;
 while yes!=0{let n=name(&e.name).to_ascii_lowercase();
  if n.contains("easyanticheat")||n=="start_protected_game.exe"{return Err("Античит активен; автосчёт только офлайн".into())}
  if n=="eldenring.exe"{if game.replace(e.pid).is_some(){return Err("Обнаружено несколько процессов Elden Ring".into())}}
  yes=unsafe{Process32NextW(h.0,&mut e)};
 }Ok(game)
}
fn module(pid:u32)->Result<u64,String>{
 let h=snapshot(8|16,pid)?;let mut e:ModuleEntry=unsafe{zeroed()};e.size=size_of::<ModuleEntry>() as u32;
 let mut yes=unsafe{Module32FirstW(h.0,&mut e)};
 while yes!=0{if name(&e.name).eq_ignore_ascii_case("eldenring.exe"){return Ok(e.base as u64)}
  yes=unsafe{Module32NextW(h.0,&mut e)};
 }Err("Модуль игры ещё не загружен".into())
}
// FILETIME counts 100ns since 1601. Convert without multiplying the entire
// u64 into nanoseconds (which can overflow) and reject missing/pre-Unix data.
fn creation_system_time(raw:FileTime)->Option<SystemTime>{
 let ticks=((u64::from(raw.high)<<32)|u64::from(raw.low)).checked_sub(116_444_736_000_000_000)?;
 SystemTime::UNIX_EPOCH.checked_add(Duration::new(ticks/10_000_000,((ticks%10_000_000)*100) as u32))
}
pub struct Game {h:Owned,pub base:u64,pub pid:u32}
impl Game {
 pub fn current_pid()->Result<Option<u32>,String>{game_pid()}
 pub fn connect()->Result<Option<Self>,String>{
  let Some(pid)=game_pid()?else{return Ok(None)};let base=module(pid)?;
  let raw=unsafe{OpenProcess(0x410,0,pid)};if raw.is_null(){return Err(io::Error::last_os_error().to_string())}
  let h=Owned(raw);let mut path=vec![0u16;32768];let mut len=path.len() as u32;
  if unsafe{QueryFullProcessImageNameW(h.0,0,path.as_mut_ptr(),&mut len)}==0{return Err("Не удалось определить путь игры".into())}
  let path=String::from_utf16_lossy(&path[..len as usize]);
  if !Path::new(&path).file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case("eldenring.exe")){return Err("Неизвестный процесс".into())}
  let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
  if crate::sha256::hex_reader(file).map_err(|e|e.to_string())?!=live_flags::EXE_HASH{return Err("Версия Elden Ring не проверена".into())}
  if game_pid()?!=Some(pid){return Err("Offline process changed during verification".into())}
  Ok(Some(Self{h,base,pid}))
 }
 /// Read process metadata from the already-open read-only/query handle.
 pub fn creation_time(&self)->Option<SystemTime>{
  let(mut created,mut exited,mut kernel,mut user)=(FileTime{low:0,high:0},FileTime{low:0,high:0},FileTime{low:0,high:0},FileTime{low:0,high:0});
  if unsafe{GetProcessTimes(self.h.0,&mut created,&mut exited,&mut kernel,&mut user)}==0{return None}
  creation_system_time(created)
 }
 pub fn allowed(&self)->bool{game_pid().ok().flatten()==Some(self.pid)}
 pub fn running(&self)->bool{let mut code=0;unsafe{GetExitCodeProcess(self.h.0,&mut code)!=0&&code==259}}
 pub fn flags(&self)->Option<Flags>{Flags::open(self,self.base)}
 pub fn gauges(&self)->Option<Vec<(u32,u64)>>{live_flags::active_gauges(self,self.base)}
 pub fn player_instance(&self)->Option<u64>{live_flags::player_instance(self,self.base)}
 pub fn character_identity(&self)->Option<crate::live_identity::Identity>{crate::live_identity::identity(self,self.base)}
 // Game::connect has already verified the exact executable hash and the
 // offline process guard. No new access rights, injection or game writes.
 pub fn native_deaths(&self)->Option<(crate::live_identity::Identity,u32)>{crate::live_identity::native_deaths(self,self.base)}
}
impl ReadMemory for Game{
 fn bytes(&self,a:u64,n:usize)->Option<Vec<u8>>{
  if !(0x10000..0x800000000000).contains(&a)||n==0||n>4096{return None}
  let mut b=vec![0u8;n];let mut got=0;
  let ok=unsafe{ReadProcessMemory(self.h.0,a as *const c_void,b.as_mut_ptr().cast(),n,&mut got)};
  (ok!=0&&got==n).then_some(b)
 }
}



#[cfg(test)]mod creation_tests{
 use super::*;
 fn ft(v:u64)->FileTime{FileTime{low:v as u32,high:(v>>32)as u32}}
 #[test]fn cold_filetime_conversion_uses_100ns_units_without_overflow(){
  const EPOCH:u64=116_444_736_000_000_000;
  assert_eq!(creation_system_time(ft(0)),None);assert_eq!(creation_system_time(ft(EPOCH-1)),None);
  assert_eq!(creation_system_time(ft(EPOCH)),Some(SystemTime::UNIX_EPOCH));
  assert_eq!(creation_system_time(ft(EPOCH+17_000_000_000_000_005)),SystemTime::UNIX_EPOCH.checked_add(Duration::new(1_700_000_000,500)));
 }
}

#[cfg(test)]mod creation_handle_abi_test{
 use super::*;
 #[test] fn cold_query_creation_time_from_own_readonly_handle(){
  let pid=std::process::id();let raw=unsafe{OpenProcess(0x410,0,pid)};assert!(!raw.is_null());
  let game=Game{h:Owned(raw),base:0,pid};let created=game.creation_time().expect("own process creation time");
  assert!(SystemTime::now().duration_since(created).unwrap()<Duration::from_secs(3600));
 }
}
