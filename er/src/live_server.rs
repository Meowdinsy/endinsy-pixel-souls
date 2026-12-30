#![cfg(windows)]
#[path="ui_language.rs"] mod ui_language;
use crate::{live_map,live_state::{Tracker,Mode},live_windows::Game,response,response_dashboard,get_req,read_asset,HOST,uid};
use crate::live_source::{Source,generation_admission,GenerationAdmission};
use crate::live_profiles::{Profiles,Scope};
use crate::run_timer::{GoalOptions,GoalPlan};
use std::collections::{BTreeMap,BTreeSet};
use crate::live_identity::{AutoProfiles,Identity,SaveView,Plan,read_current_save};
use std::{fs,io::{self,Write},net::TcpListener,path::{Path,PathBuf},sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};
fn web_asset(root:&Path,name:&str,fallback:&[u8])->Vec<u8>{read_asset(&root.join("web").join(name),256*1024).ok().unwrap_or_else(||fallback.to_vec())}
// Only known-shaped sprite names; never allow path separators or arbitrary files.
fn valid_variant_art(code:&str)->bool{
 let Some((base,id))=code.split_once('-')else{return false};
 crate::er::valid_portrait(base)&&id.parse::<u32>().ok().is_some_and(|n|n!=0&&n.to_string()==id)
}
fn variant_art_manifest(root:&Path)->String{
 let dir=root.join("portraits-er-variants");
 let mut names=fs::read_dir(dir).into_iter().flatten().filter_map(|e|e.ok()).filter(|e|e.file_type().ok().is_some_and(|t|t.is_file())).filter_map(|e|{
  let file=e.file_name();let name=file.to_str()?.strip_suffix(".png")?;
  if valid_variant_art(name)&&e.metadata().ok().is_some_and(|m|m.len()>0&&m.len()<4*1024*1024){Some(name.to_owned())}else{None}
 }).collect::<Vec<_>>();
 names.sort();names.dedup();format!("[{}]",names.iter().map(|n|crate::er::json(n)).collect::<Vec<_>>().join(","))
}
fn save(path:&Path,t:&Tracker)->io::Result<()>{
 crate::safe_atomic_write(path,t.serialize().as_bytes())
}
fn state_path(root:&Path,layout:&live_map::Layout,profile:&str)->PathBuf{root.join("er-data").join(format!("live-{}-{}.txt",&layout.digest[..16],profile))}
// Timer goal v2: ordinary game ends on the one audited final arena.
// Randomizer already has the desired goal: its mapped main encounters.
// Fail closed if the ordinary final arena's evidence is absent or mismatched.
fn timer_goals(layout:&live_map::Layout)->std::collections::BTreeSet<u32>{
 const FINAL:u32=19000800;
 const RADAGON:u32=19000810;
 if !layout.vanilla{return layout.groups.values().filter(|g|g.main).map(|g|g.id).collect()}
 let verified=layout.groups.get(&FINAL).is_some_and(|g|g.id==FINAL&&g.flag==Some(FINAL)&&g.members.contains(&FINAL)&&g.members.contains(&RADAGON))
  &&[FINAL,RADAGON].iter().all(|id|layout.places.get(id).is_some_and(|p|p.group==FINAL));
 if verified{[FINAL].into_iter().collect()}else{Default::default()}
}
fn timer_options(layout:&live_map::Layout)->GoalOptions{
 let allowed=layout.groups.keys().copied().collect::<BTreeSet<_>>();
 let main=layout.groups.values().filter(|g|g.main).map(|g|g.id).collect::<BTreeSet<_>>();
 let mut presets=BTreeMap::from([("main".into(),main),("all".into(),allowed.clone())]);
 if layout.vanilla{presets.insert("final".into(),timer_goals(layout));}
 GoalOptions{mode:if layout.vanilla{"vanilla".into()}else{"random".into()},default:if layout.vanilla{"final".into()}else{"main".into()},allowed,presets}
}
fn parse_timer_goal(body:&str)->Result<(&str,&str,BTreeSet<u32>),String>{
 if body.len()>4096||!body.is_ascii(){return Err("Invalid goal request".into())}
 let mut parts=body.split('|');
 let scope=parts.next().ok_or("Missing goal scope")?;
 let kind=parts.next().ok_or("Missing goal kind")?;
 let raw=parts.next().ok_or("Missing goal IDs")?;
 if parts.next().is_some()||scope.len()>160||!scope.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')||!matches!(kind,"final"|"main"|"all"|"custom"){return Err("Invalid goal request".into())}
 let mut ids=BTreeSet::new();
 if !raw.is_empty(){for part in raw.split(','){
  let id:u32=part.parse().map_err(|_|"Invalid goal ID")?;
  if id==0||part!=id.to_string()||!ids.insert(id)||ids.len()>512{return Err("Invalid or duplicate goal ID".into())}
 }}
 if (kind=="custom")!=(!ids.is_empty()){return Err("Select nonempty custom targets or an empty preset list".into())}
 Ok((scope,kind,ids))
}
fn goal_json(plan:&GoalPlan,options:&GoalOptions,run:&str)->String{
 let j=crate::er::json;
 let ids=|set:&BTreeSet<u32>|set.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
 let presets=options.presets.iter().filter(|(_,g)|!g.is_empty()).map(|(kind,g)|format!("{{\"kind\":{},\"count\":{}}}",j(kind),g.len())).collect::<Vec<_>>().join(",");
 // Catalog is sourced exclusively from fixed arena metadata; no hidden source names.
 let items=options.allowed.iter().map(|id|{
  let (name,location,_)=live_map::arena_meta(*id);
  format!("{{\"id\":{},\"name\":{},\"location\":{}}}",id,j(name),j(location))
 }).collect::<Vec<_>>().join(",");
 format!("{{\"scope\":{},\"run\":{},\"game\":\"er\",\"mode\":{},\"kind\":{},\"goals\":[{}],\"locked\":{},\"pendingKind\":{},\"pendingGoals\":[{}],\"presets\":[{}],\"items\":[{}]}}",
  plan.scope.as_deref().map(j).unwrap_or_else(||j("")),j(run),j(&options.mode),j(&plan.kind),ids(&plan.goals),plan.locked,j(&plan.pending_kind),ids(&plan.pending_goals),presets,items)
}
// A durable marker in the existing valid run ID distinguishes explicit New
// Run from profile/source switching, even when a timer reference disappears.
// Tracker format and older IDs remain unchanged.
fn next_run_id(reset:bool)->String{
 let id=uid();if reset{format!("attempt-{id}")}else{id}
}
fn explicit_attempt(run:&str)->bool{run.starts_with("attempt-")}
fn timer_scope(run:&str,vanilla:bool,writable:bool)->Option<String>{
 if vanilla{writable.then(||format!("{run}-g2"))}else{Some(run.to_owned())}
}
fn timer_category(digest:&str,cycle:u32,vanilla:bool)->String{format!("{digest}-{cycle}-main{}",if vanilla{"-g2"}else{""})}
fn timer_world_live(observed:Option<u64>,current:Option<u64>,enabled:bool,exiting:bool)->bool{
 observed.is_some()&&observed==current&&enabled&&!exiting
}
// A changed log digest cannot be accepted against unchanged event files,
// even when the randomizer overwrote the same pathname. A same-data New
// Run remains legal without demanding a process restart.
fn seed_events_ready(old_digest:&str,new_digest:&str,events_unchanged:bool)->bool{
 !events_unchanged||old_digest==new_digest
}
fn blocked_after_reload(restart:bool,switching:bool,current:Option<u32>,prior:Option<u32>)->Option<u32>{
 if switching{None}else if restart{current.or(prior)}else{prior}
}
fn still_blocked(blocked:Option<u32>,current:Result<Option<u32>,String>)->bool{
 // An unknown PID (including an offline-access guard error) is not proof
 // that the previous process exited. Preserve the restart gate on failure.
 blocked.is_some()&&!current.is_ok_and(|pid|pid!=blocked)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct RandomContext{pid:u32,player:u64,character:Option<(u8,u32)>}
fn random_context(t:&mut Tracker,previous:&mut Option<RandomContext>,now:RandomContext){
 // Pending false→true evidence must not survive a different loaded world
 // or character even when no invalid/title frame was sampled.
 if previous.is_some_and(|old|old!=now){t.disconnect("Изменился игровой мир; проверяю заново");}
 *previous=Some(now);
}
struct DeathRead{run:String,revision:u64,pid:u32,who:Identity,count:u32}
struct Shared{t:Tracker,path:PathBuf,dirty:bool,reload:bool,next_vanilla:Option<bool>,lang_path:PathBuf,lang:std::cell::Cell<bool>,manual:Profiles,auto:AutoProfiles,timer:crate::run_timer::Timer,death:crate::death_counter::DeathCounter}
impl Shared {
 fn locale(&self)->bool{if let Ok(en)=ui_language::read(&self.lang_path){self.lang.set(en);}self.lang.get()}
 fn set_locale(&self,value:&str)->Result<(),String>{let en=match value{"en"=>true,"ru"=>false,_=>return Err("Invalid language".into())};ui_language::write(&self.lang_path,en).map_err(|e|format!("Cannot save UI language: {e}"))?;self.lang.set(en);Ok(())}
 // Native death evidence is independent of boss-gauge/event flags. A
 // fallback is permitted in vanilla only for an already verified automatic
 // profile; manual/unbound or changed character identities fail closed.
 fn death_candidate(&self,pid:u32,who:Identity,count:u32,independent:bool)->Option<DeathRead>{
  if !self.death.enabled()||self.reload{return None}
  if self.t.layout.vanilla{
   if !self.manual.writable()||!self.manual.selected.as_ref().is_some_and(|s|s.cycle==who.cycle){return None}
   if independent&&(!self.auto.automatic||!self.auto.current.as_ref().is_some_and(|(id,_,p)|*id==who&&*p==pid)){return None}
  }
  Some(DeathRead{run:self.t.run.clone(),revision:self.manual.revision,pid,who,count})
 }
 fn death_commit_read(&mut self,read:Option<DeathRead>,current:Option<(u32,Identity)>,enabled:bool){
  // The HTTP thread can change the run/profile or disable tracking between
  // sampling and committing. Check the same scope and full native identity.
  let sample=read.filter(|d|enabled&&!self.reload&&d.run==self.t.run&&d.revision==self.manual.revision&&current==Some((d.pid,d.who))).map(|d|(d.pid,d.who,d.count));
  self.death_sync(sample);
 }
 // The classifier is committed only after the tracker increment is durable.
 // Keep the previous candidate on disk failure so the next coherent poll can
 // retry exactly once. Manual edits never alter the native game count.
 fn death_sync(&mut self,sample:Option<(u32,Identity,u32)>){
  let sample=sample.filter(|(_,id,_)|self.death.enabled()&&!self.reload
   &&(!self.t.layout.vanilla||self.manual.writable()&&self.manual.selected.as_ref().is_some_and(|s|s.cycle==id.cycle)));
  let Some((pid,id,count))=sample else{self.death.reset();return};
  if self.dirty{return}
  let key=format!("{}:{}:{}:{}:{}",self.t.run,pid,id.slot,id.cycle,id.player);
  let mut next=self.death.clone();let delta=next.observe(Some((key,count)));
  if delta==0{self.death=next;return}
  let path=self.path.clone();
  match self.t.manual_transaction(|t|{t.deaths=t.deaths.saturating_add(delta);true},|t|save(&path,t)){
   Ok(true)=>self.death=next,
   Ok(false)=>{},
   Err(e)=>{eprintln!("Death counter save failed: {e}");self.t.status="Не удалось сохранить счётчик смертей".into();}
  }
 }
 fn timer_sync(&mut self,live:bool,automatic:bool,preplayed:bool){
  // Never publish a timer observation for an uncommitted victory. On a
  // save error close the clock; the later recovered win is partial, not PB.
  if self.dirty{let base=timer_scope(&self.t.run,self.t.layout.vanilla,self.manual.writable());self.timer.storage_gap(base.as_deref());return}
  let plan=match self.goal_plan(){Ok(p)=>p,Err(_)=>return};
  self.timer.observe(plan.scope.as_deref(),&plan.category,&self.t.wins,&plan.goals,live&&self.t.connected&&!self.reload,automatic,Instant::now());
  if preplayed{self.timer.disqualify();}
 }
 fn goal_params(&self)->(Option<String>,String,GoalOptions){
  let scope=timer_scope(&self.t.run,self.t.layout.vanilla,self.manual.writable());
  let category=timer_category(&self.t.layout.digest,self.manual.selected.as_ref().filter(|_|self.t.layout.vanilla).map(|s|s.cycle).unwrap_or(0),self.t.layout.vanilla);
  (scope,category,timer_options(&self.t.layout))
 }
 fn goal_plan(&mut self)->Result<GoalPlan,String>{
  let (scope,category,options)=self.goal_params();
  if explicit_attempt(&self.t.run){if let Some(base)=scope.as_deref(){self.timer.expect_previous(base);}}
  self.timer.goal_plan(scope.as_deref(),&category,&options)
 }
 fn goal_view(&mut self)->Result<String,String>{
  let options=timer_options(&self.t.layout);
  let plan=self.goal_plan()?;
  Ok(goal_json(&plan,&options,&self.t.run))
 }
 fn goal_action(&mut self,body:&str)->Result<String,String>{
  if self.reload||self.dirty{return Err("Tracker state unavailable".into())}
  let (expected,kind,ids)=parse_timer_goal(body)?;
  let (scope,category,options)=self.goal_params();
  let plan=self.timer.configure_goal(expected,scope.as_deref(),&category,&options,kind,&ids)?;
  // A queued goal must not pause or disturb the currently running clock.
  if !plan.locked{self.timer_sync(false,false,false);}
  Ok(goal_json(&plan,&options,&self.t.run))
 }
 fn timer_view(&self)->String{
  let random=!self.t.layout.vanilla;let j=crate::er::json;
  let mut r=self.timer.view(|id|if random{let (name,_,_)=live_map::arena_meta(id);if name.is_empty(){id.to_string()}else{name.to_string()}}else{self.t.seen.iter().find(|(g,_)|*g==id).and_then(|(_,ds)|ds.last()).and_then(|d|self.t.layout.places.get(d)).map(|p|p.name.clone()).unwrap_or_else(||id.to_string())},j);
  let locations=if random{self.timer.split_ids().into_iter().map(|id|{let(_,loc,_)=live_map::arena_meta(id);format!("\"{id}\":{}",j(loc))}).collect::<Vec<_>>().join(",")}else{String::new()};
  r.pop();format!("{r},\"run\":{},\"game\":\"er\",\"en\":{},\"arenaMode\":{random},\"splitLocations\":{{{locations}}},\"goalKind\":{}}}",crate::er::json(&self.t.run),self.locale(),crate::er::json(self.timer.goal_kind().unwrap_or(if self.t.layout.vanilla{"final"}else{"main"})))
 }
 fn profile_json(&self,text:String)->String{
  let mut t=self.manual.add_json(text,&self.t.layout);
  t.pop();t=format!("{t},\"en\":{},\"timerOverlay\":{},\"deathAuto\":{},\"deathAutoReady\":{}}}",self.locale(),self.timer.widget_enabled(),self.death.enabled(),self.death.ready());
  if !self.t.layout.vanilla{return t}
  let identity=if self.auto.automatic{"auto"}else if self.manual.writable()&&self.auto.current.is_some(){"manual"}else{"unknown"};
  t=t.replace("\"characterIdentity\":\"manual\"",&format!("\"characterIdentity\":\"{identity}\""));t.pop();
  let slot=self.auto.current.as_ref().map(|x|(u32::from(x.0.slot)+1).to_string()).unwrap_or("null".into());
  let err=self.auto.error.as_ref().map(|x|crate::er::json(x)).unwrap_or("null".into());
  format!("{t},\"characterSlot\":{slot},\"characterAutoError\":{err}}}")
 }
 fn snapshot(&self)->String{self.profile_json(self.t.snapshot())}
 fn dashboard(&self)->String{self.profile_json(self.t.dashboard())}
 fn disconnect(&mut self,msg:&str){self.death.reset();if self.t.layout.vanilla{self.manual.invalidate();self.auto.automatic=false}self.t.disconnect(msg)}
 fn finish_identity(&mut self,snapshot:Option<SaveView>){if self.t.layout.vanilla{self.auto.leave(snapshot)}}
 fn auto_scope(&mut self,identity:Identity,save:SaveView,pid:u32,baseline:&std::collections::BTreeMap<u32,Option<bool>>)->Result<bool,String>{
  let token=(pid,identity.player);let was_auto=self.auto.automatic;
  let check_needed=!was_auto||self.auto.current.as_ref().is_none_or(|(old,v,_)|old.slot!=identity.slot||old.cycle!=identity.cycle||v.account!=save.account||v.slots[identity.slot as usize]!=save.slots[identity.slot as usize]);
  if check_needed {if let Err(e)=crate::live_identity::verify_slot(&save,identity.slot){self.manual.invalidate();self.auto.suspend_save_read(identity,pid,Some(&save.account));return Err(e)}}
  let plan=match self.auto.plan(identity,save,pid){Ok(p)=>p,Err(e)=>{if was_auto{self.manual.invalidate();}return Err(e)}};
  let scope=match plan{Plan::Existing(s)=>s,Plan::New=>self.manual.create(&format!("Персонаж · слот {}",identity.slot+1),identity.cycle)?};
  if self.manual.selected.as_ref()!=Some(&scope){self.install_scope(Some(scope.clone()))?;}
  self.auto.commit(&scope,true)?;
  // Reconcile proven true flags even for an existing profile after a verified reconnect.
  // Preserve manual marks, history and encounter order. Never import before binding.
  // A later optional win after an already finished ordinary run does
  // not retroactively invalidate its terminal time.
  let already_finished=self.goal_plan().ok().is_some_and(|p|!p.goals.is_empty()&&p.goals.is_subset(&self.t.wins));
  let imported=self.t.import_baseline(baseline);self.dirty|=imported;if self.dirty{self.persist().map_err(|e|e.to_string())?;}
  self.manual.auto_confirm(token);
  Ok(imported&&!already_finished)
 }
 fn persist(&mut self)->io::Result<()>{
  // Existing ordinary data without a confirmed character is an immutable
  // legacy archive. View settings are allowed in-memory only.
  if !self.t.layout.vanilla||self.manual.writable(){save(&self.path,&self.t)?}
  self.dirty=false;Ok(())
 }
 fn install_scope(&mut self,scope:Option<Scope>)->Result<(),String>{
  if self.dirty{self.persist().map_err(|e|e.to_string())?;}
  let (next,path)=self.manual.load_scope(self.t.layout.clone(),scope.as_ref(),&self.t)?;
  self.manual.select(scope);self.t=next;self.path=path;self.dirty=false;self.death.reset();
  self.t.disconnect(if self.manual.writable(){"Выбран персонаж и цикл; подтверди в игровом мире"}else{"Непривязанный прогресс (только просмотр)"});
  Ok(())
 }
 fn character_action(&mut self,req:&str,body:&str)->Result<(),String>{
  if !self.t.layout.vanilla{return Err("Профили персонажей доступны только в обычной игре".into())}
  match req{
   "/live/character/create"=>{let (cycle,name)=body.split_once('\t').ok_or("Укажи цикл и имя персонажа")?;let scope=self.manual.create(name,cycle.parse().map_err(|_|"Неверный цикл")?)?;self.install_scope(Some(scope))},
   "/live/character/select"=>{let scope=Scope::parse(body)?;self.install_scope(Some(scope))},
   "/live/character/confirm"=>{
    self.manual.confirm()?;
    if let Some(scope)=self.manual.selected.clone(){if self.auto.current.is_some(){
     if let Err(e)=self.auto.commit(&scope,false){self.manual.invalidate();return Err(e)}
    }}
    Ok(())
   },
   "/live/character/legacy"=>self.install_scope(None),
   "/live/character/import-legacy"=>{if self.dirty{self.persist().map_err(|e|e.to_string())?;}let next=self.manual.import_legacy(&self.t)?;self.t=next;self.death.reset();self.t.disconnect("Старый прогресс явно импортирован; оригинал сохранён");Ok(())},
   _=>Err("Неизвестное действие с профилем".into())
  }
 }
 fn replace_run(&mut self,layout:live_map::Layout,path:PathBuf,reset:bool,source_mode:Option<&Path>)->Result<(),String>{
  // Keep the previous seed's state intact. Commit the new run only after saving it.
  if self.dirty{self.persist().map_err(|e|e.to_string())?;}
  let mut next=Tracker::new(layout,next_run_id(reset));next.mode=self.t.mode;next.show_deaths=self.t.show_deaths;
  let previous_base=if reset{
   let old_base=timer_scope(&self.t.run,self.t.layout.vanilla,self.manual.writable());
   let new_base=if next.layout.vanilla{format!("{}-g2",next.run)}else{next.run.clone()};
   // Stage the frozen reference (or explicit empty reference when old timer
   // unavailable) before committing a new tracker ID. Never silently fall
   // back to a PB if the reference write itself fails.
   self.timer.link_previous(old_base.as_deref(),&new_base)?;
   Some(new_base)
  }else{None};
  let result=(||->Result<(),String>{
   if !reset&&path.exists(){next.restore(&crate::live_profiles::read_progress(&path).map_err(|e|e.to_string())?)?;}else if reset||!next.layout.vanilla{if reset{crate::live_profiles::archive_reset(&path).map_err(|e|format!("Не удалось сохранить копию прежнего забега: {e}"))?;}save(&path,&next).map_err(|e|e.to_string())?;}
   if let Some(mode_file)=source_mode{crate::live_profiles::persist_source_mode(mode_file,next.layout.vanilla).map_err(|e|format!("Не удалось сохранить выбранный режим: {e}"))?;}
   Ok(())
  })();
  if let Err(e)=result{
   if let Some(base)=previous_base.as_deref(){if let Err(clean)=self.timer.abort_previous(base){eprintln!("Previous timer rollback: {clean}");}}
   return Err(e);
  }
  if let Some(base)=previous_base.as_deref(){self.timer.commit_previous(base);}
  self.t=next;self.path=path;self.dirty=false;self.death.reset();Ok(())
 }
}
fn save_for_shutdown(s:&mut Shared)->Result<(),String>{
 if s.dirty{s.persist().map_err(|e|format!("ER progress: {e}"))?;}
 s.timer.flush_checked().map_err(|e|format!("ER timer: {e}"))
}
pub fn serve(root:PathBuf,log:Option<PathBuf>,events:PathBuf,profile:String,confirmed:Option<u32>)->Result<(),String>{
 if profile.is_empty()||profile.len()>32||!profile.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_'){return Err("Invalid run profile".into())}
 let log_dir=log.as_ref().and_then(|p|p.parent()).map(Path::to_path_buf).unwrap_or_else(||events.parent().unwrap_or(Path::new(".")).join("spoiler_logs"));
 let mut source=if let Some(log)=log{let log=log.canonicalize().map_err(|e|e.to_string())?;let fresh=Source::capture(&log_dir,&events)?;if fresh.log!=log{return Err("Выбранный лог не соответствует последнему сиду".into())}Some(fresh)}else{None};
 let vanilla_path=root.join("research").join("er-vanilla-map.tsv");
 let layout=if let Some(s)=&source{s.load_checked(&log_dir,&events)?}else{live_map::load_static(&vanilla_path)?};
 println!("Seed {}, {} placements, {} arenas ({} main), {} gauge IDs from {} events, {} final flag candidates",layout.seed,layout.places.len(),layout.groups.len(),layout.main_count(),layout.gauge.len(),layout.events,layout.groups.values().filter(|g|g.flag.is_some()).count());
 let initial_path=state_path(&root,&layout,&profile);
 let new=!initial_path.exists();let mut t=Tracker::new(layout,uid());
 if !new{t.restore(&crate::live_profiles::read_progress(&initial_path).map_err(|e|e.to_string())?)?;}
 let listener=TcpListener::bind(HOST).map_err(|e|e.to_string())?;listener.set_nonblocking(true).map_err(|e|e.to_string())?;
 // A fresh run must have a durable ID even before its first boss. Bind first, so a duplicate server cannot create the file.
 if new&&!t.layout.vanilla{save(&initial_path,&t).map_err(|e|e.to_string())?;}
 if t.layout.vanilla{t.disconnect("Выбери персонажа и цикл; непривязанный прогресс только для просмотра");}
 let manual=Profiles::load(&root,&profile);let auto=AutoProfiles::load(&root,&profile);
 let shared=Arc::new(Mutex::new(Shared{t,path:initial_path,dirty:false,reload:false,next_vanilla:None,lang_path:ui_language::path(&root),lang:std::cell::Cell::new(false),manual,auto,timer:crate::run_timer::Timer::new(root.join("er-data").join("timer"),crate::safe_atomic_write),death:crate::death_counter::DeathCounter::new(root.join("er-data").join("death-mode.txt"))}));let exit=Arc::new(AtomicBool::new(false));let enabled=Arc::new(AtomicBool::new(true));
 let ws=shared.clone();let ex=exit.clone();let en=enabled.clone();let worker_root=root.clone();
 let worker=thread::spawn(move||{
  let mut game=None::<Game>;let mut last_check=Instant::now()-Duration::from_secs(8);let mut last_connect=Instant::now()-Duration::from_secs(2);let mut connect_delay=Duration::from_secs(2);let mut invalid=0u32;let mut source_changed=false;let mut reload_error=None::<String>;let mut blocked_pid=None::<u32>;let mut import=if new{confirmed}else{None};let mut last_random_context=None;
  while !ex.load(Ordering::Relaxed){
   let mut timer_world=None;let mut timer_automatic=false;let mut timer_imported=false;let mut death_read=None;
   if ws.lock().unwrap().reload{
    // New run is a transaction. Pause reads, discover the newest log and validate
    // a stable event directory before touching either progress or the layout.
    let (target,switching)={let s=ws.lock().unwrap();(s.next_vanilla.unwrap_or(s.t.layout.vanilla),s.next_vanilla.is_some())};
    let requested=(||->Result<(Option<Source>,live_map::Layout),String>{
     if switching&&Game::current_pid()?.is_some(){return Err("Сначала выйди из игры, затем переключи режим".into())}
     if target{return Ok((None,live_map::load_static(&vanilla_path)?))}
     let fresh=Source::capture(&log_dir,&events)?;
     thread::sleep(Duration::from_millis(650));
     if !fresh.matches(&log_dir,&events){return Err("Файлы рандомайзера ещё меняются".into())}
     let layout=fresh.load_checked(&log_dir,&events)?;
     if source.as_ref().is_some_and(|old|!seed_events_ready(&ws.lock().unwrap().t.layout.digest,&layout.digest,fresh.events==old.events)){return Err("Новый лог есть, но игровые события ещё не обновились".into())}
     Ok((Some(fresh),layout))
    })();
    let result=requested.and_then(|(fresh,layout)|{
     let mut s=ws.lock().unwrap();
     let restart=fresh.as_ref().zip(source.as_ref()).is_some_and(|(new,old)|new.events!=old.events)
      ||s.t.layout.digest!=layout.digest||s.t.layout.vanilla!=layout.vanilla;
     let path=if !switching&&layout.vanilla{s.path.clone()}else{state_path(&worker_root,&layout,&profile)};
     if ex.load(Ordering::Relaxed){return Err("Трекер выключен".into())}
     if switching&&Game::current_pid()?.is_some(){return Err("Игра запущена; закрой её перед сменой режима".into())}
     // Capture the current offline PID independently of the detector handle.
     // A failed/disabled detector may have no handle to the old running game.
     let current=if restart&&!switching{Game::current_pid()?}else{None};
     let mode_file=worker_root.join("er-data").join("source-mode.txt");
     s.replace_run(layout,path,!switching,if switching{Some(mode_file.as_path())}else{None})?;

     if switching{s.manual.select(None);}else{s.manual.invalidate();}s.auto.invalidate();
     blocked_pid=blocked_after_reload(restart,switching,current,blocked_pid);
     source=fresh;source_changed=false;reload_error=None;game=None;import=None;last_random_context=None;
     last_check=Instant::now();last_connect=Instant::now()-Duration::from_secs(2);connect_delay=Duration::from_secs(2);invalid=0;
     s.disconnect(if switching{"Режим загружен; ожидаю игру"}else{"Новый забег загружен; ожидаю игру"});
     Ok(())
    });
    let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}s.reload=false;s.next_vanilla=None;
    if let Err(e)=result{reload_error=Some(format!("Не удалось загрузить: {e}. Повтори после устранения причины"));s.disconnect(reload_error.as_deref().unwrap());}
   }
   if last_check.elapsed()>=Duration::from_secs(3){
    last_check=Instant::now();
    if source.as_ref().is_some_and(|s|!s.matches(&log_dir,&events)){source_changed=true;game=None;}
    if game.as_ref().is_some_and(|g|!g.allowed()){game=None;let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}s.auto.invalidate();s.disconnect("Ожидание офлайн-игры");}
   }
   if source_changed||reload_error.is_some()||!en.load(Ordering::Relaxed){
    game=None;let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}s.auto.invalidate();if !s.reload{s.disconnect(if let Some(e)=&reload_error{e}else if source_changed{"Новый сид: нажми «Новый забег»"}else{"Автосчёт выключен"});}
   }else{
    if game.as_ref().is_some_and(|g|!g.running()){game=None;let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}s.finish_identity(read_current_save().ok());s.disconnect("Игра закрыта; ожидаю перезапуска");}
    if game.is_none()&&last_connect.elapsed()>=connect_delay{
     {let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}if s.t.layout.vanilla{s.auto.observe_idle(read_current_save().ok());}}
     last_connect=Instant::now();
     // Avoid connecting a new layout to a process that still has the old seed loaded.
     if source.as_ref().is_some_and(|s|!s.matches(&log_dir,&events)){source_changed=true;}
     else if blocked_pid.is_some()&&still_blocked(blocked_pid,Game::current_pid()){ws.lock().unwrap().disconnect("Новый сид загружен; перезапусти игру (трекер закрывать не нужно)");}
     else{blocked_pid=None;match Game::connect(){Ok(Some(g))=>{
      // Cold startup must not bypass hot-reload's old-world PID gate.
      // Query process creation only for randomizer, before any game-state reads.
      match generation_admission(source.as_ref(),source.as_ref().and_then(|_|g.creation_time())){
       GenerationAdmission::Allowed=>{println!("Read-only PID {}",g.pid);game=Some(g);invalid=0;connect_delay=Duration::from_secs(2);},
       GenerationAdmission::OlderProcess=>{blocked_pid=Some(g.pid);connect_delay=Duration::from_secs(2);ws.lock().unwrap().disconnect("Новый сид загружен; перезапусти игру (трекер закрывать не нужно)");},
       GenerationAdmission::UnknownTime=>{connect_delay=Duration::from_secs(15);ws.lock().unwrap().disconnect("Не удалось подтвердить время запуска игры; автосчёт рандомайзера приостановлен");},
      }
     },Ok(None)=>{connect_delay=Duration::from_secs(2);ws.lock().unwrap().disconnect("Ожидание игры")},Err(e)=>{connect_delay=Duration::from_secs(if e.contains("Версия Elden Ring не проверена"){15}else{2});ws.lock().unwrap().disconnect(&e)}}last_connect=Instant::now();}

    }
    if let Some(g)=&game{
     let result=(||->Option<(Vec<(u32,u64)>,std::collections::BTreeMap<u32,Option<bool>>,Option<(Identity,Result<SaveView,String>)>,Option<(u32,u64)>,std::collections::BTreeMap<u32,Option<bool>>,u64,u64,Option<Identity>)>{
      let vanilla={let s=ws.lock().unwrap();if s.reload{return None}s.t.layout.vanilla};
      let world=g.player_instance()?;
      let token=if vanilla{Some((g.pid,world))}else{None};
      let identity=if vanilla{g.character_identity().map(|i|(i,read_current_save()))}else{None};
      let random_identity=if !vanilla{g.character_identity()}else{None};
      let before=g.gauges()?;let f=g.flags()?;
      let (needed,baseline_flags,revision)={let s=ws.lock().unwrap();if s.reload||vanilla!=s.t.layout.vanilla{return None}
       let baseline=if vanilla&&(!s.auto.automatic||identity.as_ref().is_some_and(|(id,_)|s.auto.current.as_ref().is_none_or(|x|x.0.slot!=id.slot||x.0.cycle!=id.cycle))) {s.t.layout.groups.iter().filter_map(|(&id,a)|a.flag.map(|f|(id,f))).collect::<Vec<_>>()}else{vec![]};
       (s.t.needed_readings(&before),baseline,s.manual.revision)};
      let values=needed.into_iter().map(|(id,flag)|(id,f.read(g,flag))).collect();
      let baseline=baseline_flags.into_iter().map(|(id,flag)|{let a=f.read(g,flag);let b=f.read(g,flag);(id,if a==b{a}else{None})}).collect();
      if !f.coherent(g)||g.gauges()?!=before||g.player_instance()!=Some(world)||identity.as_ref().is_some_and(|(id,_)|g.character_identity()!=Some(*id))
       ||random_identity.is_some_and(|id|g.character_identity()!=Some(id)){return None}
      Some((before,values,identity,token,baseline,revision,world,random_identity))
     })();
     if let Some((names,values,identity,token,baseline,revision,world,random_identity))=result{
      invalid=0;let mut s=ws.lock().unwrap();if !s.reload&&s.manual.revision==revision&&en.load(Ordering::Relaxed)&&!ex.load(Ordering::Relaxed){
       // The timer distinguishes newly observed boss completion from
       // existing flags imported during character/reconnect reconciliation.
       let prior_run=s.t.run.clone();let prior_count=s.t.wins.len();
       let permitted=if let Some((id,Ok(save)))=identity {
        let token=(g.pid,id.player);
        match s.auto_scope(id,save,g.pid,&baseline){Ok(imported)=>{timer_imported=imported;true},Err(e)=>{
         s.auto.error=Some(e.clone());let p=s.manual.observe_world(token);
         // Explicit approval is required only when the selected persisted
         // profile matches this game's cycle, with current slot provenance.
         let approved=p&&s.manual.selected.as_ref().is_some_and(|sc|sc.cycle==id.cycle);
         if !approved{s.t.disconnect(&e);}
         approved
        }}
       }else if let Some(tok)=token{
        if s.auto.automatic{s.manual.invalidate();}
        if let Some((id,Err(_)))=identity{s.auto.suspend_save_read(id,g.pid,None);}else{s.auto.invalidate();}
        s.auto.error=Some("Идентификатор или аккаунт сохранения не удалось проверить; доступна явная ручная привязка".into());
        let p=s.manual.observe_world(tok);
        if !p{s.t.disconnect("Ожидание подтверждённого персонажа");}
        p
       }else{true};
       if permitted{
        if !s.t.layout.vanilla{random_context(&mut s.t,&mut last_random_context,RandomContext{pid:g.pid,player:world,character:random_identity.map(|i|(i.slot,i.cycle))});}
        if let Some(d)=import.take(){
         let flag=s.t.layout.places.get(&d).and_then(|p|s.t.layout.groups.get(&p.group)).and_then(|a|a.flag);
         if let Some(flag)=flag{if g.flags().and_then(|f|f.read(g,flag))==Some(true){let c=s.t.import_confirmed(d,true);s.dirty|=c;timer_imported|=c;}}
        }
        let detector_only=prior_run==s.t.run&&prior_count==s.t.wins.len()&&!timer_imported;
        let c=s.t.observe_readings(&names,&values);s.dirty|=c;timer_world=Some(world);timer_automatic=detector_only;
        if s.death.enabled(){death_read=g.native_deaths().filter(|(who,_)|who.player==world).and_then(|(who,n)|s.death_candidate(g.pid,who,n,false));}
       }
      }
     }else{
      invalid+=1;
      let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}
      if s.death.enabled()&&en.load(Ordering::Relaxed)&&!ex.load(Ordering::Relaxed){
       // A transient boss-memory read failure doesn't imply the native
       // death counter is unavailable. Recheck it through its own guard.
       death_read=g.native_deaths().and_then(|(who,n)|s.death_candidate(g.pid,who,n,true));
      }
      if !s.reload&&(s.t.layout.vanilla||invalid>=3){
       if death_read.is_some(){s.t.disconnect("Полоски босса недоступны; счётчик смертей активен");}
       else{if s.t.layout.vanilla&&g.player_instance().is_none(){s.finish_identity(read_current_save().ok());}s.disconnect("Игра загружается / нет данных");}
      }
     }
    }
   }
   {
    let mut s=ws.lock().unwrap();if ex.load(Ordering::Relaxed){break;}
    if s.dirty{if let Err(e)=s.persist(){eprintln!("Save failed: {e}");s.t.status="Не удалось сохранить прогресс".into()}}
    // An invalid/blocked sample cannot keep the timer running through
    // loading or an identity gap, even if an earlier sample was connected.
    let enabled_now=en.load(Ordering::Relaxed);let exiting=ex.load(Ordering::Relaxed);
    let in_world=timer_world_live(timer_world,game.as_ref().and_then(|g|g.player_instance()),enabled_now,exiting);
    let death_identity=death_read.as_ref().and_then(|_|game.as_ref()).and_then(|g|g.character_identity().map(|id|(g.pid,id)));
    s.death_commit_read(death_read,death_identity,enabled_now&&!exiting);
    s.timer_sync(in_world,timer_automatic&&enabled_now&&!exiting,timer_imported);
   }
   thread::sleep(Duration::from_millis(250));
  }
 });
 println!("Live tracker: http://{HOST}/");
 while !exit.load(Ordering::Relaxed){
  let (mut stream,_)=match listener.accept(){Ok(x)=>x,Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{thread::sleep(Duration::from_millis(20));continue},Err(e)=>{eprintln!("{e}");break}};
  let Ok((method,uri,headers,body))=get_req(&mut stream)else{let _=response(&mut stream,"400 Bad Request","text/plain",b"Invalid request");continue};
  if headers.iter().any(|(k,v)|k=="sec-fetch-site"&&v.eq_ignore_ascii_case("cross-site"))&&!(method=="GET"&&matches!(uri.split('?').next().unwrap_or(""),"/"|"/obs"|"/timer"|"/timer-obs")&&headers.iter().any(|(k,v)|k=="sec-fetch-mode"&&v=="navigate")&&headers.iter().any(|(k,v)|k=="sec-fetch-dest"&&v=="document")){let _=response(&mut stream,"403 Forbidden","text/plain",b"Cross-site browser request");continue;}
  let req=uri.split('?').next().unwrap_or("");
  let result=if method=="GET"{
   match req{
    "/live/shutdown-capability"=>response(&mut stream,"200 OK","text/plain",b"EPS-ER-SHUTDOWN-V1"),
    "/timer"|"/timer-obs"=>response(&mut stream,"200 OK","text/html; charset=utf-8",&web_asset(&root,"timer.html",include_bytes!("../web/timer.html"))),
    "/timer.js"=>response(&mut stream,"200 OK","application/javascript",&web_asset(&root,"timer.js",include_bytes!("../web/timer.js"))),
    "/timer.css"=>response(&mut stream,"200 OK","text/css",&web_asset(&root,"timer.css",include_bytes!("../web/timer.css"))),
    "/timer-goals"=>{let data=shared.lock().unwrap().goal_view();match data{Ok(data)=>response(&mut stream,"200 OK","application/json",data.as_bytes()),Err(e)=>response(&mut stream,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())}},
    "/timer-state"=>{let data=shared.lock().unwrap().timer_view();response(&mut stream,"200 OK","application/json",data.as_bytes())},
    "/"=>response_dashboard(&mut stream,"200 OK","text/html; charset=utf-8",&web_asset(&root,"live.html",include_bytes!("../web/live.html"))),
    "/obs"=>response(&mut stream,"200 OK","text/html; charset=utf-8",&web_asset(&root,"live.html",include_bytes!("../web/live.html"))),
    "/er.css"=>response(&mut stream,"200 OK","text/css",&web_asset(&root,"live.css",include_bytes!("../web/live.css"))),
    "/er.js"=>response(&mut stream,"200 OK","application/javascript",&web_asset(&root,"live.js",include_bytes!("../web/live.js"))),
    "/state"=>{let data=shared.lock().unwrap().snapshot();response(&mut stream,"200 OK","application/json",data.as_bytes())},
    "/dashboard-state"=>{let data=shared.lock().unwrap().dashboard();response(&mut stream,"200 OK","application/json",data.as_bytes())},
    "/art-variants"=>response(&mut stream,"200 OK","application/json",variant_art_manifest(&root).as_bytes()),
    _=>if let Some(code)=req.strip_prefix("/art/").and_then(|x|x.strip_suffix(".png")){
       let dir=if crate::er::valid_portrait(code){Some("portraits-er")}else if valid_variant_art(code){Some("portraits-er-variants")}else{None};
       if let Some(dir)=dir{match read_asset(&root.join(dir).join(format!("{code}.png")),4*1024*1024){Ok(data)=>response(&mut stream,"200 OK","image/png",&data),_=>response(&mut stream,"404 Not Found","text/plain",b"No portrait")}}
       else{response(&mut stream,"404 Not Found","text/plain",b"Invalid portrait")}
     }else{response(&mut stream,"404 Not Found","text/plain",b"Not found")}
   }
  }else if method=="POST"{
   let h=|k:&str|headers.iter().find(|(n,_)|n==k).map(|(_,v)|v.as_str());
   if h("origin")!=Some("http://127.0.0.1:17848")||h("x-endinsy-local")!=Some("1"){response(&mut stream,"403 Forbidden","text/plain",b"Local client only")}
   else{
    let mut s=shared.lock().unwrap();
    if req=="/live/lang"{
     match s.set_locale(&body){Ok(())=>response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes()),Err(e)=>response(&mut stream,"400 Bad Request","text/plain; charset=utf-8",e.as_bytes())}
    }else if req=="/live/shutdown-all"{
     // Strict existing Host, Origin and local-client validation remains in
     // force. Shutdown is application-wide, not tied to a changing run ID.
     if uri!=req||!body.is_empty(){response(&mut stream,"400 Bad Request","text/plain",b"Invalid global shutdown command")}
     else if s.reload{response(&mut stream,"409 Conflict","text/plain",b"Seed reload in progress")}
     else{match save_for_shutdown(&mut s){
      Ok(())=>{exit.store(true,Ordering::Relaxed);response(&mut stream,"200 OK","text/plain",b"EPS-ER-SHUTDOWN-ACCEPTED")},
      Err(e)=>response(&mut stream,"500 Internal Server Error","text/plain; charset=utf-8",e.as_bytes())
     }}
    }else if !s.t.accepts_action_run(h("x-endinsy-run")){
     response(&mut stream,"409 Conflict","text/plain; charset=utf-8","Этот забег уже сменился; обнови вкладку и повтори".as_bytes())
    }else if req=="/live/death-mode"{
     let result=if h("x-endinsy-run")!=Some(s.t.run.as_str())||s.reload{Err("Death counter run changed".into())}else{
      let pref=root.join("er-data").join("death-mode.txt");match body.as_str(){"0"=>s.death.set_enabled(&pref,crate::safe_atomic_write,false),"1"=>s.death.set_enabled(&pref,crate::safe_atomic_write,true),_=>Err("Invalid death counter mode".into())}};
     match result{Ok(())=>response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes()),Err(e)=>response(&mut stream,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())}
    }else if req=="/live/timer-widget"{
     let result=if h("x-endinsy-run")!=Some(s.t.run.as_str())||s.reload{Err("Timer run changed".into())}else{match body.as_str(){"0"=>s.timer.set_widget_enabled(false),"1"=>s.timer.set_widget_enabled(true),_=>Err("Invalid timer widget preference".into())}};
     match result{Ok(())=>response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes()),Err(e)=>response(&mut stream,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())}
    }else if req=="/live/timer-goals"{
     let result=if h("x-endinsy-run")!=Some(s.t.run.as_str()){Err("Timer run changed".into())}else{s.goal_action(&body)};
     match result{Ok(data)=>response(&mut stream,"200 OK","application/json",data.as_bytes()),Err(e)=>response(&mut stream,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())}
    }else if req=="/live/timer-pause"{
     let result=if h("x-endinsy-run")!=Some(s.t.run.as_str())||s.reload{Err("Timer run changed".into())}else if let Some((id,v))=body.rsplit_once(':'){match v{"0"=>s.timer.pause(id,false),"1"=>s.timer.pause(id,true),_=>Err("Invalid timer command".into())}}else{Err("Invalid timer command".into())};
     match result{Ok(())=>response(&mut stream,"200 OK","application/json",s.timer_view().as_bytes()),Err(e)=>response(&mut stream,"409 Conflict","text/plain",e.as_bytes())}
    }else if req.starts_with("/live/character/"){
     if s.reload{response(&mut stream,"409 Conflict","text/plain; charset=utf-8","Дождись загрузки режима".as_bytes())}
     else{match s.character_action(req,&body){
      Ok(())=>{s.timer_sync(false,false,false);response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())},
      Err(e)=>response(&mut stream,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())
     }}
    }else if s.t.layout.vanilla&&!s.manual.writable()&&matches!(req,"/live/new"|"/live/death"|"/live/mark"|"/live/mark-win"){
     response(&mut stream,"409 Conflict","text/plain; charset=utf-8","Сначала выбери персонажа и цикл; непривязанный прогресс только для просмотра".as_bytes())
    }else if req=="/live/source"&&["vanilla","random"].contains(&body.as_str()){
     let target=body=="vanilla";
     if !s.reload&&target!=s.t.layout.vanilla&&Game::current_pid().is_ok_and(|p|p.is_none()){s.reload=true;s.next_vanilla=Some(target);s.disconnect("Переключаю режим…");s.timer_sync(false,false,false);response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())}
     else if target!=s.t.layout.vanilla&&!s.reload{response(&mut stream,"409 Conflict","text/plain; charset=utf-8","Сначала закрой игру (включая античит), затем переключи режим.".as_bytes())}
     else if !s.reload{
      // Explicitly choosing the current auto-detected mode still pins that choice next startup.
      let mode_file=root.join("er-data").join("source-mode.txt");
      match crate::live_profiles::persist_source_mode(&mode_file,target){Ok(())=>response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes()),Err(e)=>response(&mut stream,"500 Internal Server Error","text/plain; charset=utf-8",format!("Не удалось сохранить выбранный режим: {e}").as_bytes())}
     }else{response(&mut stream,"409 Conflict","text/plain; charset=utf-8","Дождись загрузки режима".as_bytes())}
    }else if req=="/live/new"{
     if !s.reload{s.reload=true;s.disconnect("Загружаю последний сид…");s.timer_sync(false,false,false);}
     response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())
    }else if s.reload && req!="/live/shutdown"{response(&mut stream,"409 Conflict","text/plain",b"Seed reload in progress")}
    else if req=="/live/shutdown"{
     if s.reload{response(&mut stream,"409 Conflict","text/plain",b"Seed reload in progress")}else{match save_for_shutdown(&mut s){Ok(())=>{exit.store(true,Ordering::Relaxed);response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())},Err(e)=>response(&mut stream,"500 Internal Server Error","text/plain; charset=utf-8",e.as_bytes())}}
    }else if req=="/live/enable"{
     // Never acknowledge shutdown with unsaved progress. A blocked disk can recover.
     match if s.dirty{s.persist()}else{Ok(())}{
      Err(e)=>response(&mut stream,"500 Internal Server Error","text/plain; charset=utf-8",format!("Не удалось сохранить прогресс; повтори после устранения причины: {e}").as_bytes()),
      Ok(())=>{let b=!enabled.load(Ordering::Relaxed);enabled.store(b,Ordering::Relaxed);if !b{s.disconnect("Автосчёт выключен");s.timer_sync(false,false,false)}
       response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())
      }
     }
    }else{
    let old_wins=s.t.wins.clone();let path=s.path.clone();let writable=!s.t.layout.vanilla||s.manual.writable();
    let applied=s.t.manual_transaction(|t|match(req,body.as_str()){
     ("/live/mode","main")=>{t.mode=Mode::Main;true},("/live/mode","all")=>{t.mode=Mode::All;true},
     ("/live/death","+")=>{t.deaths=t.deaths.saturating_add(1);true},("/live/death","-")=>{t.deaths=t.deaths.saturating_sub(1);true},("/live/death","reset")=>{t.deaths=0;true},
     ("/live/death-visible","")=>{t.show_deaths= !t.show_deaths;true},("/live/death-visible","0")=>{t.show_deaths=false;true},("/live/death-visible","1")=>{t.show_deaths=true;true},
     ("/live/mark-win","")=>t.mark_last(None),("/live/mark-win",id)=>id.parse::<u32>().ok().is_some_and(|g|t.mark_last(Some(g))),
     ("/live/mark",id)=>if let Some((id,v))=id.split_once(':'){
      id.parse::<u32>().ok().is_some_and(|g|match v{"0"=>t.mark_group_to(g,false),"1"=>t.mark_group_to(g,true),_=>false})
     }else{id.parse::<u32>().ok().is_some_and(|g|t.mark_group(g))},
     _=>false
    },|next|if writable{save(&path,next)}else{Ok(())});
    match applied{
     Ok(true)=>{s.dirty=false;if req=="/live/death"&&body=="reset"{s.death.reset();}if old_wins!=s.t.wins{s.timer_sync(false,false,false);}response(&mut stream,"200 OK","application/json",s.snapshot().as_bytes())},
     Ok(false)=>response(&mut stream,"409 Conflict","text/plain",b"No valid change"),
     Err(e)=>{eprintln!("Save failed: {e}");response(&mut stream,"500 Internal Server Error","text/plain; charset=utf-8",format!("Не удалось сохранить прогресс; действие отменено: {e}").as_bytes())}
    }
    }
   }
  }else{response(&mut stream,"405 Method Not Allowed","text/plain",b"GET or POST")};
  if let Err(e)=result{eprintln!("HTTP: {e}")}
 }
 exit.store(true,Ordering::Relaxed);let _=worker.join();let mut s=shared.lock().unwrap();if s.dirty{s.persist().map_err(|e|e.to_string())?}s.timer.flush_checked()?;Ok(())
}



