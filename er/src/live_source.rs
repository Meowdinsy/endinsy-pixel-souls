use crate::live_map;
use std::{fs,io::Read,path::{Path,PathBuf},time::SystemTime};
type Stamp=Vec<(String,u64,SystemTime)>;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Source{pub log:PathBuf, meta:(u64,SystemTime),header_digest:[u8;32],pub events:Stamp}
/// Disk generation after process creation cannot belong to that already
/// loaded game. This is a conservative temporal guard, not a seed proof.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum GenerationAdmission{Allowed,OlderProcess,UnknownTime}
pub fn generation_admission(source:Option<&Source>,created:Option<SystemTime>)->GenerationAdmission{
 let Some(source)=source else{return GenerationAdmission::Allowed}; // ordinary game
 let Some(created)=created else{return GenerationAdmission::UnknownTime};
 let Some(event_newest)=source.events.iter().map(|(_,_,when)|*when).max()else{return GenerationAdmission::UnknownTime};
 let latest=source.meta.1.max(event_newest);
 if latest>created{GenerationAdmission::OlderProcess}else{GenerationAdmission::Allowed}
}
fn stamp(dir:&Path)->Result<Stamp,String>{
 let mut out=Vec::new();
 for e in fs::read_dir(dir).map_err(|e|e.to_string())?{
  let e=e.map_err(|e|e.to_string())?;let name=e.file_name().to_string_lossy().into_owned();
  if !name.ends_with(".emevd.dcx"){continue}
  let meta=e.metadata().map_err(|e|e.to_string())?;
  if !meta.is_file()||meta.len()==0{return Err("Неполный файл событий".into())}
  out.push((name,meta.len(),meta.modified().map_err(|e|e.to_string())?));
  // Match the analyzer's 2000 map-file cap plus common/common_func.
  if out.len()>2002{return Err("Слишком много файлов событий".into())}
 }
 out.sort();if out.is_empty(){return Err("Папка событий пуста".into())}Ok(out)
}
fn latest(dir:&Path)->Result<PathBuf,String>{
 let mut latest:Option<(SystemTime,PathBuf)>=None;let mut tied=false;
 for e in fs::read_dir(dir).map_err(|e|e.to_string())?{
  let e=e.map_err(|e|e.to_string())?;let p=e.path();
  if !p.extension().is_some_and(|x|x=="txt")||!e.file_name().to_string_lossy().contains("_log_"){continue}
  let m=e.metadata().map_err(|e|e.to_string())?;if !m.is_file(){continue}
  let when=m.modified().map_err(|e|e.to_string())?;
  match latest.as_ref(){None=>{latest=Some((when,p));tied=false},Some((prev,_)) if when>*prev=>{latest=Some((when,p));tied=false},Some((prev,_)) if when==*prev=>tied=true,_=>()}
 }
 if tied{return Err("Несколько последних логов имеют одинаковое время; выбери однозначный новый сид".into())}
 latest.map(|x|x.1).ok_or("Нет логов рандомайзера".into())
}
impl Source{
 pub fn capture(dir:&Path,event_dir:&Path)->Result<Self,String>{
  let log=latest(dir)?.canonicalize().map_err(|e|e.to_string())?;
  let f=fs::File::open(&log).map_err(|e|e.to_string())?;let m=f.metadata().map_err(|e|e.to_string())?;
  if !m.is_file()||m.len()==0{return Err("Лог ещё пуст".into())}
  if m.len()>16*1024*1024{return Err("Лог превышает 16 MiB".into())}
  let meta=(m.len(),m.modified().map_err(|e|e.to_string())?);
  // The seed/options header is enough to detect a new seed even if a copy
  // preserved both size and mtime. Hash only a bounded prefix on the 3s
  // poll; explicit layout load still fingerprints the full raw log.
  let mut header=Vec::with_capacity(4096);f.take(4096).read_to_end(&mut header).map_err(|e|e.to_string())?;
  let post=fs::metadata(&log).map_err(|e|e.to_string())?;
  if (post.len(),post.modified().map_err(|e|e.to_string())?)!=meta{return Err("Лог ещё обновляется".into())}
  let header_digest=crate::sha256::digest(&header);let events=stamp(event_dir)?;
  Ok(Self{log,meta,header_digest,events})
 }
 pub fn matches(&self,dir:&Path,event_dir:&Path)->bool{Self::capture(dir,event_dir).is_ok_and(|s|s==*self)}
 pub fn load_checked(&self,dir:&Path,event_dir:&Path)->Result<live_map::Layout,String>{
  if !self.matches(dir,event_dir){return Err("Файлы рандомайзера изменились".into())}
  let layout=live_map::load(&self.log,event_dir)?;
  if !self.matches(dir,event_dir){return Err("Файлы рандомайзера изменились во время чтения".into())}
  Ok(layout)
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn cold_generation_guard_allows_ordinary_and_same_seed_tracker_restart(){
  let t=SystemTime::UNIX_EPOCH+std::time::Duration::from_secs(1700000000);let later=t+std::time::Duration::from_secs(1);
  let source=Source{log:PathBuf::from("fixture.txt"),meta:(100,t),header_digest:[0;32],events:vec![("m.emevd.dcx".into(),10,t)]};
  assert_eq!(generation_admission(None,None),GenerationAdmission::Allowed);
  assert_eq!(generation_admission(None,Some(t)),GenerationAdmission::Allowed);
  assert_eq!(generation_admission(Some(&source),Some(t)),GenerationAdmission::Allowed);
  assert_eq!(generation_admission(Some(&source),Some(later)),GenerationAdmission::Allowed);
  assert_eq!(generation_admission(Some(&source),None),GenerationAdmission::UnknownTime);
  let mut missing=source.clone();missing.events.clear();assert_eq!(generation_admission(Some(&missing),Some(later)),GenerationAdmission::UnknownTime);
 }
 #[test]fn cold_generation_guard_detects_new_log_or_any_new_generated_event(){
  let root=std::env::temp_dir().join(crate::uid());let logs=root.join("logs");let events=root.join("events");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();
  let log=logs.join("one_log_1.txt");let e1=events.join("common_func.emevd.dcx");let e2=events.join("m10.emevd.dcx");
  let old=SystemTime::UNIX_EPOCH+std::time::Duration::from_secs(1700000000);let newer=old+std::time::Duration::from_secs(2);let newest=newer+std::time::Duration::from_secs(2);
  fn set(p:&Path,when:SystemTime){fs::write(p,b"test").unwrap();fs::OpenOptions::new().write(true).open(p).unwrap().set_times(fs::FileTimes::new().set_modified(when)).unwrap();}
  for p in [&log,&e1,&e2]{set(p,old)}
  let current=Source::capture(&logs,&events).unwrap();assert_eq!(generation_admission(Some(&current),Some(newer)),GenerationAdmission::Allowed);
  set(&log,newest);let new_log=Source::capture(&logs,&events).unwrap();assert_eq!(generation_admission(Some(&new_log),Some(newer)),GenerationAdmission::OlderProcess);
  set(&log,old);set(&e2,newest);let new_event=Source::capture(&logs,&events).unwrap();assert_eq!(generation_admission(Some(&new_event),Some(newer)),GenerationAdmission::OlderProcess);
  assert_eq!(generation_admission(Some(&new_event),Some(newest)),GenerationAdmission::Allowed);
  for p in [&log,&e1,&e2]{assert_eq!(fs::read(p).unwrap(),b"test");}fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_same_timestamp_latest_conflict_is_not_guessed(){
  let root=std::env::temp_dir().join(crate::uid());let logs=root.join("logs");let events=root.join("events");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();
  fs::write(events.join("m.emevd.dcx"),b"x").unwrap();let when=SystemTime::UNIX_EPOCH+std::time::Duration::from_secs(1700000000);
  for name in ["a_log_1.txt","b_log_2.txt"]{let p=logs.join(name);fs::write(&p,b"seed:1").unwrap();fs::OpenOptions::new().write(true).open(&p).unwrap().set_times(fs::FileTimes::new().set_modified(when)).unwrap();}
  assert!(Source::capture(&logs,&events).is_err(),"ambiguous latest log chosen by filename");fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_same_size_same_mtime_new_seed_is_detected(){
  let root=std::env::temp_dir().join(crate::uid());let logs=root.join("logs");let events=root.join("events");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();fs::write(events.join("m.emevd.dcx"),b"x").unwrap();
  let path=logs.join("one_log_1.txt");let when=SystemTime::UNIX_EPOCH+std::time::Duration::from_secs(1700000000);fs::write(&path,b"Options and seed: seed:11").unwrap();fs::OpenOptions::new().write(true).open(&path).unwrap().set_times(fs::FileTimes::new().set_modified(when)).unwrap();let a=Source::capture(&logs,&events).unwrap();
  fs::write(&path,b"Options and seed: seed:22").unwrap();fs::OpenOptions::new().write(true).open(&path).unwrap().set_times(fs::FileTimes::new().set_modified(when)).unwrap();assert!(!a.matches(&logs,&events),"new seed missed when length and mtime match");fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_empty_newest_and_missing_events_fail_closed(){
  let root=std::env::temp_dir().join(crate::uid());let logs=root.join("logs");let events=root.join("events");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();
  let old=logs.join("old_log_1.txt");fs::write(&old,b"seed:1").unwrap();assert!(Source::capture(&logs,&events).is_err());
  fs::write(events.join("m.emevd.dcx"),b"data").unwrap();let a=Source::capture(&logs,&events).unwrap();std::thread::sleep(std::time::Duration::from_millis(25));fs::write(logs.join("new_log_2.txt"),b"").unwrap();assert!(!a.matches(&logs,&events));assert!(Source::capture(&logs,&events).is_err());fs::remove_dir_all(root).unwrap();
 }
 #[test]fn new_log_and_event_changes_detected(){
  let root=std::env::temp_dir().join(crate::uid());let logs=root.join("logs");let events=root.join("event");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();
  let old=logs.join("1_log_11.txt");let new=logs.join("2_log_22.txt");let event=events.join("m.emevd.dcx");
  fs::write(&old,b"seed:11").unwrap();fs::write(&event,b"old").unwrap();
  let a=Source::capture(&logs,&events).unwrap();assert!(a.matches(&logs,&events));
  fs::write(logs.join("notes.txt"),b"ignore").unwrap();assert!(a.matches(&logs,&events));
  std::thread::sleep(std::time::Duration::from_millis(25));fs::write(&new,b"seed:22").unwrap();
  let b=Source::capture(&logs,&events).unwrap();assert!(!a.matches(&logs,&events));assert_eq!(a.events,b.events);assert_eq!(b.log,new.canonicalize().unwrap());
  fs::write(&event,b"new event content").unwrap();let c=Source::capture(&logs,&events).unwrap();assert!(!b.matches(&logs,&events));assert_ne!(b.events,c.events);
  assert!(a.load_checked(&logs,&events).is_err());assert!(c.load_checked(&logs,&events).is_err()); // invalid event fixture must not load
  fs::remove_dir_all(&root).unwrap();
 }
}


