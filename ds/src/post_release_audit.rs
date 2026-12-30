use super::*;
use crate::identity::Binding;
use std::time::{SystemTime,UNIX_EPOCH};
struct Temp(PathBuf);
impl Temp{fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("eps-ds623-post-{tag}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();Self(p)}}
impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn sample(s:&State,won:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,won.contains(&a.destination))).chain(if s.game==Game::Ds1{vec![(11510902,false),(11510903,false)]}else{vec![]}).collect()}
fn observation(game:Game,slot:u8,cycle:u32,digest:char)->Observation{Observation{binding:Binding{account:"a".repeat(64),slot,generation:0,digest:digest.to_string().repeat(64)},cycle,name:format!("Slot {slot}"),entries:(0..if game==Game::Ds1{11}else{12}).map(|i|if i==slot{digest.to_string().repeat(64)}else{"d".repeat(64)}).collect()}}
fn observe_twice(s:&mut State,obs:&Observation,flags:&BTreeMap<u32,bool>,token:(u64,u64)){for _ in 0..2{assert!(!s.automatic_scope(obs.clone(),flags,token).unwrap());}}
#[test]
fn post_release_fresh_a_does_not_stop_automatic_switch_to_progressed_b(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("fresh-switch");let mut s=State::for_game(game,dir.0.clone());
  let a=observation(game,2,0,'1');let b=observation(game,3,3,'2');
  let first=s.map.arenas[0].destination;let second=s.map.arenas[1].destination;
  let empty=sample(&s,&[]);let advanced=sample(&s,&[first,second]);
  observe_twice(&mut s,&b,&advanced,(300,400));let b_id=s.book.active;s.act("death","19").unwrap();
  s.connection_lost("title");observe_twice(&mut s,&a,&empty,(100,200));let a_scope=s.book.scope();s.new_run().unwrap();let fresh_id=s.book.active;
  assert_ne!(fresh_id,b_id);assert!(s.book.fresh.contains(&fresh_id));assert!(s.await_fresh);
  // No manual profile selection: loaded stable B must switch automatically.
  observe_twice(&mut s,&b,&advanced,(300,400));
  println!("{game:?} active={} expected_B={b_id} pending_A={fresh_id} status={}",s.book.active,s.status);
  assert_eq!(s.book.active,b_id,"pending fresh A blocks already verified B");
  assert_eq!(s.done,BTreeSet::from([first,second]));assert_eq!(s.deaths,19);assert!(s.book.fresh.contains(&fresh_id));assert!(!s.await_fresh);
  // A remains protected (with old game flags) and only clean observations clear it.
  s.connection_lost("title");assert!(!s.automatic_scope(a.clone(),&advanced,(100,200)).unwrap());assert!(s.automatic_scope(a.clone(),&advanced,(100,200)).is_err());assert!(s.book.fresh.contains(&fresh_id));assert_eq!(s.book.active,b_id);
  s.connection_lost("title");observe_twice(&mut s,&a,&empty,(100,200));assert_eq!(s.book.scope(),a_scope);assert_eq!(s.book.active,fresh_id);assert!(!s.book.fresh.contains(&fresh_id));
 }
}
#[test]
fn post_release_duplicate_auto_enable_preserves_live_baseline(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("auto-retry");let mut s=State::for_game(game,dir.0.clone());
  s.act("auto","1").unwrap();s.waiting=false;s.previous=Some(sample(&s,&[]));s.active=vec![s.map.arenas[0].destination];s.character_token=Some((101,202));s.character_ready=true;s.character_confirmed=true;
  let before=(s.previous.clone(),s.active.clone(),s.waiting,s.character_token,s.character_confirmed);
  s.act("auto","1").unwrap();
  println!("{game:?} duplicate auto=1 waiting={} active={:?} confirmed={}",s.waiting,s.active,s.character_confirmed);
  assert_eq!((s.previous.clone(),s.active.clone(),s.waiting,s.character_token,s.character_confirmed),before,"same requested state should be idempotent");
 }
}
#[test]
fn post_release_layout_restart_barrier_survives_tracker_restart(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("old-process");let mut s=State::for_game(game,dir.0.clone());
  let (log,seed)=if game==Game::Ds1{(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004)}else{(include_str!("../research/ds3-fixtures/620000003.txt"),620000003)};
  let path=dir.0.join(format!("run_log_{seed}_1.txt"));fs::write(&path,log).unwrap();s.act("folder",path.to_str().unwrap()).unwrap();
  // Synthetic exact equivalent to native PID discovered at changed layout.
  s.remember_running_layout_process(9876,Some(12345),&fingerprint(game,true,&s.map)).unwrap();s.act("auto","1").unwrap();assert_eq!(s.blocked_pid,Some(9876));s.save().unwrap();
  let mut reloaded=State::for_game(game,dir.0.clone());reloaded.load();
  println!("{game:?} before barrier={:?} after reload={:?}",s.blocked_pid,reloaded.blocked_pid);
  assert_eq!(reloaded.blocked_pid,Some(9876),"same old game process can attach under a new layout after tracker restart");
  assert!(!reloaded.layout_allows_process(9876,Some(12345)).unwrap());assert!(!reloaded.layout_allows_process(9876,None).unwrap());
  assert!(reloaded.layout_allows_process(9876,Some(12346)).unwrap(),"PID reused with new creation must release guard");
  let mut after=State::for_game(game,dir.0.clone());after.load();assert_eq!(after.blocked_pid,None);
  after.remember_running_layout_process(7777,None,&fingerprint(game,true,&after.map)).unwrap();assert!(!after.layout_allows_process(7777,Some(9)).unwrap());assert!(after.layout_allows_process(7778,None).unwrap());
 }
}
#[test]
fn post_release_historical_phase_resolution_does_not_invent_last_victory(){
 let dir=Temp::new("historic-phase");let mut s=State::new(dir.0.clone());
 let path=dir.0.join("run_log_610000004_1.txt");fs::write(&path,include_str!("../research/fixtures/synthetic_log_610000004_1.txt")).unwrap();s.act("folder",path.to_str().unwrap()).unwrap();
 // Existing profile can legitimately have last=0 (e.g. imported historical flags).
 s.done.insert(1510800);s.last=0;s.save().unwrap();
 let mut loaded=State::new(dir.0.clone());loaded.load();
 let mut flags=sample(&loaded,&[1510800]);flags.insert(11510902,true);
 assert!(loaded.accept_sample(flags,vec![]));assert_eq!(loaded.branches,BTreeSet::from([1510801]));println!("historical phase resolved, last={}",loaded.last);
 assert_eq!(loaded.last,0,"resolving old phase must not claim recently observed winner");
}