#[cfg(test)]mod previous_reset_transaction_tests{
 use super::*;
 fn root()->PathBuf{std::env::temp_dir().join(uid())}
 fn fail_previous(path:&Path,data:&[u8])->io::Result<()>{
  if path.file_name().unwrap().to_string_lossy().starts_with("previous-"){return Err(io::Error::other("blocked reference"))}
  crate::safe_atomic_write(path,data)
 }
 fn previous_files(root:&Path)->usize{fs::read_dir(root.join("timer")).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("previous-")).count()}
 fn fixture(root:&Path,writer:fn(&Path,&[u8])->io::Result<()>)->Shared{
  let mut layout=live_map::test_vanilla_layout();layout.vanilla=false;
  let mut t=Tracker::new(layout,"old".into());assert!(t.mark_group_to(10000800,true));t.deaths=7;
  let path=root.join("progress.txt");save(&path,&t).unwrap();
  let manual=Profiles::load(root,"qa");let auto=AutoProfiles::load(root,"qa");let timer=crate::run_timer::Timer::new(root.join("timer"),writer);
  let mut s=Shared{t,path,dirty:false,reload:false,next_vanilla:None,lang_path:ui_language::path(&root),lang:std::cell::Cell::new(false),manual,auto,timer,death:crate::death_counter::DeathCounter::new(root.join("death-mode.txt"))};s.timer_sync(false,false,false);s
 }
 #[test]fn global_shutdown_saves_dirty_progress_and_rejects_failed_write(){
  let r=root();let mut s=fixture(&r,crate::safe_atomic_write);let good=s.path.clone();let blocked=r.join("blocked");fs::create_dir(&blocked).unwrap();
  s.t.deaths=11;s.dirty=true;s.path=blocked;assert!(save_for_shutdown(&mut s).is_err());assert!(s.dirty);
  s.path=good;assert!(save_for_shutdown(&mut s).is_ok());assert!(!s.dirty);assert!(fs::read_to_string(&s.path).unwrap().contains("11"));fs::remove_dir_all(r).unwrap();
 }
 #[test]fn global_shutdown_rejects_dirty_timer_write(){
  fn fail(_: &Path,_:&[u8])->io::Result<()>{Err(io::Error::other("blocked timer"))}
  let r=root();let mut s=fixture(&r,fail);
  s.timer.observe(Some("qa"),"qa",&BTreeSet::new(),&BTreeSet::from([1]),true,true,Instant::now());
  assert!(save_for_shutdown(&mut s).is_err());fs::remove_dir_all(r).unwrap();
 }
 #[test]fn automatic_death_transaction_preserves_manual_edits_and_retries_failed_save(){
  let root=root();let mut s=fixture(&root,crate::safe_atomic_write);s.t.connected=true;
  s.death.set_enabled(&root.join("death-mode.txt"),crate::safe_atomic_write,true).unwrap();
  let who=Identity{slot:1,cycle:1,player:123};let sample=|n|Some((1,who,n));
  s.death_sync(sample(40));s.death_sync(sample(40));assert_eq!(s.t.deaths,7);assert!(s.death.ready());
  s.death_sync(sample(41));assert_eq!(s.t.deaths,7);
  let good=s.path.clone();let blocked=root.join("blocked");fs::create_dir(&blocked).unwrap();s.path=blocked;
  s.death_sync(sample(41));assert_eq!(s.t.deaths,7);s.path=good;
  s.death_sync(sample(41));assert_eq!(s.t.deaths,8);s.death_sync(sample(41));assert_eq!(s.t.deaths,8);
  s.t.deaths=4;save(&s.path,&s.t).unwrap();s.death_sync(sample(42));s.death_sync(sample(42));assert_eq!(s.t.deaths,5);
  s.death_sync(None);s.death_sync(sample(99));s.death_sync(sample(99));assert_eq!(s.t.deaths,5);
  let other=Identity{slot:2,..who};s.death_sync(Some((1,other,100)));s.death_sync(Some((1,other,100)));assert_eq!(s.t.deaths,5);
  s.death_sync(Some((1,other,101)));s.death_sync(Some((1,other,101)));assert_eq!(s.t.deaths,6);
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn valid_native_death_survives_unrelated_boss_flag_failure_but_not_scope_change(){
  let root=root();let mut s=fixture(&root,crate::safe_atomic_write);s.t.connected=true;
  s.death.set_enabled(&root.join("death-mode.txt"),crate::safe_atomic_write,true).unwrap();
  let who=Identity{slot:1,cycle:1,player:123};let current=Some((1,who));
  for _ in 0..2{let r=s.death_candidate(1,who,40,false);s.death_commit_read(r,current,true);}
  assert!(s.death.ready());assert_eq!(s.t.deaths,7);
  // Boss flags failed twice; independent validated native readings survive.
  s.t.disconnect("flags unavailable");
  for _ in 0..2{let r=s.death_candidate(1,who,41,true);assert!(r.is_some());s.death_commit_read(r,current,true);}
  assert_eq!(s.t.deaths,8);
  let r=s.death_candidate(1,who,42,true);s.t.run="changed".into();s.death_commit_read(r,current,true);
  assert!(!s.death.ready());assert_eq!(s.t.deaths,8);
  for _ in 0..2{let r=s.death_candidate(1,who,42,true);s.death_commit_read(r,current,true);}
  assert!(s.death.ready());assert_eq!(s.t.deaths,8);
  let r=s.death_candidate(1,who,43,true);s.manual.revision+=1;s.death_commit_read(r,current,true);
  assert!(!s.death.ready());assert_eq!(s.t.deaths,8);
  let r=s.death_candidate(1,who,44,true);s.death_commit_read(r,Some((1,Identity{slot:2,..who})),true);
  assert!(!s.death.ready());assert_eq!(s.t.deaths,8);
  s.t.layout.vanilla=true;assert!(s.death_candidate(1,who,44,true).is_none());
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn same_path_seed_overwrite_needs_new_events_and_absent_handle_still_blocks_pid(){
  let root=root();let logs=root.join("logs");let events=root.join("event");fs::create_dir_all(&logs).unwrap();fs::create_dir_all(&events).unwrap();
  let log=logs.join("same_log_1.txt");let event=events.join("m.emevd.dcx");
  fs::write(&log,b"seed:1").unwrap();fs::write(&event,b"old event").unwrap();
  let old=Source::capture(&logs,&events).unwrap();
  fs::write(&log,b"seed:12345").unwrap();let new=Source::capture(&logs,&events).unwrap();
  assert_eq!(old.log,new.log);assert_eq!(old.events,new.events);assert!(!old.matches(&logs,&events));
  assert!(!seed_events_ready("old digest","new digest",true));
  assert!(seed_events_ready("same","same",true)); // same-data explicit reset
  fs::write(&event,b"new event body").unwrap();let ready=Source::capture(&logs,&events).unwrap();
  assert_ne!(old.events,ready.events);assert!(seed_events_ready("old","new",false));
  // No detector handle is needed: the current PID is queried independently.
  assert_eq!(blocked_after_reload(true,false,Some(123),None),Some(123));
  assert_eq!(blocked_after_reload(false,false,Some(123),None),None);
  // Repeated New Run cannot clear the restart gate set by the prior seed change.
  assert_eq!(blocked_after_reload(false,false,None,Some(123)),Some(123));
  assert_eq!(blocked_after_reload(true,true,None,Some(123)),None);
  assert!(still_blocked(Some(123),Ok(Some(123))));
  assert!(still_blocked(Some(123),Err("access guard failed".into())));
  assert!(!still_blocked(Some(123),Ok(None)));
  assert!(!still_blocked(Some(123),Ok(Some(124))));
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn random_world_change_clears_old_false_evidence_without_losing_wins(){
  let root=root();let mut s=fixture(&root,crate::safe_atomic_write);
  let group=10000850;let gauge=s.t.layout.gauge.iter().find(|(_,d)|s.t.layout.places[d].group==group).map(|(n,_)|*n).unwrap();
  let mut old=None;let a=RandomContext{pid:1,player:9,character:Some((1,1))};
  random_context(&mut s.t,&mut old,a);s.t.observe(&[gauge],&BTreeMap::from([(group,Some(false))]));
  assert!(s.t.needed_readings(&[]).contains_key(&group));
  let b=RandomContext{character:Some((2,1)),..a};random_context(&mut s.t,&mut old,b);
  s.t.observe(&[],&BTreeMap::from([(group,Some(true))]));assert!(!s.t.wins.contains(&group));assert!(s.t.wins.contains(&10000800));
  // The same loaded identity can retry/revisit; confirmed final flag counts once.
  s.t.observe(&[gauge],&BTreeMap::from([(group,Some(false))]));random_context(&mut s.t,&mut old,b);
  // One/two missing flag polls are not a world transition, and a repeated
  // same-boss fight remains a single revealed encounter.
  for _ in 0..2{s.t.observe(&[],&BTreeMap::from([(group,None)]));}
  assert!(s.t.needed_readings(&[]).contains_key(&group));
  s.t.observe(&[gauge],&BTreeMap::from([(group,Some(false))]));
  assert_eq!(s.t.seen.iter().filter(|(id,_)|*id==group).count(),1);
  s.t.observe(&[],&BTreeMap::from([(group,Some(true))]));assert!(s.t.wins.contains(&group));
  random_context(&mut s.t,&mut old,RandomContext{player:10,..b});assert!(s.t.wins.contains(&group));
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn final_phase_evidence_cannot_cross_new_world_but_retry_counts_once(){
  let root=root();let mut s=fixture(&root,crate::safe_atomic_write);
  let group=19000800;let mut world=None;let a=RandomContext{pid:1,player:9,character:Some((1,1))};
  random_context(&mut s.t,&mut world,a);
  s.t.observe(&[902190000],&BTreeMap::from([(group,Some(false))]));
  s.t.observe(&[902200000],&BTreeMap::from([(group,Some(false))]));
  assert_eq!(s.t.seen.iter().find(|(id,_)|*id==group).unwrap().1.len(),2);assert!(!s.t.wins.contains(&group));
  let b=RandomContext{player:11,..a};random_context(&mut s.t,&mut world,b);
  s.t.observe(&[],&BTreeMap::from([(group,Some(true))]));assert!(!s.t.wins.contains(&group));
  s.t.observe(&[902190000],&BTreeMap::from([(group,Some(false))]));
  s.t.observe(&[902200000],&BTreeMap::from([(group,Some(false))]));
  s.t.observe(&[],&BTreeMap::from([(group,Some(true))]));
  assert!(s.t.wins.contains(&group));assert_eq!(s.t.seen.iter().find(|(id,_)|*id==group).unwrap().1.len(),2);
  assert_eq!(s.t.wins.iter().filter(|&&id|id==group).count(),1);
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn failed_reference_write_does_not_reset_progress(){
  let root=root();let mut s=fixture(&root,fail_previous);let old=fs::read(&s.path).unwrap();
  assert!(s.replace_run(s.t.layout.clone(),s.path.clone(),true,None).is_err());
  assert_eq!(s.t.run,"old");assert_eq!(s.t.deaths,7);assert_eq!(fs::read(&s.path).unwrap(),old);
  assert_eq!(previous_files(&root),0);fs::remove_dir_all(root).unwrap();
 }
 #[test]fn progress_commit_failure_rolls_back_only_staged_reference(){
  let root=root();let mut s=fixture(&root,crate::safe_atomic_write);let old=fs::read(&s.path).unwrap();let blocked=root.join("directory");
  fs::create_dir(&blocked).unwrap();
  assert!(s.replace_run(s.t.layout.clone(),blocked,true,None).is_err());assert_eq!(s.t.run,"old");assert_eq!(s.t.deaths,7);
  assert_eq!(fs::read(&s.path).unwrap(),old);assert_eq!(previous_files(&root),0);
  s.replace_run(s.t.layout.clone(),s.path.clone(),true,None).unwrap();
  assert!(explicit_attempt(&s.t.run));assert!(s.t.wins.is_empty());assert_eq!(s.t.deaths,0);assert_eq!(previous_files(&root),1);
  let mut restored=Tracker::new(s.t.layout.clone(),"restore".into());restored.restore(&fs::read_to_string(&s.path).unwrap()).unwrap();assert_eq!(restored.run,s.t.run);
  fs::remove_dir_all(root).unwrap();
 }
}
#[cfg(test)]mod timer_finish_tests{
 use super::*;
 use crate::{live_state::Tracker,run_timer::Timer};
 use std::{collections::{BTreeMap,BTreeSet},time::{Duration,Instant}};
 const FINAL:u32=19000800;
 fn vanilla()->live_map::Layout{live_map::test_vanilla_layout()}
 fn random()->live_map::Layout{
  let mut l=vanilla();l.vanilla=false;
  let major=include_str!("../research/er-major44-static.tsv").lines().filter_map(|s|s.trim().parse::<u32>().ok()).collect::<BTreeSet<_>>();
  for g in l.groups.values_mut(){g.main=major.contains(&g.id)}assert_eq!(l.main_count(),44);l
 }
 fn dir()->std::path::PathBuf{std::env::temp_dir().join(crate::uid())}
 fn show(t:&Timer)->String{t.view(|id|id.to_string(),crate::er::json)}
 fn completed(t:&Timer,n:usize){let v=show(t);assert!(v.contains(&format!("\"completed\":{n},")),"{v}")}
 fn status(t:&Timer,s:&str){let v=show(t);assert!(v.contains(&format!("\"status\":\"{s}\"")),"{v}")}
 fn step(t:&mut Timer,scope:&str,l:&live_map::Layout,w:&BTreeSet<u32>,live:bool,automatic:bool,now:Instant){t.observe(Some(scope),&timer_category(&l.digest,if l.vanilla{1}else{0},l.vanilla),w,&timer_goals(l),live,automatic,now)}
 #[test]fn goal_presets_and_catalog_use_arena_identity(){
  let l=vanilla();let opts=timer_options(&l);
  assert_eq!(opts.default,"final");assert_eq!(opts.presets["final"],BTreeSet::from([FINAL]));
  assert_eq!(opts.presets["main"].len(),26);assert_eq!(opts.presets["all"].len(),208);
  let mut l=random();let opts=timer_options(&l);
  assert_eq!(opts.default,"main");assert!(!opts.presets.contains_key("final"));assert_eq!(opts.presets["main"].len(),44);
  assert_eq!(opts.presets["all"].len(),208);
  for p in l.places.values_mut(){p.name="PRIVATE_REPLACEMENT".into();}
  let plan=GoalPlan{scope:Some("run".into()),category:"cat".into(),goals:opts.presets["main"].clone(),kind:"main".into(),locked:false,pending_kind:"main".into(),pending_goals:opts.presets["main"].clone()};
  let json=goal_json(&plan,&timer_options(&l),"actual");
  assert!(!json.contains("PRIVATE_REPLACEMENT"));
  assert!(json.contains("Godrick the Grafted"));assert!(json.contains("Stormveil Castle"));
  assert_eq!(json.matches("\"id\":").count(),208);
 }
 #[test]fn full_custom_goal_body_and_invalid_requests(){
  let l=random();let ids=timer_options(&l).allowed;let csv=ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
  let body=format!("demo-123-g2|custom|{csv}");assert!(body.len()>1024&&body.len()<4096);
  assert_eq!(parse_timer_goal(&body).unwrap(),("demo-123-g2","custom",ids));
  assert_eq!(parse_timer_goal("|main|").unwrap(),("","main",BTreeSet::new()));
  for bad in ["x|custom|","x|main|1","x|custom|0","x|custom|01","x|custom|1,1","x|custom|+1","x|custom|1,","x|custom| 1","x|custom|4294967296","x|other|","x|main|extra|","../x|main|","x|custom|1,2\n"]{assert!(parse_timer_goal(bad).is_err(),"{bad}")}
  assert!(parse_timer_goal(&"a".repeat(4097)).is_err());
 }
 #[test]fn configured_randomizer_goal_is_locked_and_next_seed_preserves_preset(){
  let l=random();let options=timer_options(&l);let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);
  let category=timer_category(&l.digest,0,false);let now=Instant::now();let empty=BTreeSet::new();
  let p=t.goal_plan(Some("first"),&category,&options).unwrap();assert_eq!(p.goals.len(),44);assert_eq!(p.scope.as_deref(),Some("first"));
  t.observe(p.scope.as_deref(),&p.category,&empty,&p.goals,true,true,now);
  let current=t.goal_plan(Some("first"),&category,&options).unwrap();assert!(current.locked);
  let queued=t.configure_goal(current.scope.as_deref().unwrap(),Some("first"),&category,&options,"all",&empty).unwrap();
  assert_eq!(queued.goals.len(),44);assert_eq!(queued.pending_goals.len(),208);assert_eq!(queued.pending_kind,"all");
  t.observe(queued.scope.as_deref(),&queued.category,&empty,&queued.goals,false,false,now+Duration::from_secs(1));
  let next=t.goal_plan(Some("second"),&category,&options).unwrap();assert_eq!(next.kind,"all");assert_eq!(next.goals.len(),208);assert_ne!(next.category,category);
  let custom=BTreeSet::from([FINAL]);let target=t.configure_goal(next.scope.as_deref().unwrap(),Some("second"),&category,&options,"custom",&custom).unwrap();
  assert_eq!(target.goals,custom);assert_eq!(target.kind,"custom");
  assert!(t.configure_goal(target.scope.as_deref().unwrap(),Some("second"),&category,&options,"custom",&BTreeSet::from([0])).is_err());
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn explicit_reset_marker_survives_tracker_roundtrip_and_keeps_scope_kind(){
  let l=vanilla();let id=next_run_id(true);assert!(explicit_attempt(&id));
  let old=next_run_id(false);assert!(!explicit_attempt(&old));assert!(id.len()<=96);
  let t=Tracker::new(l.clone(),id.clone());let mut restored=Tracker::new(l,"legacy".into());
  restored.restore(&t.serialize()).unwrap();assert_eq!(restored.run,id);
  assert_eq!(timer_scope(&restored.run,true,true),Some(format!("{id}-g2")));
  assert!(timer_scope(&restored.run,true,false).is_none());
  assert_eq!(timer_scope(&restored.run,false,true),Some(id));
 }
 #[test]fn ordinary_final_requires_arena_flag_not_first_phase(){
  let l=vanilla();assert_eq!(timer_goals(&l),BTreeSet::from([FINAL]));
  assert_eq!(l.groups[&FINAL].flag,Some(FINAL));assert_eq!(l.groups[&FINAL].members,vec![19000810,FINAL]);
  let mut tracker=Tracker::new(l,"base".into());let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);let now=Instant::now();
  let false_flag=BTreeMap::from([(FINAL,Some(false))]);let win_flag=BTreeMap::from([(FINAL,Some(true))]);
  step(&mut t,"base-g2",&tracker.layout,&tracker.wins,true,true,now);
  // Real named health gauges in the audited table: Radagon then Beast.
  tracker.observe(&[902190000],&false_flag);tracker.observe(&[],&false_flag);
  step(&mut t,"base-g2",&tracker.layout,&tracker.wins,true,true,now+Duration::from_secs(1));status(&t,"running");completed(&t,0);
  tracker.observe(&[902200000],&false_flag);
  step(&mut t,"base-g2",&tracker.layout,&tracker.wins,true,true,now+Duration::from_secs(2));status(&t,"running");
  tracker.observe(&[],&win_flag);
  step(&mut t,"base-g2",&tracker.layout,&tracker.wins,true,true,now+Duration::from_secs(3));status(&t,"finished");completed(&t,1);assert!(show(&t).contains("\"elapsed\":3000,"));
  tracker.observe(&[],&win_flag);step(&mut t,"base-g2",&tracker.layout,&tracker.wins,true,true,now+Duration::from_secs(4));
  let v=show(&t);assert_eq!(v.matches("\"id\":19000800,").count(),1);assert!(v.contains("\"elapsed\":3000,"));
  // Manual undo revokes the completed record.
  tracker.mark_group_to(FINAL,false);step(&mut t,"base-g2",&tracker.layout,&tracker.wins,false,false,now+Duration::from_secs(5));status(&t,"waiting");assert!(show(&t).contains("\"partial\":true"));
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn randomizer_finishes_44_main_without_optional_arenas(){
  let l=random();let goals=timer_goals(&l);assert_eq!(goals.len(),44);assert_eq!(l.groups.len(),208);
  let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);let now=Instant::now();let mut w=BTreeSet::new();
  step(&mut t,"random",&l,&w,true,true,now);
  let mut optional=l.groups.values().filter(|g|!g.main).map(|g|g.id);let first=optional.next().unwrap();let next=optional.next().unwrap();
  w.insert(first);step(&mut t,"random",&l,&w,true,true,now+Duration::from_millis(250));status(&t,"running");completed(&t,0);
  let mut n=0;
  for id in &goals{n+=1;w.insert(*id);step(&mut t,"random",&l,&w,true,true,now+Duration::from_millis((n+1)*250));if n<44{status(&t,"running")}}
  status(&t,"finished");completed(&t,44);let v=show(&t);assert!(v.contains("\"elapsed\":11250,"));assert_eq!(v.matches("\"id\":").count(),45);
  w.insert(next);step(&mut t,"random",&l,&w,true,true,now+Duration::from_secs(80));assert!(show(&t).contains("\"elapsed\":11250,"));
  assert!(root.join("run-random.txt").exists());assert!(!root.join("run-random-g2.txt").exists());
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn coherent_terminal_win_still_finishes_if_credits_unload_world(){
  let l=vanilla();let mut tracker=Tracker::new(l,"base".into());let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);let now=Instant::now();
  tracker.observe(&[902200000],&BTreeMap::from([(FINAL,Some(false))]));
  step(&mut t,"credits-g2",&tracker.layout,&tracker.wins,true,true,now);
  // A coherent final flag observation was committed, then the world pointer disappeared.
  tracker.observe(&[],&BTreeMap::from([(FINAL,Some(true))]));assert!(tracker.wins.contains(&FINAL));
  assert!(!timer_world_live(Some(5),None,true,false));
  step(&mut t,"credits-g2",&tracker.layout,&tracker.wins,false,true,now+Duration::from_secs(1));
  let v=show(&t);status(&t,"finished");assert!(v.contains("\"elapsed\":1000,"));assert!(v.contains("\"best\":1000,"));assert_eq!(v.matches("\"id\":19000800,").count(),1);
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn old_ordinary_goal_migrates_exact_finish_without_pb_or_data_loss(){
  let l=vanilla();let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);let now=Instant::now();
  let old_goals=l.groups.values().filter(|g|g.main).map(|g|g.id).collect();let old_cat=format!("{}-1-main",l.digest);let mut w=BTreeSet::new();
  t.observe(Some("legacy"),&old_cat,&w,&old_goals,true,true,now);
  w.insert(FINAL);t.observe(Some("legacy"),&old_cat,&w,&old_goals,true,true,now+Duration::from_secs(1));status(&t,"running");
  w.insert(10000800);t.observe(Some("legacy"),&old_cat,&w,&old_goals,true,true,now+Duration::from_secs(2));t.flush();
  let old=std::fs::read(root.join("run-legacy.txt")).unwrap();
  let mut t=Timer::new(root.clone(),crate::safe_atomic_write);step(&mut t,"legacy-g2",&l,&w,false,false,now+Duration::from_secs(3));
  let v=show(&t);status(&t,"finished");assert!(v.contains("\"elapsed\":1000,"));assert!(v.contains("\"partial\":true"));assert!(v.contains("\"best\":null"));assert_eq!(v.matches("\"id\":").count(),1);
  assert_eq!(std::fs::read(root.join("run-legacy.txt")).unwrap(),old);assert!(root.join("run-legacy-g2.txt").exists());
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn scope_versions_state_and_final_evidence(){
  let mut l=vanilla();assert!(timer_scope("old",true,false).is_none());
  assert_eq!(timer_scope("old",true,true).as_deref(),Some("old-g2"));assert_eq!(timer_scope("old",false,false).as_deref(),Some("old"));
  assert_eq!(timer_category("digest",3,true),"digest-3-main-g2");assert_eq!(timer_category("digest",0,false),"digest-0-main");
  l.groups.get_mut(&FINAL).unwrap().flag=None;assert!(timer_goals(&l).is_empty());
  l.groups.get_mut(&FINAL).unwrap().flag=Some(FINAL);l.places.get_mut(&19000810).unwrap().group=FINAL+1;assert!(timer_goals(&l).is_empty());
 }
 #[test]fn world_guard_gaps_early_unverified_win_and_profile_switch(){
  assert!(timer_world_live(Some(5),Some(5),true,false));
  for (a,b,enabled,exiting) in [(None,None,true,false),(None,Some(5),true,false),(Some(5),None,true,false),(Some(5),Some(6),true,false),(Some(5),Some(5),false,false),(Some(5),Some(5),true,true)]{assert!(!timer_world_live(a,b,enabled,exiting))}
  let l=vanilla();let root=dir();let mut t=Timer::new(root.clone(),crate::safe_atomic_write);let now=Instant::now();let empty=BTreeSet::new();let win=BTreeSet::from([FINAL]);
  step(&mut t,"A-g2",&l,&empty,true,true,now);step(&mut t,"A-g2",&l,&empty,true,true,now+Duration::from_secs(1));
  step(&mut t,"A-g2",&l,&empty,false,true,now+Duration::from_secs(2));status(&t,"waiting");
  step(&mut t,"B-g2",&l,&win,false,false,now+Duration::from_secs(8));status(&t,"finished");assert!(show(&t).contains("\"partial\":true"));
  step(&mut t,"A-g2",&l,&empty,true,true,now+Duration::from_secs(10));assert!(show(&t).contains("\"elapsed\":1000,"));
  // A win seen outside a coherent world may be displayed as complete but must not publish a record.
  step(&mut t,"A-g2",&l,&win,false,false,now+Duration::from_secs(11));status(&t,"finished");let v=show(&t);assert!(v.contains("\"partial\":true"));assert!(v.contains("\"best\":null"));assert_eq!(v.matches("\"id\":").count(),0);
  std::fs::remove_dir_all(root).unwrap();
 }
}
