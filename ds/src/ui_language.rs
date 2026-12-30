//! Shared UI language preference. Never part of a game run or profile.
use std::{fs,io::{self,Read,Write},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
static SERIAL:AtomicU64=AtomicU64::new(0);
pub(super) fn path(root:&Path)->PathBuf{
 std::env::var_os("EPS_LANGUAGE_FILE").map(PathBuf::from).filter(|p|p.is_absolute()).unwrap_or_else(||root.join("ui-language.txt"))
}
pub(super) fn read(path:&Path)->io::Result<bool>{
 let m=fs::symlink_metadata(path)?;
 if !m.is_file()||m.file_type().is_symlink()||m.len()!=2{return Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid UI language"))}
 let mut b=Vec::with_capacity(3);fs::File::open(path)?.take(3).read_to_end(&mut b)?;
 match b.as_slice(){b"ru"=>Ok(false),b"en"=>Ok(true),_=>Err(io::Error::new(io::ErrorKind::InvalidData,"Invalid UI language"))}
}
fn temp(path:&Path,en:bool)->io::Result<PathBuf>{
 let parent=path.parent().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Missing UI language parent"))?;
 fs::create_dir_all(parent)?;
 let name=path.file_name().ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Missing UI language filename"))?.to_string_lossy();
 let p=parent.join(format!(".{name}.{}.{}.tmp",std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));
 let result=(||{let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&p)?;f.write_all(if en{b"en"}else{b"ru"})?;f.sync_all()})();
 if let Err(e)=result{return Err(e)}Ok(p)
}
pub(super) fn write(path:&Path,en:bool)->io::Result<()>{
 let p=temp(path,en)?;let result=fs::rename(&p,path);if result.is_err(){let _=fs::remove_file(&p);}result
}
// Migration only: atomically publish if absent, never override an already
// written preference (nor a damaged/unreadable file).
pub(super) fn seed(path:&Path,en:bool)->io::Result<()>{
 match fs::symlink_metadata(path){Ok(_)=>return Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
 let p=temp(path,en)?;let result=fs::hard_link(&p,path);let _=fs::remove_file(&p);
 match result{Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>Ok(()),other=>other}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn strict_persist_and_migrate(){
 let d=std::env::temp_dir().join(format!("eps-lang-{}-{}",std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&d).unwrap();let p=d.join("lang.txt");
 assert!(read(&p).is_err());seed(&p,true).unwrap();assert_eq!(read(&p).unwrap(),true);seed(&p,false).unwrap();assert_eq!(read(&p).unwrap(),true);
 write(&p,false).unwrap();assert_eq!(read(&p).unwrap(),false);fs::write(&p,"en\n").unwrap();assert!(read(&p).is_err());seed(&p,true).unwrap();assert!(read(&p).is_err());write(&p,true).unwrap();assert_eq!(read(&p).unwrap(),true);fs::remove_file(&p).unwrap();fs::remove_dir(&d).unwrap();
 }
 #[test]fn independent_writers_never_share_temp(){
 let d=std::env::temp_dir().join(format!("eps-lang-{}-{}",std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed)));fs::create_dir_all(&d).unwrap();let p=d.join("lang.txt");
 let a=p.clone();let b=p.clone();let x=std::thread::spawn(move||for _ in 0..20{write(&a,true).unwrap()}); let y=std::thread::spawn(move||for _ in 0..20{write(&b,false).unwrap()});x.join().unwrap();y.join().unwrap();assert!(read(&p).is_ok());assert_eq!(fs::read_dir(&d).unwrap().count(),1);fs::remove_file(&p).unwrap();fs::remove_dir(&d).unwrap();
 }
}