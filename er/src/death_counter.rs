//! Deaths observed as deltas of the game's native cumulative counter.
//! First observation, scope switch, invalid sample and restart establish a new
//! baseline. Never add historic deaths or a guessed delta.
use std::{fs,io,path::{Path,PathBuf}};
type Writer=fn(&Path,&[u8])->io::Result<()>;
#[derive(Clone,Debug,Default)]
pub struct DeathCounter{
 enabled:bool,
 baseline:Option<(String,u32)>,
 pending:Option<(String,u32)>,
}
impl DeathCounter{
 pub fn new(path:PathBuf)->Self{
  let enabled=fs::symlink_metadata(&path).ok().filter(|m|m.is_file()&&!m.file_type().is_symlink()&&m.len()<=4).and_then(|_|crate::read_bounded(&path,4).ok()).is_some_and(|v|matches!(v.as_slice(),b"1"|b"1\n"|b"1\r\n"));
  Self{enabled,..Self::default()}
 }
 pub fn enabled(&self)->bool{self.enabled}
 pub fn ready(&self)->bool{self.enabled&&self.baseline.is_some()}
 pub fn set_enabled(&mut self,path:&Path,writer:Writer,enabled:bool)->Result<(),String>{
  if self.enabled==enabled{return Ok(())}
  if path.exists()&&fs::symlink_metadata(path).map_err(|e|e.to_string())?.file_type().is_symlink(){return Err("Unsafe death-mode preference".into())}
  writer(path,if enabled{b"1\n"}else{b"0\n"}).map_err(|e|e.to_string())?;
  self.enabled=enabled;self.reset();Ok(())
 }
 pub fn reset(&mut self){self.baseline=None;self.pending=None;}
 pub fn observe(&mut self,sample:Option<(String,u32)>)->u32{
  let Some((key,count))=sample.filter(|(k,n)|self.enabled&&!k.is_empty()&&k.len()<=512&&*n<=100_000_000) else{self.reset();return 0};
  // A confirmed loaded world is necessary on BOTH samples, even after a
  // scope switch. A single menu/transition read can never create a death.
  if self.baseline.as_ref().is_some_and(|(k,_)|k!=&key){self.reset();}
  if self.baseline.as_ref()==Some(&(key.clone(),count)){
   self.pending=None;return 0;
  }
  let same=self.pending.as_ref()==Some(&(key.clone(),count));
  if !same{self.pending=Some((key,count));return 0}
  let previous=self.baseline.as_ref().filter(|(k,_)|k==&key).map(|(_,n)|*n);
  self.baseline=Some((key,count));self.pending=None;
  // The read interval is much shorter than two deaths. A large jump is a
  // different/rewound save or incoherent observation, not invented deaths.
  if previous.is_some_and(|n|n.checked_add(1)==Some(count)){1}else{0}
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 fn sample(k:&str,n:u32)->Option<(String,u32)>{Some((k.into(),n))}
 fn t()->DeathCounter{DeathCounter{enabled:true,..Default::default()}}
 #[test]fn initial_historical_count_and_repeated_death_are_not_counted_twice(){
  let mut c=t();assert_eq!(c.observe(sample("a",47)),0);assert!(!c.ready());assert_eq!(c.observe(sample("a",47)),0);assert!(c.ready());
  assert_eq!(c.observe(sample("a",48)),0);assert_eq!(c.observe(sample("a",48)),1);assert_eq!(c.observe(sample("a",48)),0);
  assert_eq!(c.observe(sample("a",49)),0);assert_eq!(c.observe(sample("a",49)),1);
 }
 #[test]fn menus_reconnect_switch_and_counter_jumps_never_invent_deaths(){
  let mut c=t();c.observe(sample("a",1));c.observe(sample("a",1));
  assert_eq!(c.observe(None),0);assert_eq!(c.observe(sample("a",2)),0);assert_eq!(c.observe(sample("a",2)),0);
  assert_eq!(c.observe(sample("b",3)),0);assert_eq!(c.observe(sample("b",3)),0);
  assert_eq!(c.observe(sample("b",99)),0);assert_eq!(c.observe(sample("b",99)),0);
  assert_eq!(c.observe(sample("b",0)),0);assert_eq!(c.observe(sample("b",0)),0);
  assert_eq!(c.observe(sample("b",1)),0);assert_eq!(c.observe(sample("b",1)),1);
 }
 #[test]fn single_bad_read_cancelled_and_rollback_retry_once(){
  let mut c=t();c.observe(sample("a",5));c.observe(sample("a",5));c.observe(sample("a",6));assert_eq!(c.observe(sample("a",5)),0);
  c.observe(sample("a",6));let old=c.clone();assert_eq!(c.observe(sample("a",6)),1);c=old;assert_eq!(c.observe(sample("a",6)),1);assert_eq!(c.observe(sample("a",6)),0);
 }
 #[test]fn release_death_long_mixed_scopes_and_invalid_samples(){
  let mut c=t();let mut count=100;let mut total=0;
  for i in 0..800{
   if i%17==0{assert_eq!(c.observe(None),0);assert_eq!(c.observe(sample("a",count)),0);assert_eq!(c.observe(sample("a",count)),0);}
   if i%29==0{assert_eq!(c.observe(sample("b",999)),0);assert_eq!(c.observe(sample("b",999)),0);assert_eq!(c.observe(sample("a",count)),0);assert_eq!(c.observe(sample("a",count)),0);}
   count+=1;assert_eq!(c.observe(sample("a",count)),0);total+=c.observe(sample("a",count));assert_eq!(c.observe(sample("a",count)),0);
  }
  assert_eq!(total,800);assert_eq!(c.observe(sample("a",100_000_001)),0);assert!(!c.ready());
 }
 #[test]fn release_preference_failed_write_does_not_change_live_classification(){
  let root=std::env::temp_dir().join(crate::uid());fs::create_dir_all(&root).unwrap();let pref=root.join("death-mode.txt");fs::write(&pref,b"1\n").unwrap();let mut c=DeathCounter::new(pref.clone());
  assert!(c.enabled());c.observe(sample("a",4));c.observe(sample("a",4));assert!(c.ready());
  fn fail(_: &Path,_:&[u8])->io::Result<()>{Err(io::Error::other("audit disk error"))}
  assert!(c.set_enabled(&pref,fail,false).is_err());assert!(c.enabled());assert!(c.ready());assert_eq!(c.observe(sample("a",5)),0);assert_eq!(c.observe(sample("a",5)),1);assert_eq!(fs::read(&pref).unwrap(),b"1\n");
  fs::write(&pref,b"1\nextra").unwrap();assert!(!DeathCounter::new(pref.clone()).enabled());fs::remove_dir_all(root).unwrap();
 }
 #[test]fn default_manual_never_counts_and_switch_clear(){
  let mut c=DeathCounter::default();assert!(!c.enabled());c.observe(sample("a",1));c.observe(sample("a",1));c.observe(sample("a",2));assert_eq!(c.observe(sample("a",2)),0);
  c.enabled=true;c.observe(sample("a",2));c.observe(sample("a",2));c.reset();c.observe(sample("a",3));assert_eq!(c.observe(sample("a",3)),0);
 }
}
