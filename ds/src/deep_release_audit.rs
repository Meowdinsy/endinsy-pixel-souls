use super::*;
use crate::identity::Binding;
use std::time::{SystemTime,UNIX_EPOCH};
fn fresh(tag:&str,game:Game)->State{let d=std::env::temp_dir().join(format!("ds622-independent-{tag}-{}-{}-{}",game.key(),std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();State::for_game(game,d)}
fn sample(s:&State,won:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,won.contains(&a.destination))).chain(if s.game==Game::Ds1{vec![(11510902,false),(11510903,false)]}else{vec![]}).collect()}
fn fixtures(game:Game)->[(&'static str,u32);2]{if game==Game::Ds1{[(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004),(include_str!("../research/fixtures/synthetic_log_610000002_1.txt"),610000002)]}else{[(include_str!("../research/ds3-fixtures/620000003.txt"),620000003),(include_str!("../research/ds3-fixtures/620000008.txt"),620000008)]}}
fn randomize(s:&mut State,which:usize)->PathBuf{let(text,seed)=fixtures(s.game)[which];let f=s.data.join(format!("run_{which}_log_{seed}_1.txt"));fs::write(&f,text).unwrap();s.act("folder",f.to_str().unwrap()).unwrap();f}
fn start_timer(s:&mut State,n:Instant){s.act("character/create",&format!("{}:0\tQA",s.game.key())).unwrap();s.timer=Some(crate::run_timer::Timer::new(s.data.join("timer"),profiles::atomic_write));s.auto=true;s.waiting=false;s.character_confirmed=true;s.character_ready=true;s.timer_world=Some((101,202));s.previous=Some(sample(s,&[]));s.timer_observe(s.timer_live(),true,n);assert!(s.timer_view().contains("\"status\":\"running\""));}
fn block_save(s:&State)->(PathBuf,PathBuf){let file=s.data.join(profiles::FILE);let backup=s.data.join("qa-original-profiles");fs::rename(&file,&backup).unwrap();fs::create_dir(&file).unwrap();(file,backup)}
fn unblock_save(file:&Path,backup:&Path){fs::remove_dir(file).unwrap();fs::rename(backup,file).unwrap()}
fn final_id(g:Game)->u32{if g==Game::Ds1{1800800}else{4100800}}
#[test]
fn no_valid_pb_after_automatic_victory_storage_failure(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("timer-victory-fail",game);let n=Instant::now();start_timer(&mut s,n);let wins=sample(&s,&[final_id(game)]);let (file,backup)=block_save(&s);
  s.accept_sample(wins.clone(),vec![]);assert!(s.done.is_empty());assert!(s.status.contains("Save error"));s.timer_observe(s.timer_live(),true,n+Duration::from_millis(500));
  unblock_save(&file,&backup);assert!(s.accept_sample(wins,vec![]));s.timer_world=Some((101,202));s.timer_observe(s.timer_live(),true,n+Duration::from_millis(1500));
  let view=s.timer_view();assert!(s.done.contains(&final_id(game)));fs::remove_dir_all(&s.data).unwrap();assert!(view.contains("\"best\":null")&&view.contains("\"partial\":true"),"{game:?}: unexpected PB from storage retry {view}");
 }
}
#[test]
fn death_storage_gap_must_not_publish_valid_pb(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("timer-death-fail",game);let n=Instant::now();start_timer(&mut s,n);s.act("death-mode","1").unwrap();
  for x in [10,10,11]{let sample=s.death_sample_key((101,202),x);s.observe_deaths(sample)}
  let(file,backup)=block_save(&s);let d=s.death_sample_key((101,202),11);s.observe_deaths(d);assert_eq!(s.deaths,0);s.timer_observe(s.timer_live(),true,n+Duration::from_millis(500));
  unblock_save(&file,&backup);s.timer_world=Some((101,202));let d=s.death_sample_key((101,202),11);s.observe_deaths(d);assert_eq!(s.deaths,1);s.timer_world=Some((101,202));s.accept_sample(sample(&s,&[final_id(game)]),vec![]);s.timer_observe(s.timer_live(),true,n+Duration::from_millis(1500));let v=s.timer_view();fs::remove_dir_all(&s.data).unwrap();assert!(v.contains("\"best\":null")&&v.contains("\"partial\":true"),"{game:?} death-save failure published PB {v}");
 }
}
#[test]
fn new_random_run_restarted_tracker_must_still_reject_old_progress(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("fresh-restart",game);randomize(&mut s,0);let a=s.map.arenas[0].destination;let b=s.map.arenas[1].destination;s.mark(a,false).unwrap();s.new_run().unwrap();let id=s.book.active;assert!(s.await_fresh);let mut r=State::for_game(game,s.data.clone());r.load();assert_eq!(r.book.active,id);r.act("auto","1").unwrap();
  // User starts tracker again while the old game still has a victory flag.
  for _ in 0..2{let old=sample(&r,&[a]);assert!(r.character_gate(Some((1,2)),&old));r.accept_sample(old,vec![]);}
  let old=sample(&r,&[a,b]);assert!(r.character_gate(Some((1,2)),&old));r.accept_sample(old,vec![]);let outcome=r.done.clone();let barrier=r.await_fresh;fs::remove_dir_all(&s.data).unwrap();assert!(outcome.is_empty()&&barrier,"{game:?}: old-run flags accepted after restart, done={outcome:?}, barrier={barrier}");
 }
}
#[test]
fn auto_toggle_storage_failure_is_transactional(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("auto-write-failure",game);s.act("auto","1").unwrap();s.waiting=false;s.previous=Some(sample(&s,&[]));s.active=vec![s.map.arenas[0].destination];let expected=(s.auto,s.waiting,s.active.clone(),s.previous.clone(),s.status.clone());let(file,backup)=block_save(&s);assert!(s.act("auto","0").is_err());let outcome=(s.auto,s.waiting,s.active.clone(),s.previous.clone(),s.status.clone());unblock_save(&file,&backup);fs::remove_dir_all(&s.data).unwrap();assert_eq!(outcome,expected,"{game:?}: failed auto change mutated detector anyway");}
}
#[test]
fn malformed_commands_do_not_change_preferences_or_auto(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("strict-cmd",game);s.act("auto","1").unwrap();let initial=s.view();let file=s.data.join(profiles::FILE);let raw=fs::read(&file).unwrap();let mut accepted=Vec::new();for(cmd,v)in [("auto","garbage"),("show-deaths","2"),("dlc","true"),("lang","es")]{if s.act(cmd,v).is_ok(){accepted.push(cmd)}}let state=s.view();let disk=fs::read(&file).unwrap();fs::remove_dir_all(&s.data).unwrap();assert!(accepted.is_empty()&&state==initial&&disk==raw,"accepted invalid inputs {accepted:?}");}
}
#[test]
#[ignore="duplicate-source policy pending explicit randomizer format confirmation"]
fn malformed_duplicate_dsr_source_layout_rejected(){
 let(input,seed)=fixtures(Game::Ds1)[0];let mut text=String::new();let mut first=None;let mut modified=false;
 for line in input.lines(){if !modified&&line.starts_with("Replacing "){let(_,rhs)=line.split_once(": ").unwrap();let(_,tail)=rhs.split_once(" (#").unwrap();let(id,_)=tail.split_once(')').unwrap();if let Some(ref source)=first{let needle=format!(" (#{id})");let replacement=format!(" (#{source})");text.push_str(&format!("{}: {}\n",line.split_once(": ").unwrap().0,rhs.replacen(&needle,&replacement,1)));modified=true;continue;}else{first=Some(id.to_owned());}}text.push_str(line);text.push('\n');}
 assert!(modified);assert!(placements::parse(&text,seed).is_err(),"DSR malformed log duplicates a source and omits another");
}
#[test]
#[ignore="duplicate-source policy pending explicit randomizer format confirmation"]
fn corrupted_duplicate_dsr_source_book_rejected_before_save(){let mut s=fresh("invalid-map",Game::Ds1);randomize(&mut s,0);let before=fs::read(s.data.join(profiles::FILE)).unwrap();s.map.arenas[1].first.source=s.map.arenas[0].first.source;let result=s.save();let same=fs::read(s.data.join(profiles::FILE)).unwrap()==before;fs::remove_dir_all(&s.data).unwrap();assert!(result.is_err()&&same,"duplicated source accepted and previous valid layout overwritten");}
#[test]
fn close_save_write_failure_preserves_bounded_retry(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("closing-retry",game);let old=Observation{binding:Binding{account:"a".repeat(64),slot:2,generation:0,digest:"1".repeat(64)},cycle:0,name:"QA".into(),entries:(0..if game==Game::Ds1{11}else{12}).map(|i|if i==2{"1".repeat(64)}else{"d".repeat(64)}).collect()};let f=sample(&s,&[]);let token=(101,202);assert!(!s.automatic_scope(old.clone(),&f,token).unwrap());assert!(!s.automatic_scope(old.clone(),&f,token).unwrap());let char_id=s.book.scope().unwrap().id;s.act("death","13").unwrap();s.begin_closing();let mut new=old.clone();new.binding.digest="2".repeat(64);new.entries[2]=new.binding.digest.clone();assert!(!s.close_save_sample(Some(new.clone())).unwrap());let(file,backup)=block_save(&s);assert!(s.close_save_sample(Some(new.clone())).is_err());let pending=s.closing_save.is_some();unblock_save(&file,&backup);let _=s.close_save_sample(Some(new.clone())).unwrap();let _=s.close_save_sample(Some(new.clone())).unwrap();let restored=s.book.bindings[&char_id].digest==new.binding.digest;fs::remove_dir_all(&s.data).unwrap();assert!(pending&&restored,"{game:?}: transient closing save write loses final slot continuity");}
}
#[test]
fn mixed_character_cycle_seed_history_survives_reopen(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("history-sequence",game);let ids=s.map.arenas.iter().take(3).map(|a|a.destination).collect::<Vec<_>>();let mut expected=BTreeMap::new();let mut chars=vec![];
  for (i,ng) in [(0,0),(1,3),(2,9)]{s.act("character/create",&format!("{}:{ng}\tIDENTICAL",game.key())).unwrap();let c=s.book.scope().unwrap();chars.push(c);s.act("death",&(7+i).to_string()).unwrap();s.mark(ids[i as usize],false).unwrap();expected.insert(s.book.active,(s.deaths,s.done.clone()));}
  let a=randomize(&mut s,0);s.act("death","17").unwrap();s.mark(ids[0],false).unwrap();let rid_a=s.book.active;expected.insert(rid_a,(s.deaths,s.done.clone()));let b=randomize(&mut s,1);s.act("death","23").unwrap();s.mark(ids[1],false).unwrap();let rid_b=s.book.active;expected.insert(rid_b,(s.deaths,s.done.clone()));
  for _ in 0..3{for p in [&a,&b]{s.act("folder",p.to_str().unwrap()).unwrap();let (d,w)=&expected[&s.book.active];assert_eq!((&s.deaths,&s.done),(d,w));}}
  s.act("mode","vanilla").unwrap();for c in chars.iter().rev(){s.act("character/select",&format!("{}:{}\t{}",game.key(),c.id,c.cycle)).unwrap();let (d,w)=&expected[&s.book.active];assert_eq!((&s.deaths,&s.done),(d,w));}
  let mut r=State::for_game(game,s.data.clone());r.load();assert_eq!(r.book.active,s.book.active);for (id,(d,w)) in expected{r.act("profile",&format!("{}:{id}",game.key())).unwrap();assert_eq!((r.deaths,&r.done),(d,&w));}fs::remove_dir_all(&s.data).unwrap();
 }
}
#[test]
fn reconnect_multi_victory_retry_preserves_original_attempt_and_candidate(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("reconnect-retry",game);randomize(&mut s,0);let ids=s.map.arenas.iter().take(5).map(|a|a.destination).collect::<Vec<_>>();let(a,b,c,d,e)=(ids[0],ids[1],ids[2],ids[3],ids[4]);s.auto=true;s.waiting=false;s.character_token=Some((1,2));s.previous=Some(sample(&s,&[]));s.accept_sample(sample(&s,&[a]),vec![]);assert_eq!(s.done,BTreeSet::from([a]));s.connection_lost("offline");let v=sample(&s,&[a,b,c]);for _ in 0..2{s.accept_sample(v.clone(),vec![]);}assert_eq!(s.done,BTreeSet::from([a]));assert_eq!(s.pending,BTreeSet::from([b,c]));let(file,backup)=block_save(&s);let all=sample(&s,&[a,b,c,d,e]);s.accept_sample(all.clone(),vec![]);assert_eq!(s.done,BTreeSet::from([a]));unblock_save(&file,&backup);s.accept_sample(all.clone(),vec![]);s.accept_sample(all,vec![]);assert_eq!(s.done,BTreeSet::from([a,d,e]));assert_eq!(s.pending,BTreeSet::from([b,c]));s.act("import","").unwrap();assert_eq!(s.done,BTreeSet::from([a,b,c,d,e]));s.act("undo","").unwrap();assert_eq!(s.done,BTreeSet::from([a,d,e]));fs::remove_dir_all(&s.data).unwrap();}
}
#[test]
fn all_branch_manual_actions_undo_keep_canonical_arena_count(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("phase-canonical",game);randomize(&mut s,1);let branched=s.map.arenas.iter().filter(|a|!a.branches.is_empty()).cloned().collect::<Vec<_>>();for arena in branched{let aid=arena.destination;let first=arena.branches[0].destination;s.act("toggle",&format!("{first}:1")).unwrap();assert!(s.done.contains(&aid));let old=s.done.len();s.act("toggle",&format!("{first}:1")).unwrap();assert_eq!(s.done.len(),old);assert!(s.card_marked(first).unwrap());if game==Game::Ds1{let second=arena.branches[1].destination;s.act("toggle",&format!("{second}:1")).unwrap();assert_eq!(s.done.len(),old);assert!(!s.card_marked(first).unwrap());s.act("undo","").unwrap();assert!(s.card_marked(first).unwrap());}else{s.act("toggle",&format!("{aid}:1")).unwrap();assert_eq!(s.done.len(),old);}s.act("undo","").unwrap();assert!(!s.done.contains(&aid));}assert!(s.done.is_empty());fs::remove_dir_all(&s.data).unwrap();}
}
#[test]
fn death_native_counter_scope_jump_randomized_sanity(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("death-jitter",game);randomize(&mut s,0);s.act("death-mode","1").unwrap();s.auto=true;s.waiting=false;s.timer_world=Some((1,2));s.previous=Some(sample(&s,&[]));let mut expected=0u32;let mut native=200u32;for i in 0..30{let token=(1+(i/5)as u64,2);native+=10;for _ in 0..2{let key=s.death_sample_key(token,native);s.observe_deaths(key)};assert_eq!(s.deaths,expected);native+=1;for _ in 0..4{let key=s.death_sample_key(token,native);s.observe_deaths(key)};expected+=1;assert_eq!(s.deaths,expected);if i%3==0{s.observe_deaths(None);assert!(!s.death_counter.ready())}}let mut r=State::for_game(game,s.data.clone());r.load();assert_eq!(r.deaths,expected);assert!(r.death_counter.enabled()&&!r.death_counter.ready());fs::remove_dir_all(&s.data).unwrap();}
}
#[test]
fn profile_history_scaling_measurement(){
 let s=fresh("scale",Game::Ds1);for n in [10,100,500,1000]{let mut book=Book::default();for k in 0..n{let mut map=vanilla_for(Game::Ds1);map.seed=k;let mut r=Run::blank(true,map,0); // vanilla map cannot masquerade as random due required branches, use fixture layout.
  r.map=placements::parse(fixtures(Game::Ds1)[0].0,fixtures(Game::Ds1)[0].1).unwrap();r.map.seed=k;let id=book.append(r).unwrap();book.select(id).unwrap();}
  let p=s.prefs(PathBuf::new());let t=Instant::now();let encoded=profiles::encode(Game::Ds1,&book,&p).unwrap();let enc=t.elapsed();let t=Instant::now();let(decoded,_)=profiles::decode(Game::Ds1,&encoded).unwrap();let dec=t.elapsed();let t=Instant::now();let absent=decoded.latest_fingerprint(Game::Ds1,&"0".repeat(64));assert!(absent.is_none());let lookup=t.elapsed();println!("HISTORY n={n} bytes={} encode_ms={} decode_ms={} lookup_miss_ms={}",encoded.len(),enc.as_millis(),dec.as_millis(),lookup.as_millis());assert_eq!(decoded.runs.len(),n as usize);
 }fs::remove_dir_all(&s.data).unwrap();
}
#[test]
fn fresh_marker_format_legacy_v1_v2_v3_and_v4_roundtrip(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("format-compat",game);s.act("death","3").unwrap();let orig=fs::read_to_string(s.data.join(profiles::FILE)).unwrap();assert!(orig.starts_with("ENDINSY_DS_PROFILES_V3\n"));
  for version in [1,2,3]{let(body,_)=orig.rsplit_once("\nSHA256\t").unwrap();let mut lines=body.lines().map(str::to_owned).collect::<Vec<_>>();lines[0]=format!("ENDINSY_DS_PROFILES_V{version}");if version==1{lines[2]=lines[2].rsplit_once('\t').unwrap().0.to_owned()};let body=lines.join("\n");let full=format!("{body}\nSHA256\t{}",endinsy_pixel_souls::sha256::hex(body.as_bytes()));let(b,_)=profiles::decode(game,&full).unwrap();assert!(b.fresh.is_empty());assert_eq!(b.runs[&b.active].deaths,3);}
  let original_id=s.book.active;s.new_run().unwrap();let fresh_id=s.book.active;assert_ne!(original_id,fresh_id);let v4=fs::read_to_string(s.data.join(profiles::FILE)).unwrap();assert!(v4.starts_with("ENDINSY_DS_PROFILES_V4\n")&&v4.contains(&format!("FRESH\t{fresh_id}")));let(b,_)=profiles::decode(game,&v4).unwrap();assert_eq!(b.fresh,BTreeSet::from([fresh_id]));assert_eq!(b.runs[&original_id].deaths,3);
  let(body,_)=v4.rsplit_once("\nSHA256\t").unwrap();let invalid=body.replace(&format!("FRESH\t{fresh_id}"),"FRESH\t999999");let text=format!("{invalid}\nSHA256\t{}",endinsy_pixel_souls::sha256::hex(invalid.as_bytes()));assert!(profiles::decode(game,&text).is_err());
  s.act("profile",&format!("{}:{original_id}",game.key())).unwrap();assert!(!s.await_fresh);s.act("profile",&format!("{}:{fresh_id}",game.key())).unwrap();assert!(s.await_fresh);let mut r=State::for_game(game,s.data.clone());r.load();assert!(r.await_fresh);r.act("auto","1").unwrap();assert!(!r.accept_sample(BTreeMap::new(),vec![]));assert!(r.await_fresh);let zero=sample(&r,&[]);assert!(!r.accept_sample(zero.clone(),vec![]));let(file,backup)=block_save(&r);assert!(!r.accept_sample(zero.clone(),vec![]));assert!(r.await_fresh&&r.book.fresh.contains(&fresh_id));unblock_save(&file,&backup);assert!(r.accept_sample(zero,vec![]));assert!(!r.await_fresh&&r.book.fresh.is_empty());let now=fs::read_to_string(r.data.join(profiles::FILE)).unwrap();assert!(now.starts_with("ENDINSY_DS_PROFILES_V3\n"));let mut restored=State::for_game(game,s.data.clone());restored.load();assert!(!restored.await_fresh);restored.act("profile",&format!("{}:{original_id}",game.key())).unwrap();assert_eq!(restored.deaths,3);fs::remove_dir_all(&s.data).unwrap();
 }
}
#[test]
fn fresh_barrier_is_retained_across_ordinary_automatic_identity_switch(){
 for game in [Game::Ds1,Game::Ds3]{let mut s=fresh("fresh-auto-target",game);let obs=|slot,digest:char|Observation{binding:Binding{account:"a".repeat(64),slot,generation:0,digest:digest.to_string().repeat(64)},cycle:0,name:format!("Slot {slot}"),entries:(0..if game==Game::Ds1{11}else{12}).map(|i|if i==slot{digest.to_string().repeat(64)}else{"d".repeat(64)}).collect()};let a=obs(2,'1');let b=obs(3,'2');let empty=sample(&s,&[]);let token=(101,202);for _ in 0..2{assert!(!s.automatic_scope(a.clone(),&empty,token).unwrap())}let char_a=s.book.scope().unwrap();s.new_run().unwrap();let pending_id=s.book.active;assert!(s.book.fresh.contains(&pending_id));
  // Deliberately select another character and verify the pending A marker can
  // never be bypassed by automatic identity switching back from B.
  s.act("character/create",&format!("{}:0\tTemporary",game.key())).unwrap();s.auto=true;for _ in 0..2{assert!(!s.automatic_scope(b.clone(),&empty,(303,404)).unwrap())};assert_ne!(s.book.scope(),Some(char_a));s.connection_lost("title");let old=sample(&s,&[s.map.arenas[0].destination]);assert!(!s.automatic_scope(a.clone(),&old,token).unwrap());assert!(s.automatic_scope(a.clone(),&old,token).is_err());assert!(s.book.fresh.contains(&pending_id));assert!(s.book.runs[&pending_id].done.is_empty());
  s.connection_lost("retry");for _ in 0..2{assert!(!s.automatic_scope(a.clone(),&empty,token).unwrap())}assert_eq!(s.book.active,pending_id);assert!(!s.book.fresh.contains(&pending_id));assert_eq!(s.book.scope(),Some(char_a));fs::remove_dir_all(&s.data).unwrap();
 }
}