#[test]
fn post_release_layout_guard_bad_file_and_write_error_fail_closed(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("guard-invalid");let mut s=State::for_game(game,dir.0.clone());let id=s.map.arenas[0].destination;s.act("death","19").unwrap();s.mark(id,false).unwrap();let before=fs::read(dir.0.join(profiles::FILE)).unwrap();let fp=fingerprint(game,s.mode,&s.map);
  let file=dir.0.join("layout-blocked.txt");fs::write(&file,b"broken guard").unwrap();let mut r=State::for_game(game,dir.0.clone());r.load();assert!(r.layout_guard_invalid);assert!(r.layout_allows_process(9999,Some(1)).is_err());assert!(r.done.contains(&id));assert_eq!(r.deaths,19);assert_eq!(fs::read(dir.0.join(profiles::FILE)).unwrap(),before);
  fs::remove_file(&file).unwrap();fs::create_dir(&file).unwrap();assert!(r.remember_running_layout_process(9876,Some(123),&fp).is_err());assert!(r.layout_guard_invalid);assert_eq!(fs::read(dir.0.join(profiles::FILE)).unwrap(),before);
  fs::remove_dir(&file).unwrap();r.remember_running_layout_process(9876,Some(123),&fp).unwrap();assert!(!r.layout_guard_invalid);assert!(!r.layout_allows_process(9876,Some(123)).unwrap());
  // Guard cleanup failure must not permit attaching to a different process.
  fs::remove_file(&file).unwrap();fs::create_dir(&file).unwrap();assert!(r.layout_allows_process(9877,Some(124)).is_err());assert_eq!(r.blocked_pid,Some(9876));
  fs::remove_dir(&file).unwrap();assert!(r.layout_allows_process(9877,Some(124)).unwrap());assert_eq!(fs::read(dir.0.join(profiles::FILE)).unwrap(),before);
 }
}
#[test]
fn post_release_crash_orphan_previous_does_not_block_new_run(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("orphan-previous");let mut s=State::for_game(game,dir.0.clone());
  s.act("character/create",&format!("{}:0\tQA",game.key())).unwrap();let old=s.book.active;s.act("death","19").unwrap();
  let fp=fingerprint(game,s.mode,&s.map);let orphan_id=s.book.runs.keys().next_back().unwrap()+1;let base=format!("{orphan_id}-{fp}-g2");let timer_dir=dir.0.join("timer");fs::create_dir(&timer_dir).unwrap();
  // Exact crash residue: a valid previous-attempt file is already staged,
  // but no run for that ID was ever committed. The source has since changed.
  let orphan=timer_dir.join(format!("previous-{base}.txt"));let bytes=b"EPSPREV1\n-\n";fs::write(&orphan,bytes).unwrap();
  s.timer=Some(crate::run_timer::Timer::new(timer_dir,profiles::atomic_write));let n=Instant::now();s.auto=true;s.waiting=false;s.character_confirmed=true;s.character_ready=true;s.timer_world=Some((101,202));s.previous=Some(sample(&s,&[]));s.timer_observe(true,true,n);s.timer_observe(true,true,n+Duration::from_secs(2));
  s.new_run().unwrap();assert_eq!(s.book.active,orphan_id+1);assert!(!s.book.runs.contains_key(&orphan_id));assert!(s.book.runs.contains_key(&old));assert_eq!(s.book.runs[&old].deaths,19);assert_eq!(fs::read(orphan).unwrap(),bytes);
 }
}
#[test]
fn post_release_crash_orphan_not_reused_by_other_character_or_ng_scope(){
 for game in [Game::Ds1,Game::Ds3]{
  let dir=Temp::new("other-character");let mut s=State::for_game(game,dir.0.clone());
  s.act("character/create",&format!("{}:0\tQA",game.key())).unwrap();let old=s.book.active;s.act("death","19").unwrap();
  let fp=fingerprint(game,s.mode,&s.map);let orphan_id=s.book.runs.keys().next_back().unwrap()+1;let timer_dir=dir.0.join("timer");fs::create_dir(&timer_dir).unwrap();
  let orphan=timer_dir.join(format!("previous-{orphan_id}-{fp}-g2.txt"));let bytes=b"EPSPREV1\n-\n";fs::write(&orphan,bytes).unwrap();
  // Timer has not initialized after process restart; still avoid reuse.
  s.act("character/create",&format!("{}:0\tDifferent",game.key())).unwrap();assert_eq!(s.book.active,orphan_id+1);assert!(!s.book.runs.contains_key(&orphan_id));
  let scope=s.book.scope().unwrap();let next_orphan=orphan_id+2;let other=timer_dir.join(format!("previous-{next_orphan}-{fp}-g2.txt"));fs::write(&other,bytes).unwrap();
  s.act("character/select",&format!("{}:{}\t3",game.key(),scope.id)).unwrap();assert_eq!(s.book.active,next_orphan+1);assert_eq!(s.book.scope().unwrap().cycle,3);assert_eq!(fs::read(orphan).unwrap(),bytes);assert_eq!(fs::read(other).unwrap(),bytes);assert_eq!(s.book.runs[&old].deaths,19);
 }
}
