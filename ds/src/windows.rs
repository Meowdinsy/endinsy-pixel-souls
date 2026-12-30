//! x64 Windows read-only diagnostic, using documented Kernel32 APIs only.
use endinsy_pixel_souls::diff::{Snapshot,Experiment};
use std::ffi::c_void;
use std::io::{self,Write};
use std::mem::{size_of,zeroed};
use std::path::Path;
use endinsy_pixel_souls::flags::{self,FlagLayout,ReadMemory};
type Handle = *mut c_void;
const PROCESS_QUERY_INFORMATION:u32=0x0400;
const PROCESS_VM_READ:u32=0x0010;
const MEM_COMMIT:u32=0x1000;
const MEM_PRIVATE:u32=0x20000;
const PAGE_GUARD:u32=0x100;
const BLOCK:usize=64*1024;
#[repr(C)]
struct MemoryBasicInformation {
    base_address:*mut c_void,
    allocation_base:*mut c_void,
    allocation_protect:u32,
    partition_id:u16,
    region_size:usize,
    state:u32,
    protect:u32,
    kind:u32,
}
#[link(name="kernel32")]
extern "system" {
    fn OpenProcess(access:u32, inherit:i32, pid:u32)->Handle;
    fn CloseHandle(handle:Handle)->i32;
    fn QueryFullProcessImageNameW(handle:Handle,flags:u32,name:*mut u16,size:*mut u32)->i32;
    fn GetExitCodeProcess(handle:Handle, exit_code:*mut u32)->i32;
    fn GetProcessTimes(handle:Handle,creation:*mut u64,exit:*mut u64,kernel:*mut u64,user:*mut u64)->i32;
    fn VirtualQueryEx(handle:Handle,address:*const c_void,buffer:*mut MemoryBasicInformation,length:usize)->usize;
    fn ReadProcessMemory(handle:Handle,address:*const c_void,buffer:*mut c_void,size:usize,read:*mut usize)->i32;
}
struct Process(Handle, String);
impl Drop for Process {
    fn drop(&mut self){unsafe{CloseHandle(self.0);}}
}
impl Process {
    fn open(pid:u32)->io::Result<Self>{Self::open_for(pid,false)}
    fn open_for(pid:u32,ds3:bool)->io::Result<Self>{
        let h=unsafe{OpenProcess(PROCESS_QUERY_INFORMATION|PROCESS_VM_READ,0,pid)};
        if h.is_null(){return Err(io::Error::last_os_error());}
        let mut p=Self(h,String::new());
        let mut path=vec![0u16;32768];
        let mut len=path.len() as u32;
        if unsafe{QueryFullProcessImageNameW(h,0,path.as_mut_ptr(), &mut len)}==0 {
            return Err(io::Error::last_os_error());
        }
        let path=String::from_utf16_lossy(&path[..len as usize]);
        let name=Path::new(&path).file_name().and_then(|n|n.to_str()).unwrap_or("");
        if !name.eq_ignore_ascii_case(if ds3{"DarkSoulsIII.exe"}else{"DarkSoulsRemastered.exe"}) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,"Only selected Dark Souls game is supported"));
        }
        p.1=path;
        Ok(p)
    }
    fn running(&self)->bool {
        let mut code=0;
        unsafe{GetExitCodeProcess(self.0,&mut code)!=0 && code==259}
    }
    fn capture(&self,limit:usize,baseline:Option<&[(usize,usize)]>)->io::Result<Snapshot> {
        if !self.running(){return Err(io::Error::new(io::ErrorKind::NotConnected,"Game exited"));}
        let mut out=Snapshot::new();
        let mut total=0usize;
        let mut failed=0usize;
        let mut truncated=false;
        if let Some(regions)=baseline {
            for &(address,len) in regions {
                if let Some(bytes)=self.read(address,len){total+=len;out.insert(address,bytes);}
                else {failed+=1;}
            }
        } else {
            let mut cursor=0usize;
            while cursor<0x0000_8000_0000_0000usize {
                let mut mbi:MemoryBasicInformation=unsafe{zeroed()};
                let n=unsafe{VirtualQueryEx(self.0,cursor as *const c_void,&mut mbi,size_of::<MemoryBasicInformation>())};
                if n!=size_of::<MemoryBasicInformation>(){break;}
                let addr=mbi.base_address as usize;
                let Some(end)=addr.checked_add(mbi.region_size) else{break;};
                if end<=cursor{break;}
                // Non-executable private committed pages, readable/writable, no guard.
                if mbi.state==MEM_COMMIT && mbi.kind==MEM_PRIVATE && mbi.protect&PAGE_GUARD==0 && matches!(mbi.protect&0xff,0x04|0x08) {
                    let mut pos=addr;
                    while pos<end {
                        if total>=limit{truncated=true;break;}
                        let len=BLOCK.min(end-pos).min(limit-total);
                        if let Some(bytes)=self.read(pos,len){total+=len;out.insert(pos,bytes);}
                        else {failed+=1;}
                        pos+=len;
                    }
                    if truncated{break;}
                }
                cursor=end;
            }
        }
        if !self.running(){return Err(io::Error::new(io::ErrorKind::NotConnected,"Game exited during capture"));}
        println!("Captured {:.1} MiB in {} blocks; {} unavailable blocks.",total as f64/1048576.,out.len(),failed);
        if truncated {println!("Coverage limit reached; absence of candidates is not proof of no flag.");}
        if out.is_empty(){return Err(io::Error::new(io::ErrorKind::InvalidData,"No readable memory blocks"));}
        Ok(out)
    }
    fn read(&self,address:usize,len:usize)->Option<Vec<u8>> {
        let mut bytes=vec![0u8;len]; let mut read=0usize;
        let ok=unsafe{ReadProcessMemory(self.0,address as *const c_void,bytes.as_mut_ptr().cast(),len,&mut read)};
        if ok!=0 && read==len {Some(bytes)}else{None}
    }
}
pub fn run(pid:u32,limit_mib:usize)->Result<(),Box<dyn std::error::Error>> {
    if !(16..=512).contains(&limit_mib){return Err("Use 16..=512 MiB".into());}
    let process=Process::open(pid)?;
    println!("DS1 read-only diagnostic. Keep game offline, do not use during streaming.");
    println!("Commands: base (before fight), control (idle/movement/death before victory; at least twice), victory, verify, quit.");
    println!("Only candidates for this launch; no verified flags and no changes to game.");
    let mut exp:Option<Experiment>=None;
    let mut regions=Vec::new();
    let mut controls=0;
    let stdin=io::stdin();
    loop {
        print!("> ");io::stdout().flush()?;
        let mut line=String::new();
        if stdin.read_line(&mut line)?==0{break;}
        match line.trim(){
            "quit"|"q"=>break,
            "base"=>{
                let snap=process.capture(limit_mib*1024*1024,None)?;
                regions=snap.iter().map(|(&a,b)|(a,b.len())).collect();
                exp=Some(Experiment::new(snap));controls=0;
                println!("Baseline saved in RAM.");
            }
            "control"|"victory"|"verify"=>{
                let Some(x)=exp.as_mut() else{println!("Capture base first.");continue;};
                let cmd=line.trim();
                if cmd=="victory" && controls<2 {println!("At least two controls required.");continue;}
                let s=process.capture(limit_mib*1024*1024,Some(&regions))?;
                let result=match cmd {
                    "control"=>x.control(&s).map(|_|{controls+=1;}),
                    "victory"=>x.victory(&s),
                    _=>x.verify(&s),
                };
                match result {
                    Ok(())=>if let Some(count)=x.count(){println!("Candidate bits: {count} (not verified flags).");
                        for (address,bit) in x.candidates(50){println!("0x{address:x} bit {bit}");}
                    } else {println!("Control captures: {controls}");},
                    Err(e)=>println!("{e}"),
                }
            }
            _=>println!("Unknown command."),
        }
    }
    Ok(())
}

#[repr(C)]
struct ModuleEntry{
    size:u32,module_id:u32,process_id:u32,global_usage:u32,process_usage:u32,
    base:*mut u8,base_size:u32,module:Handle,name:[u16;256],path:[u16;260],
}
#[link(name="kernel32")]
extern "system"{
    fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->Handle;
    fn Module32FirstW(snapshot:Handle,entry:*mut ModuleEntry)->i32;
    fn Module32NextW(snapshot:Handle,entry:*mut ModuleEntry)->i32;
}
struct SnapshotHandle(Handle);
impl Drop for SnapshotHandle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn base_address(pid:u32)->io::Result<u64>{base_address_for(pid,false)}
fn base_address_for(pid:u32,ds3:bool)->io::Result<u64>{
    let h=unsafe{CreateToolhelp32Snapshot(0x8|0x10,pid)};
    if h as isize == -1 || h.is_null(){return Err(io::Error::last_os_error());}
    let h=SnapshotHandle(h);
    let mut entry:ModuleEntry=unsafe{zeroed()};
    entry.size=size_of::<ModuleEntry>() as u32;
    let mut ok=unsafe{Module32FirstW(h.0,&mut entry)};
    while ok!=0{
        let end=entry.name.iter().position(|&x|x==0).unwrap_or(entry.name.len());
        let name=String::from_utf16_lossy(&entry.name[..end]);
        if name.eq_ignore_ascii_case(if ds3{"DarkSoulsIII.exe"}else{"DarkSoulsRemastered.exe"})&&entry.process_id==pid{
            if entry.base_size<(if ds3{0x477fdbf}else{0x1c7c600}){return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid module size"));}
            return Ok(entry.base as u64);
        }
        ok=unsafe{Module32NextW(h.0,&mut entry)};
    }
    Err(io::Error::new(io::ErrorKind::NotFound,"Game module unavailable"))
}
impl ReadMemory for Process{
    fn bytes(&self,address:u64,size:usize)->Option<Vec<u8>>{
        if !(0x10000..0x0000_8000_0000_0000).contains(&address)||size>64||size==0{return None;}
        self.read(usize::try_from(address).ok()?,size)
    }
}
pub fn flags_run(pid:u32, watch:bool, mapping:Option<&endinsy_pixel_souls::placements::Mapping>)->Result<(),Box<dyn std::error::Error>>{
    use std::{collections::BTreeMap,time::Duration};
    let process=Process::open(pid)?;
    let path=Path::new(&process.1);
    let size=std::fs::metadata(path)?.len();
    if size>128*1024*1024{return Err("Unexpected game executable size".into());}
    let hash=endinsy_pixel_souls::sha256::hex_reader(std::fs::File::open(path)?)?;
    if hash!=flags::EXPECTED_HASH{return Err(format!("Unsupported executable hash: {hash}").into());}
    let base=base_address(pid)?;
    // Verify the live flag-reader entry still matches the expected read-only accessor.
    // 48 8b 0d 49 6e 78 01 = RIP-relative pointer load in the installed executable.
    if process.bytes(base+0x4f57a0,7).as_deref()!=Some(&[0x48,0x8b,0x0d,0x49,0x6e,0x78,0x01]){
        return Err("In-memory game version does not match profile; refusing to guess".into());
    }
    println!("Verified DS1 executable fingerprint. Read-only research flags; no automatic win claims.");
    let mut last:BTreeMap<u32,Option<bool>>=BTreeMap::new();
    let mut baseline=true;
    loop{
        if !process.running(){return Err("Game exited; tracking stopped".into());}
        let mut sample=None;
        if let Some(layout)=FlagLayout::from_memory(&process,base){
            let next:BTreeMap<_,_>=flags::RESEARCH_FLAGS.iter().map(|&id|(id,layout.read(&process,id))).collect();
            if layout.coherent(&process){sample=Some(next);}
        }
        if let Some(next)=sample{
            for (&id,&val) in &next{
                if baseline||last.get(&id)!=Some(&val){
                    let label=match val{Some(true)=>"SET",Some(false)=>"clear",None=>"unavailable"};
                    println!("{} flag {id}: {label}",if baseline{"baseline"}else{"change"});
                }
            }
            if let Some(map)=mapping {
                if baseline || last!=next {
                    let (confirmed,candidates,unknown)=endinsy_pixel_souls::placements::summary(map,|id|next.get(&id).copied().flatten());
                    println!("Selected seed {}: {confirmed} verified-arena flags set; {candidates} exploratory flags set; {unknown} unavailable; {} arenas",map.seed,map.arenas.len());
                    for a in &map.arenas {
                        if next.get(&a.flag)==Some(&Some(true)){
                            println!("  {}: {} (#{}), {}{}",a.destination,a.first.name,a.first.source,if a.observed{"observed flag"}else{"candidate flag"},if a.branches.is_empty(){""}else{"; second phase unresolved"});
                        }
                    }
                }
            }
            baseline=false;last=next;
        }else{
            if !baseline||!watch{println!("Game data unavailable; no victory inferred.");}
            baseline=true;last.clear();
        }
        if !watch{break;}
        io::stdout().flush()?;
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

/// Retained read-only process binding for the local UI. Never opens write access.
pub struct UiReader { process:Process,base:u64,ds3:bool,aliases:std::collections::BTreeMap<u32,u32> }
impl UiReader {
 pub fn open_for(pid:u32,ds3:bool,random:bool)->Result<Self,String>{
  let process=Process::open_for(pid,ds3).map_err(|e|e.to_string())?;
  let path=Path::new(&process.1);
  if std::fs::metadata(path).map_err(|e|e.to_string())?.len()>128*1024*1024{return Err("Unexpected game size".into());}
  if endinsy_pixel_souls::sha256::hex_reader(std::fs::File::open(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?!=(if ds3{endinsy_pixel_souls::ds3::EXPECTED_HASH}else{flags::EXPECTED_HASH}){return Err("Unsupported game version".into());}
  let base=base_address_for(pid,ds3).map_err(|e|e.to_string())?;
  if !ds3&&process.bytes(base+0x4f57a0,7).as_deref()!=Some(&[0x48,0x8b,0x0d,0x49,0x6e,0x78,0x01]){return Err("Game version mismatch".into());}
  let aliases=if ds3&&random{path.parent().map(|p|endinsy_pixel_souls::ds3_events::load(&p.join("mod").join("randomizer").join("event"))).unwrap_or_default()}else{Default::default()};
  Ok(Self{process,base,ds3,aliases})
 }
 pub fn is_running(&self)->bool{self.process.running()}
 /// Exact active player object at GameDataMan+0x10 (DSR live and
 /// ProfileSummary serializer confirm this; DS3 static class layout matches).
 /// +0x18 is another PlayerGameData object, so scanning for unique vtable
 /// pointers incorrectly rejects valid DSR worlds.
 pub fn character_world_token(&self)->Option<(u64,u64)>{
  if !self.process.running(){return None;}
  let (manager_rva,manager_vt,player_vt)=if self.ds3{(0x47572b8,0x27c3158,0x27c5918)}else{(0x1c8a530,0x13dbf70,0x13dd620)};
  let manager=self.process.u64(self.base+manager_rva)?;
  if self.process.u64(manager)!=Some(self.base+manager_vt)||self.process.u8(manager+0x38)!=Some(1){return None;}
  let player=self.process.u64(manager+0x10)?;
  if self.process.u64(player)!=Some(self.base+player_vt){return None;}
  if self.process.u64(self.base+manager_rva)!=Some(manager)||self.process.u64(manager+0x10)!=Some(player)||self.process.u8(manager+0x38)!=Some(1){return None;}
  Some((manager,player))
 }
 /// Cumulative native death count in GameDataMan. The reader was opened
 /// only for the exact supported game hash and read-only process access;
 /// reject any sample straddling a loaded-world boundary.
 pub fn death_total(&self,token:(u64,u64))->Option<u32>{
  // Exact native getter verified from the two supported executables:
  // RIP-relative load of GameDataMan, DWORD at +0x98, return.
  let (rva,expected)=if self.ds3{(0x596e00,[0x48,0x8b,0x05,0xb1,0x04,0x1c,0x04,0x48,0x85,0xc0,0x74,0x07,0x8b,0x80,0x98,0,0,0,0xc3])}
   else{(0x758a10,[0x48,0x8b,0x05,0x19,0x1b,0x53,0x01,0x48,0x85,0xc0,0x74,0x07,0x8b,0x80,0x98,0,0,0,0xc3])};
  if self.process.bytes(self.base+rva,expected.len()).as_deref()!=Some(&expected)||self.character_world_token()!=Some(token){return None}
  let total=self.process.u32(token.0.checked_add(0x98)?)?;
  if self.character_world_token()!=Some(token)||total>i32::MAX as u32{return None}
  Some(total)
 }
 // Build gate: enable only after actual direct getter validation on DSR A/B.
 pub const DSR_AUTO_SLOT_VERIFIED:bool=true;
 pub fn dsr_raw_character(&self)->Option<(u8,u32,u32,String)>{
  if self.ds3||!Self::DSR_AUTO_SLOT_VERIFIED{return None;}self.dsr_raw_candidate()
 }
 // DS3 exact active slot and occupied summary confirmed in one process
 // through A -> title -> B -> title -> A. NG+ field is static, not live-tested.
 pub const DS3_AUTO_SLOT_VERIFIED:bool=true;
 pub fn automatic_slot_verified(&self)->bool{if self.ds3{Self::DS3_AUTO_SLOT_VERIFIED}else{Self::DSR_AUTO_SLOT_VERIFIED}}
 pub fn raw_character(&self)->Option<(u8,u32,u32,String)>{if self.ds3{self.ds3_raw_character()}else{self.dsr_raw_character()}}
 // All three manager pointers and the save-operation guards belong to
 // the same native observation. Reject title/operation/transient state.
 fn ds3_managers(&self,loaded:u8)->Option<(u64,u64,u64)>{
  if !self.ds3||!Self::DS3_AUTO_SLOT_VERIFIED||!self.process.running(){return None}
  let gdm=self.process.u64(self.base+0x47572b8)?;
  let gm=self.process.u64(self.base+0x475ac00)?;
  let flags=self.process.u64(self.base+0x4752f68)?;
  if self.process.u64(gdm)!=Some(self.base+0x27c3158)||self.process.u64(gm)!=Some(self.base+0x27d89c8)||self.process.u8(gdm+0x38)!=Some(loaded)||self.process.u8(gm+8)!=Some(0)||self.process.u32(gm+0xaec)!=Some(0)||self.process.u8(flags+0x228)!=Some(1){return None}
  if self.process.u64(self.base+0x47572b8)!=Some(gdm)||self.process.u64(self.base+0x475ac00)!=Some(gm)||self.process.u64(self.base+0x4752f68)!=Some(flags){return None}
  Some((gdm,gm,flags))
 }
 fn ds3_active_name(&self,player:u64)->Option<String>{
  let outer=self.process.u64(player+0x7c0)?;let root=self.process.u64(outer)?;let mode=self.process.u32(root+0x10)?;
  let obj=match mode{0=>root.checked_add(0x18)?,1=>root.checked_add(0xc8)?,_=>return None};
  let len=self.process.u64(obj+0x10)?;let cap=self.process.u64(obj+0x18)?;
  if len>16||cap<len||cap>4096{return None}
  let data=if cap<8{obj}else{self.process.u64(obj)?};
  let bytes=self.process.bytes(data,usize::try_from((len+1)*2).ok()?)?;
  let mut words=bytes.chunks_exact(2).map(|w|u16::from_le_bytes([w[0],w[1]])).collect::<Vec<_>>();
  if words.pop()!=Some(0)||words.contains(&0){return None}
  let name=String::from_utf16(&words).ok()?;(!name.chars().any(char::is_control)).then_some(name)
 }
 fn ds3_summary_slot(&self,gdm:u64,slot:u32)->Option<(u64,u32,String)>{
  if slot>=10{return None}
  let summary=self.process.u64(gdm+0x68)?;
  if self.process.u64(summary)!=Some(self.base+0x27c79d8)||self.process.u8(summary+0x10+u64::from(slot))!=Some(1){return None}
  let record=summary+0x20+u64::from(slot)*0x250;
  let generation=self.process.u32(record+0x248)?;if generation>i32::MAX as u32{return None}
  let bytes=self.process.bytes(record,34)?;let mut words=bytes.chunks_exact(2).map(|w|u16::from_le_bytes([w[0],w[1]])).collect::<Vec<_>>();
  let end=words.iter().position(|&w|w==0)?;words.truncate(end);if words.is_empty()||words.len()>16{return None}
  let name=String::from_utf16(&words).ok()?;if name.trim().is_empty()||name.chars().any(char::is_control){return None}
  Some((summary,generation,name))
 }
 fn ds3_raw_candidate(&self)->Option<(u8,u32,u32,String)>{
  let(gdm,gm,flags)=self.ds3_managers(1)?;
  let (manager,player)=self.character_world_token()?;if manager!=gdm{return None}
  let slot=self.process.u32(gm+0xa60)?;let cycle=self.process.u32(gdm+0x78)?;if slot>=10||cycle>999{return None}
  let generation=self.process.u32(player+0x110)?;
  let name=self.ds3_active_name(player)?;let(summary,slot_generation,slot_name)=self.ds3_summary_slot(gdm,slot)?;
  if name!=slot_name||generation!=slot_generation{return None}
  if self.ds3_managers(1)!=Some((gdm,gm,flags))||self.character_world_token()!=Some((gdm,player))||self.process.u32(gm+0xa60)!=Some(slot)||self.process.u32(gdm+0x78)!=Some(cycle)||self.process.u64(gdm+0x68)!=Some(summary)||self.process.u32(player+0x110)!=Some(generation){return None}
  Some((slot as u8,generation,cycle,name))
 }
 pub fn ds3_raw_character(&self)->Option<(u8,u32,u32,String)>{
  let first=self.ds3_raw_candidate()?;if self.ds3_raw_candidate().as_ref()!=Some(&first){return None}Some(first)
 }
 pub fn title_slot_matches(&self,slot:u8,generation:u32,name:&str)->bool{
  if !self.ds3{return self.dsr_title_slot_matches(slot,generation,name)}
  let Some((gdm,gm,flags))=self.ds3_managers(0)else{return false};
  let Some(player)=self.process.u64(gdm+0x10)else{return false};
  if self.process.u64(player)!=Some(self.base+0x27c5918)||self.ds3_active_name(player).as_deref()!=Some("")||self.process.u32(gm+0xa60)!=Some(u32::from(slot)){return false}
  let Some((summary,gen,sname))=self.ds3_summary_slot(gdm,u32::from(slot))else{return false};
  gen==generation&&sname==name&&self.ds3_managers(0)==Some((gdm,gm,flags))&&self.process.u32(gm+0xa60)==Some(u32::from(slot))&&self.process.u64(gdm+0x68)==Some(summary)&&self.process.u64(gdm+0x10)==Some(player)&&self.ds3_active_name(player).as_deref()==Some("")
 }
 fn dsr_game_man(&self,owner:u64)->bool{
  let Some(vt)=self.process.u64(owner)else{return false};
  let Some(col)=vt.checked_sub(8).and_then(|p|self.process.u64(p))else{return false};
  if !((self.base+0x1000)..(self.base+0x2000000)).contains(&col)||self.process.u32(col)!=Some(1)||self.process.u32(col+20)!=u32::try_from(col-self.base).ok(){return false;}
  let Some(rva)=self.process.u32(col+12)else{return false};
  if rva>=0x2000000{return false;}
  let name=b".?AVGameMan@NS_FRPG@@\0";
  self.process.bytes(self.base+u64::from(rva)+16,name.len()).as_deref()==Some(name)
 }
 fn dsr_raw_candidate(&self)->Option<(u8,u32,u32,String)>{
  if self.ds3{return None;}
  let (manager,player)=self.character_world_token()?;
  // Exact save default-slot getter 0x2C9C70 and setter 0x2C9C50 read/write
  // the same singleton's +0xAA0. Save path 0x2C9D79 checks 0..9, then
  // ProfileSummary serializer 0x7665F0 writes that indexed slot.
  if self.process.bytes(self.base+0x2c9c70,14).as_deref()!=Some(&[0x48,0x8b,0x05,0x91,0xb1,0x9a,0x01,0x8b,0x80,0xa0,0x0a,0,0,0xc3]){return None;}
  let slot_manager=self.process.u64(self.base+0x1c74e08)?;if !self.dsr_game_man(slot_manager){return None;}
  let slot=self.process.u32(slot_manager+0xaa0)?;if slot>=10{return None;}
  let cycle=self.process.u32(manager+0x78)?;if cycle>999{return None;}
  let generation=self.process.u32(player+0x11c)?;
  let summary=self.process.u64(manager+0x60)?;
  if self.process.u64(summary)!=Some(self.base+0x13de888)||self.process.u8(summary+0x10+u64::from(slot))!=Some(1){return None;}
  let record=summary+0x20+u64::from(slot)*0x190;
  fn name(bytes:Vec<u8>)->Option<String>{let words=bytes.chunks_exact(2).map(|x|u16::from_le_bytes(x.try_into().ok().unwrap())).take_while(|&x|x!=0).collect::<Vec<_>>();let name=String::from_utf16(&words).ok()?;(!name.trim().is_empty()&&!name.chars().any(char::is_control)).then_some(name)}
  // Name equality is only a coherence guard for the known actual slot,
  // never the identity key; same-name slots remain separately indexed.
  let active_name=name(self.process.bytes(player+0xa8,36)?)?;
  if name(self.process.bytes(record,36)?)?!=active_name||self.process.u32(record+0x188)!=Some(generation){return None;}
  if self.character_world_token()!=Some((manager,player))||self.process.u64(self.base+0x1c74e08)!=Some(slot_manager)||self.process.u32(slot_manager+0xaa0)!=Some(slot)||self.process.u32(manager+0x78)!=Some(cycle)||self.process.u32(player+0x11c)!=Some(generation){return None;}
  Some((slot as u8,generation,cycle,active_name))
 }
 /// Only used immediately following a verified loaded-to-title transition.
 /// A stale retained slot alone is insufficient; the same occupied summary
 /// record must still match the prior session. Never read title flags as wins.
 pub fn dsr_title_slot_matches(&self,slot:u8,generation:u32,name:&str)->bool{
  if self.ds3||!Self::DSR_AUTO_SLOT_VERIFIED||slot>=10{return false;}
  let Some(manager)=self.process.u64(self.base+0x1c8a530)else{return false};
  if self.process.u64(manager)!=Some(self.base+0x13dbf70)||self.process.u8(manager+0x38)!=Some(0){return false;}
  let Some(owner)=self.process.u64(self.base+0x1c74e08)else{return false};
  if !self.dsr_game_man(owner)||self.process.u32(owner+0xaa0)!=Some(u32::from(slot)){return false;}
  let Some(summary)=self.process.u64(manager+0x60)else{return false};
  if self.process.u64(summary)!=Some(self.base+0x13de888)||self.process.u8(summary+0x10+u64::from(slot))!=Some(1){return false;}
  let record=summary+0x20+u64::from(slot)*0x190;
  let Some(bytes)=self.process.bytes(record,36)else{return false};
  let words=bytes.chunks_exact(2).map(|x|u16::from_le_bytes([x[0],x[1]])).take_while(|&x|x!=0).collect::<Vec<_>>();
  String::from_utf16(&words).ok().as_deref()==Some(name)&&self.process.u32(record+0x188)==Some(generation)&&self.process.u64(self.base+0x1c8a530)==Some(manager)&&self.process.u8(manager+0x38)==Some(0)&&self.process.u32(owner+0xaa0)==Some(u32::from(slot))
 }
 pub fn diagnose_dsr_slot(&self)->Result<(),String>{
  if self.ds3{return Err("DSR only".into())}
  let manager=self.process.u64(self.base+0x1c8a530).ok_or("Missing game data manager")?;
  if self.process.u64(manager)!=Some(self.base+0x13dbf70){return Err("Unexpected game-data vtable".into())}
  let owner=self.process.u64(self.base+0x1c74e08).ok_or("Missing save manager")?;
  let marker=self.process.u8(manager+0x38);let slot=self.process.u32(owner+0xaa0);let cycle=self.process.u32(manager+0x78);
  println!("Loaded marker: {marker:?}; exact raw slot: {slot:?}; raw NG cycle: {cycle:?}; production automatic enabled: {}",Self::DSR_AUTO_SLOT_VERIFIED);
  let Some((slot,generation,cycle,name))=self.dsr_raw_candidate()else{println!("No coherent loaded scope; no automatic selection");return Ok(());};
  let first=self.sample();std::thread::sleep(std::time::Duration::from_millis(500));let second=self.sample();
  let stable=first.is_some()&&first==second&&self.dsr_raw_candidate()==Some((slot,generation,cycle,name.clone()));
  let save=crate::identity::dsr_observation(slot,generation,cycle,name,None,true);
  println!("Exact slot {slot}, raw NG cycle {cycle}, generation field {generation}; profile summary coherent; stable arena sample: {stable}; valid single-account BND slot digest: {}",save.is_some());
  if stable{let wins=second.unwrap().values().filter(|&&v|v).count();println!("Set research flags: {wins}; these are read-only observations, not newly counted victories");}
  if !stable||save.is_none(){return Err("Coherent scope not verified".into());}Ok(())
 }
 pub fn sample(&self)->Option<std::collections::BTreeMap<u32,bool>>{
  if !self.process.running(){return None;}
  if self.ds3{let layout=endinsy_pixel_souls::ds3::FlagLayout::from_memory(&self.process,self.base)?;let result=endinsy_pixel_souls::ds3::ARENAS.iter().map(|&(_,id,_)|Some((id,layout.read(&self.process,id)?))).collect::<Option<std::collections::BTreeMap<_,_>>>()?;return layout.coherent(&self.process).then_some(result);}
  let lay=FlagLayout::from_memory(&self.process,self.base)?;
  let out=flags::RESEARCH_FLAGS.iter().map(|&id|Some((id,lay.read(&self.process,id)?))).collect::<Option<_>>()?;
  lay.coherent(&self.process).then_some(out)
 }
}
#[repr(C)]struct ProcessEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,name:[u16;260]}
#[link(name="kernel32")]extern "system"{fn Process32FirstW(snapshot:Handle,entry:*mut ProcessEntry)->i32;fn Process32NextW(snapshot:Handle,entry:*mut ProcessEntry)->i32;}
/// Read-only identity of the OS process lifetime. Numeric PID alone can be reused.
pub fn process_creation_for(pid:u32,ds3:bool)->Option<u64>{
 let process=Process::open_for(pid,ds3).ok()?;
 let(mut creation,mut exit,mut kernel,mut user)=(0u64,0u64,0u64,0u64);
 (unsafe{GetProcessTimes(process.0,&mut creation,&mut exit,&mut kernel,&mut user)}!=0&&creation>0&&process.running()).then_some(creation)
}
pub fn find_game_for(ds3:bool)->Option<u32>{
 let h=unsafe{CreateToolhelp32Snapshot(2,0)};if h as isize == -1||h.is_null(){return None;}
 let h=SnapshotHandle(h);let mut e:ProcessEntry=unsafe{zeroed()};e.size=size_of::<ProcessEntry>() as u32;
 let mut ok=unsafe{Process32FirstW(h.0,&mut e)};let mut result=None;
 while ok!=0{let n=e.name.iter().position(|&x|x==0).unwrap_or(260);if String::from_utf16_lossy(&e.name[..n]).eq_ignore_ascii_case(if ds3{"DarkSoulsIII.exe"}else{"DarkSoulsRemastered.exe"}){if result.is_some(){return None;}result=Some(e.pid);}ok=unsafe{Process32NextW(h.0,&mut e)};}
 result
}

#[repr(C)]struct BrowseInfo{owner:Handle,root:*const c_void,display:*mut u16,title:*const u16,flags:u32,callback:usize,param:isize,image:i32}
#[link(name="shell32")]extern "system"{fn SHBrowseForFolderW(info:*mut BrowseInfo)->*mut c_void;fn SHGetPathFromIDListW(pidl:*const c_void,path:*mut u16)->i32;}
#[link(name="ole32")]extern "system"{fn CoInitializeEx(reserved:*mut c_void,flags:u32)->i32;fn CoUninitialize();fn CoTaskMemFree(ptr:*mut c_void);}
#[link(name="user32")]extern "system"{fn GetForegroundWindow()->Handle;}
pub fn browse_folder()->Option<String>{unsafe{
 let result=CoInitializeEx(std::ptr::null_mut(),2);if result<0{return None;}
 let mut display=[0u16;260];let mut path=[0u16;260];let title:Vec<u16>="Dark Souls / spoiler_logs\0".encode_utf16().collect();
 let mut info=BrowseInfo{owner:GetForegroundWindow(),root:std::ptr::null(),display:display.as_mut_ptr(),title:title.as_ptr(),flags:0x51,callback:0,param:0,image:0};
 let id=SHBrowseForFolderW(&mut info);let out=if id.is_null(){None}else{let ok=SHGetPathFromIDListW(id,path.as_mut_ptr());CoTaskMemFree(id);if ok!=0{Some(String::from_utf16_lossy(&path[..path.iter().position(|&x|x==0).unwrap_or(path.len())]))}else{None}};
 CoUninitialize();out
}}

impl UiReader{
 pub fn active_gauges(&self)->Option<Vec<u32>>{
  use endinsy_pixel_souls::{gauge,ds3};
  let m=&self.process;let base=self.base;
  if self.ds3{let slots=ds3::gauges(m,base)?;let mut result=Vec::new();for (_,handle) in &slots{let Some(id)=ds3::gauge_entity_with_aliases(m,base,*handle,&self.aliases) else {continue};let id=match id{5000802=>5000801,4500861=>4500860,_=>id};if !result.contains(&id){result.push(id)}}if ds3::gauges(m,base)?!=slots{return None}return Some(result)}
  let g=m.u64(base+gauge::GAUGE_MANAGER_RVA)?;
  let raw=m.bytes(g.checked_add(gauge::GAUGE_OFFSET)?,40)?;
  let slots=gauge::decode(&raw)?;
  if slots.is_empty(){return Some(vec![]);}
  let w=m.u64(base+gauge::WORLD_MANAGER_RVA)?;
  let maps=m.u32(w+0xa0)?;if maps==0||maps>64{return None;}
  let mut pairs=Vec::new();
  let mut total=0usize;
  for i in 0..maps {
   let map=m.u64(w+0xa8+u64::from(i)*8)?;
   let n=m.u32(map+0x70)?;if n>20000{return None;}if n==0{continue;}
   let bytes=n as usize*8;total=total.checked_add(bytes)?;if total>1024*1024{return None;}
   let ptr=m.u64(map+0x78)?;
   if !(0x10000..0x0000_8000_0000_0000).contains(&ptr){return None;}
   for pair in m.read(ptr as usize,bytes)?.chunks_exact(8){
    pairs.push((u32::from_le_bytes(pair[..4].try_into().ok()?),u32::from_le_bytes(pair[4..].try_into().ok()?)));
   }
  }
  let mut result=Vec::new();
  for slot in &slots{
   // Confirm the live handle belongs to the loaded character before resolving it.
   let index=(slot.handle>>14)&0x3f;let low=slot.handle&0x3fff;
   let cap=m.u32(w+0x28)?;if cap>64{return None;}
   let table=if index<cap{m.u64(w+0x30)?.checked_add(u64::from(index)*0xe8+0x48)?}
      else{let manager=m.u64(w+0x10)?;if m.u32(manager+0x18)?!=index{return None;}w+0x38};
   let entries=m.u32(table)?;if low>=entries||entries>16384{return None;}
   let char_ptr=m.u64(m.u64(table+8)?.checked_add(u64::from(low)*0x38)?)?;
   if m.u32(char_ptr+8)?!=slot.handle{return None;}
   let entity=gauge::resolve(slot.handle,&pairs)?;
   let canonical=gauge::canonical(entity);if !result.contains(&canonical){result.push(canonical);}
  }
  if m.u64(base+gauge::GAUGE_MANAGER_RVA)?!=g||m.u64(base+gauge::WORLD_MANAGER_RVA)?!=w{return None;}
  if gauge::decode(&m.bytes(g+gauge::GAUGE_OFFSET,40)?)?!=slots{return None;}
  Some(result)
 }
}

impl endinsy_pixel_souls::ds3::ReadMemory for Process{fn bytes(&self,address:u64,size:usize)->Option<Vec<u8>>{ReadMemory::bytes(self,address,size)}}

#[cfg(test)]mod process_creation_handle_abi_test{
 use super::*;
 #[test] fn own_process_filetime_abi(){
  let raw=unsafe{OpenProcess(PROCESS_QUERY_INFORMATION|PROCESS_VM_READ,0,std::process::id())};assert!(!raw.is_null());
  let handle=Process(raw,String::new());let(mut created,mut exited,mut kernel,mut user)=(0u64,0u64,0u64,0u64);
  assert_ne!(unsafe{GetProcessTimes(handle.0,&mut created,&mut exited,&mut kernel,&mut user)},0);
  const EPOCH:u64=116_444_736_000_000_000;let ticks=created.checked_sub(EPOCH).expect("valid FILETIME");
  let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
  let stamp=std::time::Duration::new(ticks/10_000_000,((ticks%10_000_000)*100) as u32);
  assert!(now.checked_sub(stamp).is_some_and(|age|age<std::time::Duration::from_secs(3600)));
 }
}
