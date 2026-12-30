// Independent practice timer. It observes committed arena progress, never writes game memory.
// Clock is monotonic, scoped to a saved run and paused when the detector loses the world.
use std::{collections::{BTreeMap,BTreeSet},fs,io::{self,Read},path::{Path,PathBuf},time::Instant};
type Writer=fn(&Path,&[u8])->io::Result<()>;
const CAP:u64=64*1024;
const MAX_MS:u64=1000*60*60*24*365;
fn valid(s:&str)->bool{!s.is_empty()&&s.len()<=160&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')}
fn set(s:&str)->Result<BTreeSet<u32>,String>{let mut r=BTreeSet::new();if s.is_empty(){return Ok(r)}for a in s.split(','){let id:u32=a.parse().map_err(|_|"Invalid timer arena")?;if a!=id.to_string(){return Err("Invalid timer arena".into())}if !r.insert(id){return Err("Duplicate timer arena".into())}}if r.len()>512{return Err("Too many timer arenas".into())}Ok(r)}
fn csv(s:&BTreeSet<u32>)->String{s.iter().map(u32::to_string).collect::<Vec<_>>().join(",")}
fn boolean(s:&str)->Result<bool,String>{match s{"0"=>Ok(false),"1"=>Ok(true),_=>Err("Invalid timer boolean".into())}}
fn read_limit(path:&Path,cap:u64)->Result<Option<String>,String>{let m=match fs::symlink_metadata(path){Ok(m)=>m,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
 if !m.is_file()||m.file_type().is_symlink()||m.len()>=cap{return Err("Unsafe timer file".into())}
 let f=fs::File::open(path).map_err(|e|e.to_string())?;let m=f.metadata().map_err(|e|e.to_string())?;if !m.is_file()||m.len()>=cap{return Err("Unsafe timer file".into())}
 let mut s=String::new();f.take(cap).read_to_string(&mut s).map_err(|e|e.to_string())?;if s.len()as u64>=cap{return Err("Oversized timer file".into())}Ok(Some(s))}
fn read(path:&Path)->Result<Option<String>,String>{read_limit(path,CAP)}
// Goal preference and lock are one bounded transaction per mode: changing a
// preference and selecting an unstarted run cannot be split by a failed write.
const GOAL_CAP:u64=24*1024*1024;
const GOAL_LOCKS:usize=4096;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct GoalOptions{pub mode:String,pub default:String,pub allowed:BTreeSet<u32>,pub presets:BTreeMap<String,BTreeSet<u32>>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct GoalPlan{pub scope:Option<String>,pub category:String,pub goals:BTreeSet<u32>,pub kind:String,pub locked:bool,pub pending_kind:String,pub pending_goals:BTreeSet<u32>}
#[derive(Clone,Debug,PartialEq,Eq)]
struct GoalSelection{kind:String,goals:BTreeSet<u32>}
#[derive(Clone,Debug,PartialEq,Eq)]
struct GoalLock{selection:GoalSelection,base_category:String,default_equivalent:bool,pre_paused:Option<bool>}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
struct GoalConfig{preferred:Option<GoalSelection>,runs:BTreeMap<String,GoalLock>}
impl GoalOptions{
 fn validate(&self)->Result<(),String>{
  if !valid(&self.mode)||!valid(&self.default)||self.default=="custom"||self.allowed.is_empty()||self.allowed.len()>512||self.presets.is_empty()||self.presets.len()>32||!self.presets.contains_key(&self.default){return Err("Invalid timer goal options".into())}
  if self.presets.iter().any(|(k,ids)|!valid(k)||k=="custom"||ids.is_empty()||!ids.is_subset(&self.allowed)){return Err("Invalid timer goal preset".into())}Ok(())
 }
 fn selection(&self,kind:&str,custom:&BTreeSet<u32>)->Result<GoalSelection,String>{
  let goals=if kind=="custom"{if custom.is_empty()||custom.len()>512||!custom.is_subset(&self.allowed){return Err("Invalid custom timer goal".into())}custom.clone()}
   else{if !custom.is_empty(){return Err("Preset cannot contain custom IDs".into())}self.presets.get(kind).ok_or("Unknown timer goal")?.clone()};Ok(GoalSelection{kind:kind.into(),goals})
 }
 fn default_selection(&self)->GoalSelection{GoalSelection{kind:self.default.clone(),goals:self.presets[&self.default].clone()}}
 fn preference(&self,stored:Option<&GoalSelection>)->GoalSelection{
  let empty=BTreeSet::new();stored.and_then(|s|self.selection(&s.kind,if s.kind=="custom"{&s.goals}else{&empty}).ok()).unwrap_or_else(||self.default_selection())
 }
 fn lock(&self,selection:GoalSelection,category:&str)->GoalLock{let default_equivalent=selection.goals==self.presets[&self.default];GoalLock{selection,base_category:category.into(),default_equivalent,pre_paused:None}}
}
fn goal_suffix(goals:&BTreeSet<u32>)->String{
 // Stable FNV-1a 128-bit over a canonical numeric set. The hash is a compact
 // pathname key, not proof of identity: full sets are compared before use.
 let mut h=0x6c62272e07bb014262b821756295c58du128;for id in goals{for b in id.to_le_bytes(){h^=b as u128;h=h.wrapping_mul(0x0000000001000000000000000000013bu128)}}format!("-goal-{h:032x}")
}
fn effective(base:&str,lock:&GoalLock)->Result<String,String>{let x=if lock.default_equivalent{base.to_owned()}else{format!("{base}{}",goal_suffix(&lock.selection.goals))};if !valid(&x){return Err("Timer goal scope too long".into())}Ok(x)}
impl GoalConfig{
 fn decode(text:&str)->Result<Self,String>{let mut it=text.lines();if it.next()!=Some("EPSGOALS1"){return Err("Invalid goal configuration; original preserved".into())}let mut cfg=Self::default();for line in it{
  let x=line.split('\t').collect::<Vec<_>>();match x.as_slice(){
   ["P",kind,ids] if cfg.preferred.is_none()&&valid(kind)=>{let goals=set(ids)?;if goals.is_empty(){return Err("Invalid goal preference".into())}cfg.preferred=Some(GoalSelection{kind:(*kind).into(),goals});},
   ["R",scope,category,kind,ids,default,rest @ ..] if valid(scope)&&valid(category)&&valid(kind)&&cfg.runs.len()<GOAL_LOCKS=>{let goals=set(ids)?;if goals.is_empty(){return Err("Invalid saved timer goal".into())}let pre_paused=match rest{[]|["-"]=>None,[x]=>Some(boolean(x)?),_=>return Err("Invalid timer goal pause".into())};let lock=GoalLock{selection:GoalSelection{kind:(*kind).into(),goals},base_category:(*category).into(),default_equivalent:boolean(default)?,pre_paused};effective(scope,&lock)?;effective(category,&lock)?;if cfg.runs.insert((*scope).into(),lock).is_some(){return Err("Duplicate timer goal lock".into())}},
   _=>return Err("Invalid goal configuration; original preserved".into())
  }}
  // Validate full-set identity for every effective category/scope once on load.
  let(mut cats,mut scopes)=(BTreeMap::new(),BTreeMap::new());for (base,l) in &cfg.runs{
   if cats.insert(effective(&l.base_category,l)?,&l.selection.goals).is_some_and(|old|old!=&l.selection.goals)||scopes.insert(effective(base,l)?,&l.selection.goals).is_some_and(|old|old!=&l.selection.goals){return Err("Timer goal digest collision; all existing runs preserved".into())}
  }Ok(cfg)
 }
 fn encode(&self)->String{let mut x=String::from("EPSGOALS1\n");if let Some(s)=&self.preferred{x.push_str(&format!("P\t{}\t{}\n",s.kind,csv(&s.goals)))}for (scope,l) in &self.runs{x.push_str(&format!("R\t{scope}\t{}\t{}\t{}\t{}\t{}\n",l.base_category,l.selection.kind,csv(&l.selection.goals),l.default_equivalent as u8,l.pre_paused.map(|v|if v{"1"}else{"0"}).unwrap_or("-")))}x}
 fn check_collision(&self,scope:&str,lock:&GoalLock)->Result<(),String>{let cat=effective(&lock.base_category,lock)?;let eff=effective(scope,lock)?;for (other,x) in &self.runs{if (effective(&x.base_category,x)?==cat||effective(other,x)?==eff)&&x.selection.goals!=lock.selection.goals{return Err("Timer goal digest collision; all existing runs preserved".into())}}Ok(())}
}

#[derive(Clone,Debug)]
struct Run{ms:u64,partial:bool,paused:bool,started:bool,was_live:bool,known:BTreeSet<u32>,goals:BTreeSet<u32>,splits:Vec<(u32,u64)>}
impl Run{
 fn new(wins:&BTreeSet<u32>,goals:&BTreeSet<u32>)->Self{Self{ms:0,partial:!wins.is_empty(),paused:false,started:false,was_live:false,known:wins.clone(),goals:goals.clone(),splits:vec![]}}
 fn finished(&self)->bool{!self.goals.is_empty()&&self.goals.is_subset(&self.known)}
 // The final goal must have a real recorded split, not merely an imported win.
 fn goal_finish_index(&self,goals:&BTreeSet<u32>)->Option<usize>{
  if goals.is_empty(){return None}let mut seen=BTreeSet::new();for (n,(id,_)) in self.splits.iter().enumerate(){if goals.contains(id){seen.insert(*id);if &seen==goals{return Some(n)}}}None
 }
 fn record_eligible(&self)->bool{self.started&&!self.partial&&self.finished()&&self.ms>0&&self.goal_finish_index(&self.goals).is_some_and(|n|self.splits[n].1==self.ms)}
 fn migrate_goals(mut self,goals:&BTreeSet<u32>)->Self{
  if self.goals!=*goals{
   self.partial=true;self.goals=goals.clone();
   // If the newly required finish actually occurred in the saved timeline,
   // freeze there. Otherwise retain the elapsed value as partial evidence.
   if self.finished(){if let Some(n)=self.goal_finish_index(goals){self.ms=self.splits[n].1;self.splits.truncate(n+1);}}
  }self.was_live=false;self
 }
 fn encode(&self)->String{format!("EPSTIMER1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",self.ms,self.partial as u8,self.paused as u8,self.started as u8,self.was_live as u8,csv(&self.known),csv(&self.goals),self.splits.iter().map(|(i,t)|format!("{i}:{t}")).collect::<Vec<_>>().join(","))}
 fn decode(s:&str)->Result<Self,String>{let x=s.lines().collect::<Vec<_>>();if x.len()!=9||x[0]!="EPSTIMER1"{return Err("Invalid timer version".into())}
  let ms=x[1].parse::<u64>().map_err(|_|"Invalid timer duration")?;if ms>MAX_MS{return Err("Invalid timer duration".into())}
  let known=set(x[6])?;let goals=set(x[7])?;if goals.is_empty(){return Err("Empty timer goal".into())}
  let mut splits=vec![];let mut unique=BTreeSet::new();let mut prev=0;for v in x[8].split(',').filter(|x|!x.is_empty()){
   let (i,t)=v.split_once(':').ok_or("Invalid split")?;let i=i.parse::<u32>().map_err(|_|"Invalid split ID")?;let t=t.parse::<u64>().map_err(|_|"Invalid split time")?;
   if !unique.insert(i)||!known.contains(&i)||t<prev||t>ms{return Err("Inconsistent split".into())}prev=t;splits.push((i,t));}
  let was_live=boolean(x[5])?;let paused=boolean(x[3])?;let started=boolean(x[4])?;
  if (!started&&(ms!=0||!splits.is_empty()||was_live))||(was_live&&(paused||goals.is_subset(&known))){return Err("Inconsistent timer state".into())}
  let mut r=Self{ms,partial:boolean(x[2])?||was_live,paused,started,was_live:false,known,goals,splits};
  // Legacy/corrupt completed runs with no exact goal evidence are viewable,
  // but must never become a PB, including through an index loaded on restart.
  if r.finished()&&!r.record_eligible(){r.partial=true;}
  Ok(r)
 }
}
pub struct Timer{dir:PathBuf,write:Writer,scope:String,category:String,run:Option<Run>,best:Option<Run>,best_scope:String,previous:Option<(String,Option<Run>)>,expected_previous:Option<String>,staged_previous:Option<(String,String,bool,bool)>,records:BTreeSet<String>,remainder:u64,last:Option<Instant>,saved:Option<Instant>,dirty:bool,error:Option<String>,goal_configs:BTreeMap<String,GoalConfig>,planned_kind:Option<String>,planned_lock:Option<(String,String,String)>,widget_enabled:bool}
impl Timer{
 pub fn new(dir:PathBuf,write:Writer)->Self{let widget_enabled=matches!(read(&dir.join("timer-widget.txt")),Ok(Some(s)) if s=="1"||s=="1\n");Self{dir,write,scope:String::new(),category:String::new(),run:None,best:None,best_scope:String::new(),previous:None,expected_previous:None,staged_previous:None,records:BTreeSet::new(),remainder:0,last:None,saved:None,dirty:false,error:None,goal_configs:BTreeMap::new(),planned_kind:None,planned_lock:None,widget_enabled}}
 pub fn widget_enabled(&self)->bool{self.widget_enabled}
 pub fn set_widget_enabled(&mut self,value:bool)->Result<(),String>{if value==self.widget_enabled{return Ok(())}(self.write)(&self.dir.join("timer-widget.txt"),if value{b"1\n"}else{b"0\n"}).map_err(|e|e.to_string())?;self.widget_enabled=value;Ok(())}
 pub fn goal_kind(&self)->Option<&str>{self.planned_kind.as_deref()}
 pub fn goal_error(&mut self,message:String){self.planned_kind=None;self.planned_lock=None;self.last=None;if let Some(r)=&mut self.run{if r.was_live{r.was_live=false;self.dirty=true}}self.error=Some(message)}
 fn ensure_goal_config(&mut self,mode:&str)->Result<(),String>{if !self.goal_configs.contains_key(mode){let cfg=match read_limit(&self.dir.join(format!("goal-config-{mode}.txt")),GOAL_CAP)?{Some(s)=>GoalConfig::decode(&s)?,None=>GoalConfig::default()};self.goal_configs.insert(mode.into(),cfg);}Ok(())}
 fn commit_goal_config(&mut self,mode:&str,cfg:GoalConfig)->Result<(),String>{
  if self.goal_configs.get(mode)==Some(&cfg){return Ok(())}if cfg.runs.len()>GOAL_LOCKS{return Err("Timer goal history is full; past runs preserved".into())}let data=cfg.encode();if data.len()as u64>=GOAL_CAP{return Err("Timer goal history is full; past runs preserved".into())}
  (self.write)(&self.dir.join(format!("goal-config-{mode}.txt")),data.as_bytes()).map_err(|e|e.to_string())?;self.goal_configs.insert(mode.into(),cfg);Ok(())
 }
 fn goal_started(&self,scope:&str,goals:&BTreeSet<u32>,allow_legacy:bool)->Result<bool,String>{
  if self.scope==scope{if let Some(r)=&self.run{if &r.goals!=goals{return Err("Timer goal changed; original preserved".into())}return Ok(r.started||r.finished()||r.ms!=0||!r.splits.is_empty())}}
  if let Some(raw)=read(&self.dir.join(format!("run-{scope}.txt")))?{let r=Run::decode(&raw)?;if &r.goals!=goals{return Err("Timer goal changed; original preserved".into())}return Ok(r.started||r.finished()||r.ms!=0||!r.splits.is_empty())}
  if allow_legacy{if let Some(old)=scope.strip_suffix("-g2").filter(|x|valid(x)){if let Some(raw)=read(&self.dir.join(format!("run-{old}.txt")))?{let r=Run::decode(&raw)?;return Ok(r.started||r.finished()||r.ms!=0||!r.splits.is_empty())}}}Ok(false)
 }
 fn goal_prepaused(&self,scope:&str,lock:Option<&GoalLock>,allow_legacy:bool)->Result<bool,String>{
  if let Some(value)=lock.and_then(|x|x.pre_paused){return Ok(value)}
  if self.scope==scope{if let Some(r)=&self.run{return Ok(r.paused)}}
  if let Some(raw)=read(&self.dir.join(format!("run-{scope}.txt")))?{return Ok(Run::decode(&raw)?.paused)}
  if allow_legacy{if let Some(old)=scope.strip_suffix("-g2").filter(|x|valid(x)){if let Some(raw)=read(&self.dir.join(format!("run-{old}.txt")))?{return Ok(Run::decode(&raw)?.paused)}}}Ok(false)
 }
 fn validate_goal_lock(&self,lock:&GoalLock,base_category:&str,options:&GoalOptions)->Result<(),String>{
  if lock.base_category!=base_category||lock.selection.goals.is_empty()||!lock.selection.goals.is_subset(&options.allowed)||(lock.default_equivalent&&lock.selection.goals!=options.presets[&options.default]){return Err("Saved timer goal no longer matches this run; original preserved".into())}Ok(())
 }
 fn resolve_goal(&self,base_scope:Option<&str>,base_category:&str,options:&GoalOptions)->Result<(GoalPlan,Option<GoalLock>),String>{
  let cfg=self.goal_configs.get(&options.mode).ok_or("Goal configuration unavailable")?;let pending=options.preference(cfg.preferred.as_ref());
  let Some(base)=base_scope else{let lock=options.lock(pending.clone(),base_category);return Ok((GoalPlan{scope:None,category:effective(base_category,&lock)?,goals:pending.goals.clone(),kind:pending.kind.clone(),locked:false,pending_kind:pending.kind,pending_goals:pending.goals},None))};
  let (lock,new)=if let Some(saved)=cfg.runs.get(base){self.validate_goal_lock(saved,base_category,options)?;(saved.clone(),false)}else{
   // Legacy/default progress predates goal locks. It cannot be reassigned to
   // a different goal simply because the global preference was changed.
   let default=options.default_selection();let lock=if self.goal_started(base,&default.goals,true)?{options.lock(default,base_category)}else{let mut lock=options.lock(pending.clone(),base_category);lock.pre_paused=Some(self.goal_prepaused(base,None,true)?);lock};cfg.check_collision(base,&lock)?;(lock,true)
  };
  let scope=effective(base,&lock)?;let category=effective(base_category,&lock)?;let locked=self.goal_started(&scope,&lock.selection.goals,lock.default_equivalent)?;
  let plan=GoalPlan{scope:Some(scope),category,goals:lock.selection.goals.clone(),kind:lock.selection.kind.clone(),locked,pending_kind:pending.kind,pending_goals:pending.goals};Ok((plan,new.then_some(lock)))
 }
 pub fn goal_plan(&mut self,base_scope:Option<&str>,base_category:&str,options:&GoalOptions)->Result<GoalPlan,String>{
  let result=(||->Result<GoalPlan,String>{options.validate()?;if !valid(base_category)||base_scope.is_some_and(|x|!valid(x)){return Err("Invalid timer goal scope".into())}self.ensure_goal_config(&options.mode)?;
   let (plan,lock)=self.resolve_goal(base_scope,base_category,options)?;
   if let Some(lock)=lock{let mut next=self.goal_configs[&options.mode].clone();next.runs.insert(base_scope.unwrap().into(),lock);self.commit_goal_config(&options.mode,next)?;}
   self.planned_kind=Some(plan.kind.clone());self.planned_lock=base_scope.zip(plan.scope.as_deref()).map(|(base,eff)|(options.mode.clone(),base.into(),eff.into()));Ok(plan)})();
  if let Err(e)=&result{
   // A storage failure within the same running selection creates an unknown
   // clock gap. Do not penalize a different previous run on a scope switch.
   if self.planned_lock.as_ref().is_some_and(|(mode,base,_)|mode==&options.mode&&Some(base.as_str())==base_scope){if let Some(r)=&mut self.run{if r.was_live{r.partial=true;self.dirty=true}}}
   self.goal_error(e.clone())
  }result
 }
 pub fn configure_goal(&mut self,expected:&str,base_scope:Option<&str>,base_category:&str,options:&GoalOptions,kind:&str,custom:&BTreeSet<u32>)->Result<GoalPlan,String>{
  options.validate()?;if !valid(base_category)||base_scope.is_some_and(|x|!valid(x)){return Err("Invalid timer goal scope".into())}let desired=options.selection(kind,custom)?;self.ensure_goal_config(&options.mode)?;
  let (current,new_lock)=self.resolve_goal(base_scope,base_category,options)?;if current.scope.as_deref().unwrap_or("")!=expected{return Err("Timer goal run changed".into())}
  let mut next=self.goal_configs[&options.mode].clone();next.preferred=Some(desired.clone());
  if let Some(base)=base_scope{if current.locked{if let Some(lock)=new_lock{next.runs.insert(base.into(),lock);}}
   else{let mut lock=options.lock(desired,base_category);lock.pre_paused=Some(self.goal_prepaused(current.scope.as_deref().unwrap(),next.runs.get(base),next.runs.get(base).is_none_or(|x|x.default_equivalent))?);next.check_collision(base,&lock)?;let eff=effective(base,&lock)?;if current.scope.as_deref()!=Some(&eff)&&self.goal_started(&eff,&lock.selection.goals,lock.default_equivalent)?{return Err("This timer goal run already started".into())}next.runs.insert(base.into(),lock);}}
  // One atomic file commits both preference and the optional current-run lock.
  self.commit_goal_config(&options.mode,next)?;
  let (plan,_)=self.resolve_goal(base_scope,base_category,options)?;self.planned_kind=Some(plan.kind.clone());self.planned_lock=base_scope.zip(plan.scope.as_deref()).map(|(base,eff)|(options.mode.clone(),base.into(),eff.into()));Ok(plan)
 }
 // Capture the immediately preceding attempt only on an explicit New Run.
 // Store a snapshot keyed by the new base scope (independent of goal selection).
 pub fn expect_previous(&mut self,base:&str){if valid(base){self.expected_previous=Some(base.into());}}
 pub fn link_previous(&mut self,old_base:Option<&str>,new_base:&str)->Result<(),String>{
  if !valid(new_base)||old_base==Some(new_base){return Err("Invalid previous-run scope".into())}
  if let Some((base,_,_,aborting))=&self.staged_previous{
   if !aborting{return Err("Previous attempt transaction already opened".into())}
   // A failed rollback retains ownership so transient filesystem failures
   // can be retried. An adapter may also reserve a different unused base;
   // leave the old orphan untouched rather than block that new attempt.
   if base==new_base{self.abort_previous(new_base)?;}else{self.staged_previous=None;}
  }
  let source_matches=old_base.is_some_and(|base|valid(base)&&self.planned_lock.as_ref().map_or_else(||self.scope==base,|(_,b,eff)|b==base&&eff==&self.scope));
  let data=if let Some(mut old)=self.run.clone().filter(|_|source_matches&&self.error.is_none()&&valid(&self.category)){
   old.was_live=false;format!("EPSPREV1\n{}\n{}",self.category,old.encode())
  }else{"EPSPREV1\n-\n".into()};
  if data.len()as u64>=CAP{return Err("Previous attempt too large".into())}
  let path=self.dir.join(format!("previous-{new_base}.txt"));
  let fresh=match read(&path)?{
   Some(existing) if existing==data=>false,
   Some(_)=>return Err("Previous attempt already assigned; original preserved".into()),
   None=>{(self.write)(&path,data.as_bytes()).map_err(|e|e.to_string())?;true}
  };
  self.staged_previous=Some((new_base.into(),data,fresh,false));Ok(())
 }
 pub fn commit_previous(&mut self,new_base:&str){
  if self.staged_previous.as_ref().is_some_and(|(base,_,_,aborting)|base==new_base&&!*aborting){self.staged_previous=None;self.expect_previous(new_base);}
 }
 pub fn abort_previous(&mut self,new_base:&str)->Result<(),String>{
  let Some((base,data,fresh,aborting))=self.staged_previous.as_mut()else{return Err("No matching staged previous attempt".into())};
  if base!=new_base{return Err("No matching staged previous attempt".into())}
  // Do not discard rollback ownership until the file operation succeeds.
  // A transient disk or permission error may clear and be retried.
  *aborting=true;
  if *fresh{let path=self.dir.join(format!("previous-{new_base}.txt"));
   match read(&path)?{Some(existing) if existing==data.as_str()=>fs::remove_file(path).map_err(|e|e.to_string())?,Some(_)=>return Err("Staged previous attempt changed; original preserved".into()),None=>(),}
  }
  self.staged_previous=None;Ok(())
 }
 fn load_previous(&self,base:&str)->Result<Option<(String,Option<Run>)>,String>{
  let Some(raw)=read(&self.dir.join(format!("previous-{base}.txt")))?else{return Ok(None)};
  let rest=raw.strip_prefix("EPSPREV1\n").ok_or("Invalid previous attempt")?;
  let (category,data)=rest.split_once('\n').ok_or("Invalid previous attempt")?;
  if category=="-"&&data.is_empty(){return Ok(Some((String::new(),None)))}
  if !valid(category){return Err("Invalid previous attempt category".into())}
  Ok(Some((category.into(),Some(Run::decode(data)?))))
 }
 fn path(&self)->PathBuf{self.dir.join(format!("run-{}.txt",self.scope))}
 fn records_path(&self)->PathBuf{self.dir.join(format!("records-{}.txt",self.category))}
 fn records_for(&self,category:&str,goals:&BTreeSet<u32>)->Result<(BTreeSet<String>,String,Option<Run>),String>{
  let mut records=BTreeSet::new();let mut best=None::<Run>;let mut best_scope=String::new();
  if let Some(text)=read(&self.dir.join(format!("records-{category}.txt")))?{
   for id in text.lines(){if !valid(id)||(category.ends_with("-g2")&&!id.ends_with("-g2"))||!records.insert(id.to_owned())||records.len()>512{return Err("Invalid record index; original preserved".into())}
    let Some(raw)=read(&self.dir.join(format!("run-{id}.txt")))?else{continue};let r=Run::decode(&raw)?;
    if category.contains("-goal-")&&r.goals!=*goals{return Err("Timer goal category mismatch; original preserved".into())}
    if r.record_eligible()&&r.goals==*goals&&best.as_ref().is_none_or(|b|r.ms<b.ms){best_scope=id.to_owned();best=Some(r)}
   }
  }Ok((records,best_scope,best))
 }
 fn save(&mut self,now:Instant)->Result<(),String>{if !self.dirty{return Ok(())}if let Some(r)=&self.run{let data=r.encode();if data.len()as u64>=CAP{return Err("Timer size limit reached; original preserved".into())}(self.write)(&self.path(),data.as_bytes()).map_err(|e|e.to_string())?;self.saved=Some(now)}self.dirty=false;Ok(())}
 fn close(&mut self,now:Instant)->Result<(),String>{if let Some(r)=&mut self.run{if r.was_live{self.dirty=true}r.was_live=false;}self.last=None;self.save(now)}
 pub fn flush_checked(&mut self)->Result<(),String>{let result=self.close(Instant::now());if let Err(e)=&result{self.error=Some(e.clone())}result}
 pub fn flush(&mut self){let _=self.flush_checked();}
 // Progress storage failed while this timer was active: an unknown part of
 // the run cannot become a PB, even when the unsaved mutation was only a
 // reveal/death (no new win). Match the base/effective scope before marking
 // partial so a failing new profile never penalizes the previous one.
 pub fn storage_gap(&mut self,expected_base:Option<&str>){
  let same=expected_base.is_some_and(|base|valid(base)&&self.planned_lock.as_ref().map_or_else(||self.scope==base,|(_,b,eff)|b==base&&eff==&self.scope));
  if same{if let Some(r)=&mut self.run{if r.was_live&&!r.finished(){r.partial=true;self.dirty=true;}}}
  self.flush();
 }
 fn setup(&mut self,scope:&str,category:&str,wins:&BTreeSet<u32>,goals:&BTreeSet<u32>,now:Instant)->Result<(),String>{
  if !valid(scope)||!valid(category)||goals.is_empty()||goals.len()>512||wins.len()>512{return Err("Unconfirmed timer scope or arena limit".into())}
  if self.scope==scope&&self.category==category&&self.run.is_some(){if self.run.as_ref().unwrap().goals!=*goals{return Err("Timer goal changed; original preserved".into())}return Ok(())}
  self.close(now)?;self.run=None;self.best=None;self.previous=None;self.best_scope.clear();self.scope.clear();self.category.clear();
  let path=self.dir.join(format!("run-{scope}.txt"));
  let (mut run,migrated)=if let Some(s)=read(&path)?{let r=Run::decode(&s)?;if &r.goals!=goals{return Err("Timer goal changed; original preserved".into())}(r,false)}else if let Some(old)=scope.strip_suffix("-g2").filter(|x|valid(x)){
   if let Some(raw)=read(&self.dir.join(format!("run-{old}.txt")))?{(Run::decode(&raw)?.migrate_goals(goals),true)}else{(Run::new(wins,goals),false)}
  }else{(Run::new(wins,goals),false)};
  if !run.started&&!run.finished(){if let Some((mode,base,eff))=&self.planned_lock{if eff==scope{if let Some(paused)=self.goal_configs.get(mode).and_then(|c|c.runs.get(base)).and_then(|l|l.pre_paused){run.paused=paused;}}}}
  let (records,best_scope,best)=self.records_for(category,goals)?;
  let base=self.planned_lock.as_ref().filter(|(_,_,eff)|eff==scope).map(|(_,base,_)|base.as_str()).unwrap_or(scope);let previous=match self.load_previous(base){Ok(Some(v))=>Some(v),Ok(None) if self.expected_previous.as_deref()==Some(base)=>Some((String::new(),None)),Ok(None)=>None,Err(e)=>{eprintln!("Previous attempt unavailable: {e}");Some((String::new(),None))},};
  // Commit the new scope only after migration is safely written. Never modify
  // the legacy file or its old category index, even on a failed write.
  if migrated{let data=run.encode();if data.len()as u64>=CAP{return Err("Timer size limit reached; original preserved".into())}(self.write)(&path,data.as_bytes()).map_err(|e|e.to_string())?;}
  self.scope=scope.into();self.category=category.into();self.run=Some(run);self.best=best;self.previous=previous;self.best_scope=best_scope;self.records=records;self.remainder=0;self.last=None;self.saved=Some(now);self.dirty=false;Ok(())
 }
 pub fn observe(&mut self,scope:Option<&str>,category:&str,wins:&BTreeSet<u32>,goals:&BTreeSet<u32>,live:bool,automatic:bool,now:Instant){
  let result=self.observe_inner(scope,category,wins,goals,live,automatic,now);
  self.error=result.err();
 }
 fn observe_inner(&mut self,scope:Option<&str>,category:&str,wins:&BTreeSet<u32>,goals:&BTreeSet<u32>,live:bool,automatic:bool,now:Instant)->Result<(),String>{
  let Some(scope)=scope else{self.close(now)?;self.scope.clear();self.category.clear();self.run=None;self.best=None;self.previous=None;return Ok(())};
  self.setup(scope,category,wins,goals,now)?;
  let r=self.run.as_mut().unwrap();let old_finished=r.finished();let old_live=r.was_live;
  let added=wins.difference(&r.known).copied().collect::<Vec<_>>();let removed=r.known.difference(wins).next().is_some();let new_split=!added.is_empty();
  let running=live&&automatic&&!r.paused&&!old_finished;
  // A committed single final victory can end the world token (credits etc.).
  // Count that last bounded sample only if the previous clock was running.
  let terminal=automatic&&!r.paused&&!old_finished&&!removed&&added.len()==1&&r.goals.contains(&added[0])&&r.goals.is_subset(wins);
  let account=old_live&&(running||terminal);
  let mut timed=false;
  if account {if let Some(last)=self.last{if let Some(d)=now.checked_duration_since(last).map(|d|d.as_nanos()).filter(|&d|d<=2_500_000_000){
    let total=d as u64+self.remainder;self.remainder=total%1_000_000;
    if let Some(ms)=r.ms.checked_add(total/1_000_000).filter(|&x|x<=MAX_MS){r.ms=ms;timed=true}else{r.ms=MAX_MS;r.partial=true;}
   }else{r.partial=true;}}else{r.partial=true;}self.dirty=true;}
  if live&&r.paused&&!old_finished&&!r.partial{r.partial=true;self.dirty=true;}
  if running&&!r.started{r.started=true;self.dirty=true;}
  if removed{
   // A correction to an untimed optional arena completed after the finish
   // cannot change any recorded split or required goal. Keep the valid PB.
   if !old_finished||!r.goals.is_subset(wins)||r.splits.iter().any(|(id,_)|!wins.contains(id)){r.partial=true;}
   r.splits.retain(|(id,_)|wins.contains(id));self.dirty=true;
  }
  if !added.is_empty(){
   if !old_finished{if timed&&added.len()==1&&!removed{r.splits.push((added[0],r.ms));}else{r.partial=true;}} // no invented time for manual or multi-win imports
   self.dirty=true;
  }
  r.known=wins.clone();let finished=r.finished();
  r.was_live=live&&!r.paused&&!finished&&automatic;self.last=r.was_live.then_some(now);
  if old_live!=r.was_live{self.dirty=true;}
  let force=old_live!=r.was_live||old_finished!=finished||removed||new_split||self.saved.is_none_or(|x|now.saturating_duration_since(x).as_secs()>=5);
  // Persist the run before publishing a record. No false PB for incomplete/imported runs.
  if force||finished{self.save(now)?}
  let r=self.run.as_ref().unwrap();
  if self.best_scope==self.scope&&!r.record_eligible(){
   let (_,id,best)=self.records_for(&self.category,&r.goals)?;self.best=best;self.best_scope=id;
  }
  if r.record_eligible()&&!self.records.contains(&self.scope){
   let mut records=self.records.clone();if records.len()>=512{return Err("Record index is full; past records preserved".into())}
   records.insert(self.scope.clone());let data=records.iter().map(|x|format!("{x}\n")).collect::<String>();if data.len()as u64>=CAP{return Err("Record index is full; past records preserved".into())}
   (self.write)(&self.records_path(),data.as_bytes()).map_err(|e|e.to_string())?;
   self.records=records;
  }
  // An index can still refer to a missing run file. Once the new, valid
  // finish has been safely persisted, compare it even if it is indexed.
  if r.record_eligible()&&self.best.as_ref().is_none_or(|b|r.ms<b.ms){self.best=Some(r.clone());self.best_scope=self.scope.clone();}
  Ok(())
 }
 // Internal adapters call this after selecting a coherent run if game flags
 // reveal pre-existing progress not represented by timed victories.
 pub fn disqualify(&mut self){
  // A failed scope setup may leave the preceding run in memory. Never
  // disqualify that unrelated run; a later successful observation can retry.
  if self.error.is_some(){return}
  let Some(r)=&mut self.run else{return};if r.partial&&!self.dirty{return}r.partial=true;self.dirty=true;
  let result=(||->Result<(),String>{self.save(Instant::now())?;if self.best_scope==self.scope{let goals=&self.run.as_ref().unwrap().goals;let(_,id,best)=self.records_for(&self.category,goals)?;self.best_scope=id;self.best=best;}Ok(())})();
  self.error=result.err();
 }
 pub fn split_ids(&self)->Vec<u32>{self.run.as_ref().map(|r|r.splits.iter().map(|x|x.0).collect()).unwrap_or_default()}
 pub fn pause(&mut self,expected:&str,value:bool)->Result<(),String>{
  if expected!=self.scope{return Err("Timer run changed".into())}if self.error.is_some(){return Err("Timer storage unavailable".into())}
  let mut next=self.run.clone().ok_or("No confirmed run")?;
  if next.paused==value{return Ok(())}if value&&next.was_live&&!next.finished(){next.partial=true}
  next.paused=value;next.was_live=false;
  let mut config_saved=false;
  if !next.started&&!next.finished(){if let Some((mode,base,eff))=self.planned_lock.clone(){if eff==expected{if let Some(mut cfg)=self.goal_configs.get(&mode).cloned(){if let Some(lock)=cfg.runs.get_mut(&base){lock.pre_paused=Some(value);self.commit_goal_config(&mode,cfg)?;config_saved=true;}}}}}
  if !config_saved{(self.write)(&self.path(),next.encode().as_bytes()).map_err(|e|e.to_string())?;}
  self.run=Some(next);self.last=None;self.dirty=false;self.saved=Some(Instant::now());Ok(())
 }
 pub fn view(&self,name:impl Fn(u32)->String,json:impl Fn(&str)->String)->String{
  let err=self.error.as_ref().map(|x|json(x)).unwrap_or("null".into());
  let Some(r)=&self.run else{return format!("{{\"scope\":\"\",\"status\":\"waiting\",\"elapsed\":0,\"splits\":[],\"newRecord\":false,\"error\":{err}}}")};
  let status=if self.error.is_some(){"error"}else if r.finished(){"finished"}else if r.paused{"paused"}else if r.was_live{"running"}else if r.started{"waiting"}else{"ready"};
  let pb=if self.error.is_none(){self.best.as_ref().map(|b|b.ms.to_string()).unwrap_or("null".into())}else{"null".into()};
  let new_record=self.error.is_none()&&r.record_eligible()&&self.best_scope==self.scope&&self.best.as_ref().is_some_and(|b|b.ms==r.ms);
  let comparison=if self.previous.is_some(){"previous"}else{"pb"};
  // The randomizer route is open: compare cumulative pace against the
  // same ordinal completed goal arena, not the identity/order of the boss.
  let pace=self.planned_lock.as_ref().is_some_and(|(mode,_,eff)|mode=="random"&&eff==&self.scope);
  let basis=if pace{"pace"}else{"route"};
  let reference=if let Some((category,previous))=&self.previous{previous.as_ref().filter(|v|(pace||category==&self.category)&&v.goals==r.goals&&!v.partial&&v.started)}else{self.best.as_ref()};
  let previous_time=self.previous.as_ref().and_then(|(_,v)|v.as_ref()).filter(|v|v.started&&v.goals==r.goals);
  let comparison_time=if self.error.is_none(){if self.previous.is_some(){previous_time}else{reference}.map(|v|v.ms.to_string()).unwrap_or("null".into())}else{"null".into()};
  let mut match_prefix=true;
  let reference_goals=reference.map(|b|b.splits.iter().filter(|(id,_)|r.goals.contains(id)).map(|(_,ms)|*ms).collect::<Vec<_>>()).unwrap_or_default();
  let mut goal_number=0usize;
  let splits=r.splits.iter().enumerate().map(|(n,(id,ms))|{
   let target=r.goals.contains(id);if target{goal_number+=1;}
   let delta=if self.error.is_some()||r.partial{"null".into()}else if pace{
    // Optional/non-goal arenas remain visible in history, but cannot move the pace index.
    if target{reference_goals.get(goal_number-1).map(|t|(*ms as i64-*t as i64).to_string()).unwrap_or("null".into())}else{"null".into()}
   }else if match_prefix{if let Some((b,t))=reference.and_then(|b|b.splits.get(n)){if b==id{(*ms as i64-*t as i64).to_string()}else{match_prefix=false;"null".into()}}else{match_prefix=false;"null".into()}}else{"null".into()};
   format!("{{\"id\":{id},\"name\":{},\"ms\":{ms},\"delta\":{delta},\"goalOrdinal\":{}}}",json(&name(*id)),if target{goal_number.to_string()}else{"null".into()})}).collect::<Vec<_>>().join(",");
  format!("{{\"scope\":{},\"status\":{},\"elapsed\":{},\"partial\":{},\"paused\":{},\"goal\":{},\"completed\":{},\"best\":{pb},\"comparison\":\"{comparison}\",\"deltaBasis\":\"{basis}\",\"comparisonTime\":{comparison_time},\"newRecord\":{new_record},\"splits\":[{splits}],\"error\":{err}}}",json(&self.scope),json(status),r.ms,r.partial,r.paused,r.goals.len(),r.goals.intersection(&r.known).count())
 }
}
#[cfg(test)]mod tests{
 use super::*;use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root()->PathBuf{std::env::temp_dir().join(format!("eps-timer-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn write(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(v:&[u32])->BTreeSet<u32>{v.iter().copied().collect()}
 #[test]fn clock_pause_scope_finish_and_pb(){let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1,2]);
  let step=|t:&mut Timer,scope:&str,w:&[u32],live:bool,a:bool,ms:u64|t.observe(Some(scope),"seed-a",&ids(w),&g,live,a,n+Duration::from_millis(ms));
  step(&mut t,"1",&[],true,true,0);step(&mut t,"1",&[1],true,true,1000);step(&mut t,"1",&[1],false,true,1500);step(&mut t,"1",&[1],true,true,20000);step(&mut t,"1",&[1,2],true,true,21000);
  assert_eq!(t.run.as_ref().unwrap().ms,2000);assert_eq!(t.best.as_ref().unwrap().ms,2000);assert!(!t.run.as_ref().unwrap().partial);
  step(&mut t,"2",&[],true,true,22000);step(&mut t,"2",&[2],true,true,22500);assert!(!t.view(|i|i.to_string(),|s|format!("\"{s}\"")).contains("\"delta\":-"));step(&mut t,"2",&[1,2],true,true,23000);assert_eq!(t.best.as_ref().unwrap().ms,1000);
  step(&mut t,"1",&[1,2],false,true,24000);assert_eq!(t.run.as_ref().unwrap().ms,2000);fs::remove_dir_all(p).unwrap();}
 #[test]fn manual_import_undo_no_record(){let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1,2]);t.observe(Some("1"),"cat",&ids(&[1]),&g,true,true,n);t.observe(Some("1"),"cat",&g,&g,true,false,n+Duration::from_secs(1));assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());t.observe(Some("1"),"cat",&ids(&[1]),&g,true,false,n+Duration::from_secs(2));assert!(t.best.is_none());fs::remove_dir_all(p).unwrap();}
 #[test]fn restart_and_manual_pause_are_safe(){let p=root();let n=Instant::now();let g=ids(&[1]);let w=ids(&[]);let mut t=Timer::new(p.clone(),write);t.observe(Some("1"),"cat",&w,&g,true,true,n);t.observe(Some("1"),"cat",&w,&g,true,true,n+Duration::from_secs(1));t.flush();let mut t=Timer::new(p.clone(),write);t.observe(Some("1"),"cat",&w,&g,false,true,n+Duration::from_secs(9));assert_eq!(t.run.as_ref().unwrap().ms,1000);assert!(!t.run.as_ref().unwrap().partial);assert!(t.pause("stale",true).is_err());t.pause("1",true).unwrap();assert!(!t.run.as_ref().unwrap().partial);t.observe(Some("1"),"cat",&w,&g,true,true,n+Duration::from_secs(10));assert!(t.run.as_ref().unwrap().partial);fs::remove_dir_all(p).unwrap();}
 #[test]fn damaged_file_preserved(){let p=root();fs::create_dir_all(&p).unwrap();let f=p.join("run-1.txt");fs::write(&f,"broken").unwrap();let mut t=Timer::new(p.clone(),write);t.observe(Some("1"),"cat",&ids(&[]),&ids(&[1]),true,true,Instant::now());assert!(t.error.is_some());assert_eq!(fs::read_to_string(f).unwrap(),"broken");fs::remove_dir_all(p).unwrap();}
 #[test]fn corrected_record_falls_back_to_prior_valid_run(){let p=root();let n=Instant::now();let g=ids(&[1]);let w=ids(&[]);let mut t=Timer::new(p.clone(),write);
  t.observe(Some("A"),"cat",&w,&g,true,true,n);t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(2));
  t.observe(Some("B"),"cat",&w,&g,true,true,n+Duration::from_secs(3));t.observe(Some("B"),"cat",&g,&g,true,true,n+Duration::from_secs(4));assert_eq!(t.best.as_ref().unwrap().ms,1000);
  t.observe(Some("B"),"cat",&w,&g,false,false,n+Duration::from_secs(5));assert_eq!(t.best.as_ref().unwrap().ms,2000);fs::remove_dir_all(p).unwrap();}
 #[test]fn duplicate_and_optional_after_finish_do_not_change_time(){let p=root();let n=Instant::now();let g=ids(&[1]);let mut t=Timer::new(p.clone(),write);
  t.observe(Some("1"),"cat",&ids(&[]),&g,true,true,n);t.observe(Some("1"),"cat",&g,&g,true,true,n+Duration::from_secs(1));t.observe(Some("1"),"cat",&g,&g,true,true,n+Duration::from_secs(2));t.observe(Some("1"),"cat",&ids(&[1,2]),&g,true,true,n+Duration::from_secs(3));
  assert_eq!(t.run.as_ref().unwrap().splits,vec![(1,1000)]);assert!(!t.run.as_ref().unwrap().partial);assert_eq!(t.best.as_ref().unwrap().ms,1000);fs::remove_dir_all(p).unwrap();}
 #[test]fn crash_checkpoint_is_partial_and_clock_gap_not_counted(){let p=root();let n=Instant::now();let g=ids(&[1]);let w=ids(&[]);let mut t=Timer::new(p.clone(),write);
  t.observe(Some("1"),"cat",&w,&g,true,true,n);drop(t);let mut t=Timer::new(p.clone(),write);t.observe(Some("1"),"cat",&w,&g,true,true,n+Duration::from_secs(60));t.observe(Some("1"),"cat",&w,&g,true,true,n+Duration::from_secs(120));assert_eq!(t.run.as_ref().unwrap().ms,0);assert!(t.run.as_ref().unwrap().partial);t.flush();fs::remove_dir_all(p).unwrap();}
}
#[cfg(test)]mod adversarial_tests{
 use super::*;use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root()->PathBuf{std::env::temp_dir().join(format!("eps-final-timer-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn write(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(v:&[u32])->BTreeSet<u32>{v.iter().copied().collect()}
 fn saved(ms:u64,known:&[u32],goals:&[u32],splits:Vec<(u32,u64)>)->Run{Run{ms,partial:false,paused:false,started:true,was_live:false,known:ids(known),goals:ids(goals),splits}}
 #[test]fn migrate_changed_goal_freezes_at_exact_final_split_and_keeps_legacy(){
  let p=root();let old=saved(9000,&[1,2,3],&[1,2,3],vec![(1,4000),(2,5500),(3,9000)]);let legacy=old.encode();write(&p.join("run-old.txt"),legacy.as_bytes()).unwrap();write(&p.join("records-cat.txt"),b"old\n").unwrap();
  let n=Instant::now();let mut t=Timer::new(p.clone(),write);t.observe(Some("old-g2"),"cat-g2",&ids(&[1,2,3]),&ids(&[2]),false,true,n);
  let r=t.run.as_ref().unwrap();assert_eq!(r.ms,5500);assert_eq!(r.splits,vec![(1,4000),(2,5500)]);assert_eq!(r.known,ids(&[1,2,3]));assert!(r.partial&&r.finished());assert!(t.best.is_none());assert_eq!(fs::read_to_string(p.join("run-old.txt")).unwrap(),legacy);assert_eq!(fs::read_to_string(p.join("records-cat.txt")).unwrap(),"old\n");assert!(!p.join("records-cat-g2.txt").exists());
  let raw=fs::read_to_string(p.join("run-old-g2.txt")).unwrap();assert_eq!(Run::decode(&raw).unwrap().ms,5500);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn migrate_partial_missing_final_split_keeps_elapsed_and_paused(){
  let p=root();let mut old=saved(7000,&[1,2],&[1],vec![(1,5000)]);old.partial=true;old.paused=true;let legacy=old.encode();write(&p.join("run-A.txt"),legacy.as_bytes()).unwrap();let mut t=Timer::new(p.clone(),write);
  t.observe(Some("A-g2"),"cat-g2",&ids(&[1,2]),&ids(&[2]),false,true,Instant::now());let r=t.run.as_ref().unwrap();assert!(r.partial&&r.paused&&r.finished());assert_eq!(r.ms,7000);assert_eq!(r.splits,vec![(1,5000)]);assert!(t.best.is_none());assert_eq!(fs::read_to_string(p.join("run-A.txt")).unwrap(),legacy);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn migration_failure_is_retryable_and_new_file_never_falls_back(){
  fn blocked(p:&Path,_:&[u8])->io::Result<()>{Err(io::Error::other(format!("blocked {}",p.display())))}
  let p=root();let old=saved(5000,&[1],&[1],vec![(1,5000)]).encode();write(&p.join("run-A.txt"),old.as_bytes()).unwrap();let g=ids(&[2]);let w=ids(&[1]);let n=Instant::now();let mut t=Timer::new(p.clone(),blocked);
  t.observe(Some("A-g2"),"cat-g2",&w,&g,false,true,n);assert!(t.error.is_some()&&t.run.is_none());assert!(!p.join("run-A-g2.txt").exists());assert_eq!(fs::read_to_string(p.join("run-A.txt")).unwrap(),old);
  let mut t=Timer::new(p.clone(),write);t.observe(Some("A-g2"),"cat-g2",&w,&g,true,true,n);assert!(t.error.is_none());let r=t.run.as_ref().unwrap();assert!(r.partial&&!r.finished());assert_eq!(r.ms,5000);t.observe(Some("A-g2"),"cat-g2",&ids(&[1,2]),&g,true,true,n+Duration::from_secs(1));assert_eq!(t.run.as_ref().unwrap().ms,6000);assert!(t.best.is_none());
  write(&p.join("run-A-g2.txt"),b"broken new").unwrap();let mut t=Timer::new(p.clone(),write);t.observe(Some("A-g2"),"cat-g2",&w,&g,false,true,n);assert!(t.error.is_some());assert_eq!(fs::read_to_string(p.join("run-A-g2.txt")).unwrap(),"broken new");assert_eq!(fs::read_to_string(p.join("run-A.txt")).unwrap(),old);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn terminal_commit_without_live_world_counts_only_bounded_automatic_final_event(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1,2]);
  t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n);t.observe(Some("A"),"cat",&ids(&[1]),&g,true,true,n+Duration::from_millis(500));t.observe(Some("A"),"cat",&g,&g,false,true,n+Duration::from_millis(900));
  let r=t.run.as_ref().unwrap();assert_eq!(r.ms,900);assert_eq!(r.splits,vec![(1,500),(2,900)]);assert!(r.record_eligible());assert_eq!(t.best.as_ref().unwrap().ms,900);
  t.observe(Some("B"),"cat",&ids(&[]),&g,true,true,n+Duration::from_millis(1000));t.observe(Some("B"),"cat",&ids(&[1]),&g,false,true,n+Duration::from_millis(1500));assert_eq!(t.run.as_ref().unwrap().ms,0);assert!(t.run.as_ref().unwrap().partial);assert!(t.run.as_ref().unwrap().splits.is_empty());
  t.observe(Some("C"),"cat",&ids(&[]),&ids(&[1]),true,true,n+Duration::from_secs(2));t.observe(Some("C"),"cat",&ids(&[1]),&ids(&[1]),false,true,n+Duration::from_secs(6));assert_eq!(t.run.as_ref().unwrap().ms,0);assert!(t.run.as_ref().unwrap().partial);assert!(t.run.as_ref().unwrap().splits.is_empty());fs::remove_dir_all(p).unwrap();
 }
 #[test]fn multiple_wins_and_manual_victory_do_not_create_timestamps(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1,2]);t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n);t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));assert!(t.run.as_ref().unwrap().partial);assert!(t.split_ids().is_empty());assert!(t.best.is_none());
  t.observe(Some("B"),"cat",&ids(&[]),&ids(&[1]),true,true,n+Duration::from_secs(2));t.observe(Some("B"),"cat",&ids(&[1]),&ids(&[1]),false,false,n+Duration::from_secs(3));assert!(t.run.as_ref().unwrap().partial);assert!(t.split_ids().is_empty());assert!(t.best.is_none());fs::remove_dir_all(p).unwrap();
 }
 #[test]fn invalid_finished_record_cannot_become_pb_and_disqualify_invalidates_active_best(){
  let p=root();let fake=saved(100,&[1],&[1],vec![]).encode();write(&p.join("run-fake.txt"),fake.as_bytes()).unwrap();write(&p.join("records-cat.txt"),b"fake\n").unwrap();let g=ids(&[1]);let n=Instant::now();let mut t=Timer::new(p.clone(),write);
  t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n);assert!(t.best.is_none());t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));assert_eq!(t.best.as_ref().unwrap().ms,1000);assert_eq!(t.split_ids(),vec![1]);t.disqualify();assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());assert!(Run::decode(&fs::read_to_string(p.join("run-A.txt")).unwrap()).unwrap().partial);assert_eq!(fs::read_to_string(p.join("run-fake.txt")).unwrap(),fake);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn same_scope_rejects_goal_mismatch_and_oversized_input_without_overwrite(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1]);t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n);let old=fs::read(p.join("run-A.txt")).unwrap();t.observe(Some("A"),"cat",&ids(&[]),&ids(&[2]),true,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert_eq!(fs::read(p.join("run-A.txt")).unwrap(),old);let many=(1..=513).collect::<BTreeSet<_>>();t.observe(Some("A"),"cat",&many,&g,true,true,n+Duration::from_secs(2));assert!(t.error.is_some());assert_eq!(fs::read(p.join("run-A.txt")).unwrap(),old);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn record_index_byte_limit_preserves_old_records(){
  let p=root();let g=ids(&[1]);let n=Instant::now();let mut t=Timer::new(p.clone(),write);
  let records=(0..407).map(|i|format!("{:03}-{}",i,"x".repeat(156))).collect::<BTreeSet<_>>();let raw=records.iter().map(|x|format!("{x}\n")).collect::<String>();assert!(raw.len()<CAP as usize);
  write(&p.join("records-cat.txt"),raw.as_bytes()).unwrap();let scope="A".repeat(160);t.observe(Some(&scope),"cat",&ids(&[]),&g,true,true,n);assert!(t.error.is_none());t.observe(Some(&scope),"cat",&g,&g,true,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert_eq!(fs::read_to_string(p.join("records-cat.txt")).unwrap(),raw);assert!(t.best.is_none());assert_eq!(t.view(|i|i.to_string(),|s|format!("\"{s}\"")).contains("\"best\":null"),true);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn invalid_clock_gap_and_inconsistent_legacy_files_do_not_publish_records(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1]);t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n+Duration::from_secs(2));t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));assert!(t.run.as_ref().unwrap().partial&&t.best.is_none());assert!(t.split_ids().is_empty());let mut bad=saved(100,&[1],&[1],vec![(1,100)]);bad.started=false;assert!(Run::decode(&bad.encode()).is_err());assert!(set("1,,2").is_err());assert!(set("01").is_err());fs::remove_dir_all(p).unwrap();
 }
 #[test]fn failed_scope_setup_does_not_disqualify_previous_run(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let g=ids(&[1]);t.observe(Some("A"),"cat",&ids(&[]),&g,true,true,n);let old=fs::read(p.join("run-A.txt")).unwrap();
  t.observe(Some("invalid/scope"),"cat",&ids(&[]),&g,true,true,n+Duration::from_secs(1));assert!(t.error.is_some());t.disqualify();assert!(!t.run.as_ref().unwrap().partial);assert_eq!(fs::read(p.join("run-A.txt")).unwrap(),old);fs::remove_dir_all(p).unwrap();
 }

}
#[cfg(test)]mod goal_tests{
 use super::*;use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root()->PathBuf{std::env::temp_dir().join(format!("eps-goals-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn write(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(v:&[u32])->BTreeSet<u32>{v.iter().copied().collect()}
 fn options(mode:&str)->GoalOptions{GoalOptions{mode:mode.into(),default:"main".into(),allowed:ids(&[1,2,3,4]),presets:BTreeMap::from([("main".into(),ids(&[3,4])),("all".into(),ids(&[1,2,3,4])),("final".into(),ids(&[4]))])}}
 fn view(t:&Timer)->String{t.view(|i|i.to_string(),|s|format!("\"{s}\""))}
 fn snapshot(p:&Path)->BTreeMap<String,Vec<u8>>{fs::read_dir(p).into_iter().flatten().flatten().filter(|e|e.path().is_file()).map(|e|(e.file_name().to_string_lossy().into(),fs::read(e.path()).unwrap())).collect()}
 #[test]fn default_exact_scope_pending_preference_and_started_lock(){
  let p=root();let o=options("er-random");let n=Instant::now();let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);
  let plan=t.goal_plan(None,"cat",&o).unwrap();assert_eq!(plan.goals,ids(&[3,4]));assert_eq!(plan.category,"cat");assert!(plan.scope.is_none());assert!(!p.exists());
  let plan=t.goal_plan(Some("A"),"cat",&o).unwrap();assert_eq!(plan.scope.as_deref(),Some("A"));assert_eq!(plan.category,"cat");assert!(!plan.locked);assert!(p.join("goal-config-er-random.txt").is_file());
  t.observe(plan.scope.as_deref(),&plan.category,&empty,&plan.goals,true,true,n);let old=snapshot(&p);assert!(t.configure_goal("bad",Some("A"),"cat",&o,"all",&empty).is_err());assert_eq!(snapshot(&p),old);
  let plan=t.configure_goal("A",Some("A"),"cat",&o,"all",&empty).unwrap();assert!(plan.locked);assert_eq!(plan.kind,"main");assert_eq!(plan.pending_kind,"all");assert_eq!(plan.scope.as_deref(),Some("A"));t.observe(plan.scope.as_deref(),&plan.category,&ids(&[3]),&plan.goals,true,true,n+Duration::from_secs(1));t.observe(plan.scope.as_deref(),&plan.category,&ids(&[3,4]),&plan.goals,true,true,n+Duration::from_secs(2));assert!(view(&t).contains("\"newRecord\":true"));
  let mut t=Timer::new(p.clone(),write);let plan=t.goal_plan(Some("A"),"cat",&o).unwrap();assert!(plan.locked&&plan.goals==ids(&[3,4]));t.observe(plan.scope.as_deref(),&plan.category,&ids(&[3,4]),&plan.goals,false,false,n+Duration::from_secs(3));assert!(view(&t).contains("\"newRecord\":true"));
  let b=t.goal_plan(Some("B"),"cat",&o).unwrap();assert_eq!(b.kind,"all");assert!(b.scope.as_deref().unwrap().starts_with("B-goal-"));t.observe(b.scope.as_deref(),&b.category,&empty,&b.goals,false,false,n);assert!(view(&t).contains("\"best\":null"));assert!(p.join("records-cat.txt").is_file());fs::remove_dir_all(p).unwrap();
 }
 #[test]fn prestart_pause_survives_goal_change_and_restart(){
  let p=root();let o=options("random");let n=Instant::now();let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);let a=t.goal_plan(Some("A"),"cat",&o).unwrap();t.observe(a.scope.as_deref(),&a.category,&empty,&a.goals,false,false,n);t.pause("A",true).unwrap();
  let b=t.configure_goal("A",Some("A"),"cat",&o,"custom",&ids(&[1])).unwrap();assert!(!b.locked);assert_ne!(a.scope,b.scope);drop(t); // crash/restart between config commit and observation
  let mut t=Timer::new(p.clone(),write);let b=t.goal_plan(Some("A"),"cat",&o).unwrap();t.observe(b.scope.as_deref(),&b.category,&empty,&b.goals,false,false,n);assert!(view(&t).contains("\"paused\":true"));assert_eq!(t.goal_kind(),Some("custom"));t.pause(b.scope.as_deref().unwrap(),false).unwrap();let a=t.configure_goal(b.scope.as_deref().unwrap(),Some("A"),"cat",&o,"main",&empty).unwrap();t.observe(a.scope.as_deref(),&a.category,&empty,&a.goals,true,true,n);assert!(view(&t).contains("\"status\":\"running\""));fs::remove_dir_all(p).unwrap();
 }
 #[test]fn unbound_mode_preferences_and_invalid_custom_fallback(){
  let p=root();let o=options("random");let other=options("vanilla");let n=Instant::now();let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);
  assert!(t.configure_goal("bad",None,"cat",&o,"all",&empty).is_err());assert!(!p.exists());let a=t.configure_goal("",None,"cat",&o,"custom",&ids(&[1])).unwrap();assert_eq!(a.goals,ids(&[1]));assert!(a.scope.is_none());assert_eq!(t.goal_plan(None,"cat",&other).unwrap().kind,"main");
  let mut changed=o.clone();changed.allowed.remove(&1);changed.presets.get_mut("all").unwrap().remove(&1);let a=t.goal_plan(Some("A"),"cat2",&changed).unwrap();assert_eq!(a.kind,"main");assert_eq!(a.scope.as_deref(),Some("A"));let b=t.goal_plan(Some("B"),"cat3",&o).unwrap();assert_eq!(b.kind,"custom");assert_eq!(b.goals,ids(&[1]));t.observe(b.scope.as_deref(),&b.category,&empty,&b.goals,false,false,n);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn invalid_stale_and_disk_failed_configure_preserve_active_clock(){
  fn fail_config(p:&Path,b:&[u8])->io::Result<()>{if p.file_name().unwrap().to_string_lossy().starts_with("goal-config-"){return Err(io::Error::other("blocked"))}write(p,b)}
  let p=root();let o=options("random");let n=Instant::now();let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);let a=t.goal_plan(Some("A"),"cat",&o).unwrap();t.observe(a.scope.as_deref(),&a.category,&empty,&a.goals,true,true,n);let raw=snapshot(&p);
  for v in [ids(&[]),ids(&[9])]{assert!(t.configure_goal("A",Some("A"),"cat",&o,"custom",&v).is_err());assert_eq!(snapshot(&p),raw)}assert!(t.configure_goal("A",Some("A"),"cat",&o,"main",&ids(&[1])).is_err());
  t.write=fail_config;assert!(t.configure_goal("A",Some("A"),"cat",&o,"all",&empty).is_err());assert_eq!(snapshot(&p),raw);assert!(view(&t).contains("\"status\":\"running\""));assert_eq!(t.goal_kind(),Some("main"));t.observe(a.scope.as_deref(),&a.category,&ids(&[3]),&a.goals,true,true,n+Duration::from_secs(1));assert_eq!(t.run.as_ref().unwrap().ms,1000);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn staged_previous_rollback_and_corrupt_reference(){
  let p=root();let n=Instant::now();let g=ids(&[1,2]);let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);
  t.observe(Some("A"),"cat",&empty,&g,true,true,n);t.observe(Some("A"),"cat",&ids(&[1]),&g,true,true,n+Duration::from_secs(1));let old=snapshot(&p);
  t.link_previous(Some("A"),"B").unwrap();assert!(p.join("previous-B.txt").is_file());t.abort_previous("B").unwrap();assert_eq!(snapshot(&p),old);
  t.link_previous(Some("wrong"),"B").unwrap();t.commit_previous("B");assert_eq!(fs::read(p.join("previous-B.txt")).unwrap(),b"EPSPREV1\n-\n");
  t.observe(Some("B"),"cat",&empty,&g,false,false,n+Duration::from_secs(2));assert!(view(&t).contains("\"comparisonTime\":null"));
  write(&p.join("previous-C.txt"),b"broken").unwrap();t.observe(Some("C"),"cat",&empty,&g,true,true,n+Duration::from_secs(3));assert!(view(&t).contains("\"status\":\"running\""));assert!(view(&t).contains("\"comparison\":\"previous\""));assert!(view(&t).contains("\"comparisonTime\":null"));assert_eq!(fs::read(p.join("previous-C.txt")).unwrap(),b"broken");fs::remove_dir_all(p).unwrap();
 }
 #[test]fn randomizer_pace_cross_seed_out_of_order_and_optional_arena(){
  let p=root();let n=Instant::now();let empty=ids(&[]);let g=ids(&[1,2,3]);let other=9;
  let o=GoalOptions{mode:"random".into(),default:"main".into(),allowed:ids(&[1,2,3,9]),presets:BTreeMap::from([("main".into(),g.clone()),("all".into(),ids(&[1,2,3,9]))])};
  let mut t=Timer::new(p.clone(),write);
  let a=t.goal_plan(Some("A"),"seed1",&o).unwrap();t.observe(a.scope.as_deref(),&a.category,&empty,&g,true,true,n);t.observe(a.scope.as_deref(),&a.category,&ids(&[other]),&g,true,true,n+Duration::from_secs(1));t.observe(a.scope.as_deref(),&a.category,&ids(&[other,1]),&g,true,true,n+Duration::from_secs(2));t.observe(a.scope.as_deref(),&a.category,&ids(&[other,1,2]),&g,true,true,n+Duration::from_secs(3));t.observe(a.scope.as_deref(),&a.category,&ids(&[other,1,2,3]),&g,true,true,n+Duration::from_secs(4));
  t.link_previous(Some("A"),"B").unwrap();t.commit_previous("B");let b=t.goal_plan(Some("B"),"seed2",&o).unwrap();let j=b.scope.as_deref();
  t.observe(j,&b.category,&empty,&g,true,true,n+Duration::from_secs(10));t.observe(j,&b.category,&ids(&[3]),&g,true,true,n+Duration::from_millis(11500));t.observe(j,&b.category,&ids(&[3,9]),&g,true,true,n+Duration::from_secs(12));t.observe(j,&b.category,&ids(&[3,9,1]),&g,true,true,n+Duration::from_secs(14));t.observe(j,&b.category,&ids(&[3,9,1,2]),&g,true,true,n+Duration::from_secs(15));
  let v=view(&t);assert!(v.contains("\"deltaBasis\":\"pace\"")&&v.contains("\"comparisonTime\":4000")&&v.contains("\"id\":3,\"name\":\"3\",\"ms\":1500,\"delta\":-500,\"goalOrdinal\":1")&&v.contains("\"id\":9,\"name\":\"9\",\"ms\":2000,\"delta\":null,\"goalOrdinal\":null")&&v.contains("\"id\":1,\"name\":\"1\",\"ms\":4000,\"delta\":1000,\"goalOrdinal\":2")&&v.contains("\"id\":2,\"name\":\"2\",\"ms\":5000,\"delta\":1000,\"goalOrdinal\":3"),"{v}");
  assert!(v.contains("\"best\":5000"));fs::remove_dir_all(p).unwrap();
 }
 #[test]fn explicit_previous_is_not_pb_and_resets_stays_frozen(){
  let p=root();let n=Instant::now();let g=ids(&[1,2]);let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);
  t.observe(Some("A"),"cat",&empty,&g,true,true,n);t.observe(Some("A"),"cat",&ids(&[1]),&g,true,true,n+Duration::from_secs(1));t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(2));
  t.link_previous(Some("A"),"B").unwrap();t.commit_previous("B");t.observe(Some("B"),"cat",&empty,&g,false,false,n+Duration::from_secs(3));assert!(view(&t).contains("\"elapsed\":0"));assert!(view(&t).contains("\"comparisonTime\":2000"));assert!(view(&t).contains("\"status\":\"ready\""));
  t.observe(Some("B"),"cat",&empty,&g,true,true,n+Duration::from_secs(10));t.observe(Some("B"),"cat",&ids(&[1]),&g,true,true,n+Duration::from_millis(11500));
  t.link_previous(Some("B"),"C").unwrap();t.commit_previous("C");t.observe(Some("C"),"cat",&empty,&g,false,false,n+Duration::from_secs(12));assert!(view(&t).contains("\"comparisonTime\":1500"));assert!(view(&t).contains("\"best\":2000"));
  t.observe(Some("C"),"cat",&empty,&g,true,true,n+Duration::from_secs(20));t.observe(Some("C"),"cat",&ids(&[1]),&g,true,true,n+Duration::from_secs(21));assert!(view(&t).contains("\"delta\":-500"));t.flush();
  let mut re=Timer::new(p.clone(),write);re.observe(Some("C"),"cat",&ids(&[1]),&g,false,false,n+Duration::from_secs(22));assert!(view(&re).contains("\"comparisonTime\":1500"));assert!(view(&re).contains("\"delta\":-500"));
  re.link_previous(Some("C"),"D").unwrap();re.commit_previous("D");re.observe(Some("D"),"other",&empty,&g,false,false,n+Duration::from_secs(23));assert!(view(&re).contains("\"comparisonTime\":1000"));assert!(view(&re).contains("\"splits\":[]"));fs::remove_dir_all(p).unwrap();
 }
 #[test]fn started_legacy_default_is_not_reassigned_when_preference_nondefault(){
  let p=root();let o=options("random");let n=Instant::now();let empty=ids(&[]);let mut t=Timer::new(p.clone(),write);t.observe(Some("A"),"cat",&empty,&ids(&[3,4]),true,true,n);t.observe(Some("A"),"cat",&ids(&[3]),&ids(&[3,4]),true,true,n+Duration::from_secs(1));t.flush();let raw=fs::read(p.join("run-A.txt")).unwrap();let mut t=Timer::new(p.clone(),write);t.configure_goal("",None,"cat",&o,"all",&empty).unwrap();let a=t.goal_plan(Some("A"),"cat",&o).unwrap();assert!(a.locked&&a.kind=="main"&&a.pending_kind=="all");assert_eq!(a.scope.as_deref(),Some("A"));assert_eq!(fs::read(p.join("run-A.txt")).unwrap(),raw);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn corrupt_goal_file_fails_closed_and_overlay_preference_is_independent(){
  let p=root();let o=options("random");write(&p.join("goal-config-random.txt"),b"broken").unwrap();write(&p.join("timer-widget.txt"),b"broken").unwrap();let mut t=Timer::new(p.clone(),write);assert!(!t.widget_enabled());assert!(t.goal_plan(Some("A"),"cat",&o).is_err());assert!(t.error.is_some());assert!(t.goal_kind().is_none());assert_eq!(fs::read(p.join("goal-config-random.txt")).unwrap(),b"broken");assert!(!p.join("run-A.txt").exists());t.set_widget_enabled(true).unwrap();assert!(t.widget_enabled());assert!(Timer::new(p.clone(),write).widget_enabled());assert_eq!(fs::read(p.join("goal-config-random.txt")).unwrap(),b"broken");fs::remove_dir_all(p).unwrap();
 }
 #[test]fn same_set_uses_same_category_and_cross_goal_records_rejected(){
  let p=root();let o=options("random");let empty=ids(&[]);let n=Instant::now();let mut t=Timer::new(p.clone(),write);let a=t.goal_plan(Some("A"),"cat",&o).unwrap();let a=t.configure_goal(a.scope.as_deref().unwrap(),Some("A"),"cat",&o,"custom",&ids(&[4,3])).unwrap();assert_eq!(a.scope.as_deref(),Some("A"));assert_eq!(a.category,"cat");assert_eq!(a.kind,"custom");
  let b=t.configure_goal("A",Some("A"),"cat",&o,"custom",&ids(&[1])).unwrap();t.observe(b.scope.as_deref(),&b.category,&empty,&b.goals,true,true,n);t.observe(b.scope.as_deref(),&b.category,&ids(&[1]),&b.goals,true,true,n+Duration::from_secs(1));assert!(view(&t).contains("\"newRecord\":true"));assert_ne!(b.category,"cat");let mut x=Run::new(&ids(&[2]),&ids(&[2]));x.started=true;x.partial=false;x.ms=100;x.splits=vec![(2,100)];write(&p.join("run-wrong.txt"),x.encode().as_bytes()).unwrap();write(&p.join(format!("records-{}.txt",b.category)),b"wrong\n").unwrap();let mut t=Timer::new(p.clone(),write);let b=t.goal_plan(Some("B"),"cat",&o).unwrap();t.observe(b.scope.as_deref(),&b.category,&empty,&b.goals,false,false,n);assert!(t.error.is_some()&&t.best.is_none());fs::remove_dir_all(p).unwrap();
 }
}

#[cfg(test)]mod storage_gap_tests{
 use super::*;use std::time::{Duration,Instant,SystemTime,UNIX_EPOCH};
 fn root()->PathBuf{std::env::temp_dir().join(format!("eps-gap-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn write(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn view(t:&Timer)->String{t.view(|id|id.to_string(),|s|format!("\"{s}\""))}
 #[test]fn dirty_reveal_or_death_gap_cannot_create_underestimated_pb(){
  let p=root();let mut t=Timer::new(p.clone(),write);let now=Instant::now();let empty=BTreeSet::new();let goals=BTreeSet::from([1]);
  t.observe(Some("A"),"cat",&empty,&goals,true,true,now);t.observe(Some("A"),"cat",&empty,&goals,true,true,now+Duration::from_secs(1));
  t.storage_gap(Some("A")); // failed reveal/death progress write; wins unchanged
  t.observe(Some("A"),"cat",&empty,&goals,true,true,now+Duration::from_secs(5));t.observe(Some("A"),"cat",&goals,&goals,true,true,now+Duration::from_secs(6));
  let j=view(&t);assert!(j.contains("\"elapsed\":2000")&&j.contains("\"best\":null")&&j.contains("\"partial\":true"),"{j}");
  assert!(Run::decode(&fs::read_to_string(p.join("run-A.txt")).unwrap()).unwrap().partial);fs::remove_dir_all(p).unwrap();
 }
 #[test]fn storage_gap_matches_custom_effective_scope_not_another_profile(){
  let p=root();let mut t=Timer::new(p.clone(),write);let n=Instant::now();let empty=BTreeSet::new();let defaults=BTreeSet::from([1]);let all=BTreeSet::from([1,2]);let options=GoalOptions{mode:"random".into(),default:"main".into(),allowed:all.clone(),presets:BTreeMap::from([("main".into(),defaults),("all".into(),all)])};
  let a=t.goal_plan(Some("A"),"cat",&options).unwrap();let a=t.configure_goal(a.scope.as_deref().unwrap(),Some("A"),"cat",&options,"custom",&BTreeSet::from([2])).unwrap();
  assert_ne!(a.scope.as_deref(),Some("A"));t.observe(a.scope.as_deref(),&a.category,&empty,&a.goals,true,true,n);
  t.storage_gap(Some("B"));assert!(!t.run.as_ref().unwrap().partial); // unrelated profile
  t.observe(a.scope.as_deref(),&a.category,&empty,&a.goals,true,true,n+Duration::from_secs(1));
  t.storage_gap(Some("A"));assert!(t.run.as_ref().unwrap().partial);assert!(!t.run.as_ref().unwrap().was_live);
  t.observe(a.scope.as_deref(),&a.category,&a.goals,&a.goals,true,true,n+Duration::from_secs(2));assert!(t.best.is_none());fs::remove_dir_all(p).unwrap();
 }
}
#[cfg(test)] mod release_stress_0620 {
 use super::*; use std::time::{Duration, SystemTime, UNIX_EPOCH};
 fn root(tag:&str)->PathBuf { std::env::temp_dir().join(format!("eps-release-{tag}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())) }
 fn w(p:&Path,b:&[u8])->io::Result<()> {fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(xs:impl IntoIterator<Item=u32>)->BTreeSet<u32>{xs.into_iter().collect()}
 fn fixture()->GoalOptions { let allowed=ids(1..=208);let goals=ids(1..=44); GoalOptions{mode:"random".into(),default:"main".into(),allowed:allowed.clone(),presets:BTreeMap::from([("main".into(),goals),("all".into(),allowed)])} }
 fn view(t:&Timer)->String { t.view(|i|i.to_string(),|s|format!("\"{s}\"")) }
 #[test] fn randomized_208_arena_routes_44_main_20_attempts_10k_ticks() {
  let p=root("fuzz"); let opt=fixture(); let n=Instant::now(); let mut rng=0x5EEDu64; let mut t=Timer::new(p.clone(),w); let mut last_scope=None::<String>; let mut expected_prev=None::<Vec<u64>>; let mut elapsed_global=0u64; let mut count=0usize;
  for attempt in 0..20 {let scope=format!("attempt-{attempt}");let cat=format!("seed-{attempt}"); if let Some(ref prev)=last_scope{t.link_previous(Some(prev),&scope).unwrap();t.commit_previous(&scope);} let plan=t.goal_plan(Some(&scope),&cat,&opt).unwrap();let eff=plan.scope.as_deref(); let mut order=(1..=208).collect::<Vec<_>>(); for i in (1..order.len()).rev(){rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);order.swap(i,(rng as usize)%(i+1));} let mut wins=BTreeSet::new(); let mut elapsed=0u64; let mut goals=vec![]; let mut splits=vec![]; let mut finished=false;
   t.observe(eff,&plan.category,&wins,&plan.goals,true,true,n+Duration::from_millis(elapsed_global));
   for id in order { for _ in 0..3{rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);let tick=200+(rng%601);elapsed_global+=tick;if !finished{elapsed+=tick};t.observe(eff,&plan.category,&wins,&plan.goals,true,true,n+Duration::from_millis(elapsed_global));count+=1;} elapsed_global+=400;if !finished{elapsed+=400;} wins.insert(id);t.observe(eff,&plan.category,&wins,&plan.goals,true,true,n+Duration::from_millis(elapsed_global));count+=1;
    if !finished{splits.push((id,elapsed));if id<=44{goals.push(elapsed);if let Some(prev)=&expected_prev {if let Some(v)=prev.get(goals.len()-1){assert!(view(&t).contains(&format!("\"id\":{id},\"name\":\"{id}\",\"ms\":{elapsed},\"delta\":{},\"goalOrdinal\":{}",elapsed as i64-*v as i64,goals.len())));}}} if goals.len()==44{finished=true;}}
    assert_eq!(t.run.as_ref().unwrap().ms,elapsed);assert_eq!(t.run.as_ref().unwrap().splits,splits);assert!(t.error.is_none());assert!(!t.run.as_ref().unwrap().partial);assert_eq!(t.run.as_ref().unwrap().finished(),finished);
   }
   assert!(finished); assert_eq!(t.best.as_ref().unwrap().ms,elapsed); assert_eq!(t.run.as_ref().unwrap().known.len(),208); t.flush(); if attempt%4==3 {t=Timer::new(p.clone(),w);let plan=t.goal_plan(Some(&scope),&cat,&opt).unwrap();t.observe(plan.scope.as_deref(),&plan.category,&wins,&plan.goals,false,false,n+Duration::from_millis(elapsed_global));assert_eq!(t.run.as_ref().unwrap().ms,elapsed);assert_eq!(t.run.as_ref().unwrap().splits,splits);assert!(!t.run.as_ref().unwrap().partial);}
   expected_prev=Some(goals);last_scope=Some(scope);elapsed_global+=1000;
  } assert_eq!(count,16640);fs::remove_dir_all(p).unwrap(); }
 #[test] fn all_208_goal_finish_out_of_order_exactly_once_and_restart() {
   let p=root("all");let opt=fixture();let n=Instant::now();let mut t=Timer::new(p.clone(),w);let a=t.goal_plan(Some("A"),"seed-a",&opt).unwrap();let plan=t.configure_goal(a.scope.as_deref().unwrap(),Some("A"),"seed-a",&opt,"all",&BTreeSet::new()).unwrap();let mut wins=BTreeSet::new();t.observe(plan.scope.as_deref(),&plan.category,&wins,&plan.goals,true,true,n);for i in 1..=208{let id=(i*137)%208+1;wins.insert(id);t.observe(plan.scope.as_deref(),&plan.category,&wins,&plan.goals,true,true,n+Duration::from_millis(i as u64*500));assert_eq!(t.run.as_ref().unwrap().known.len(),i as usize);assert_eq!(t.run.as_ref().unwrap().finished(),i==208);}
   assert!(t.run.as_ref().unwrap().record_eligible());assert_eq!(t.best.as_ref().unwrap().ms,104000);t.flush();let mut t=Timer::new(p.clone(),w);let plan=t.goal_plan(Some("A"),"seed-a",&opt).unwrap();t.observe(plan.scope.as_deref(),&plan.category,&wins,&plan.goals,true,true,n+Duration::from_secs(999));assert_eq!(t.run.as_ref().unwrap().ms,104000);assert_eq!(t.split_ids().len(),208);assert!(view(&t).contains("\"status\":\"finished\""));fs::remove_dir_all(p).unwrap(); }
 #[test] fn long_offline_resume_multiple_times_never_phantom_split(){let p=root("pause");let n=Instant::now();let g=ids([1,2]);let mut t=Timer::new(p.clone(),w);let mut wins=BTreeSet::new();let mut ticks=0;let mut expected=0;for cycle in 0..50{t.observe(Some("A"),"cat",&wins,&g,true,true,n+Duration::from_millis(ticks));ticks+=250;expected+=250;t.observe(Some("A"),"cat",&wins,&g,true,true,n+Duration::from_millis(ticks));ticks+=500;t.observe(Some("A"),"cat",&wins,&g,false,true,n+Duration::from_millis(ticks));ticks+=3_600_000;assert_eq!(t.run.as_ref().unwrap().ms,expected);assert!(t.split_ids().is_empty());if cycle%5==4{t.flush();t=Timer::new(p.clone(),w);}} t.observe(Some("A"),"cat",&wins,&g,true,true,n+Duration::from_millis(ticks));ticks+=250;wins.insert(1);t.observe(Some("A"),"cat",&wins,&g,true,true,n+Duration::from_millis(ticks));ticks+=500;wins.insert(2);t.observe(Some("A"),"cat",&wins,&g,true,true,n+Duration::from_millis(ticks));assert_eq!(t.run.as_ref().unwrap().ms,expected+750);assert!(t.run.as_ref().unwrap().record_eligible());fs::remove_dir_all(p).unwrap();}
 #[test] fn forced_record_index_error_does_not_destroy_finish_or_publish_false_pb(){fn denied(p:&Path,b:&[u8])->io::Result<()>{if p.file_name().unwrap().to_string_lossy().starts_with("records-"){return Err(io::Error::other("record write denied"))}w(p,b)}let p=root("disk-error");let n=Instant::now();let g=ids([1]);let mut t=Timer::new(p.clone(),denied);t.observe(Some("A"),"cat",&BTreeSet::new(),&g,true,true,n);t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert!(t.best.is_none());let r=Run::decode(&fs::read_to_string(p.join("run-A.txt")).unwrap()).unwrap();assert_eq!(r.ms,1000);assert!(r.finished());t.write=w;t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(10));assert!(t.error.is_none()&&t.best.as_ref().unwrap().ms==1000);assert_eq!(t.split_ids(),vec![1]);fs::remove_dir_all(p).unwrap();}
}
#[cfg(test)] mod release_parser_stress {
 use super::*;
 #[test] fn bounded_corrupt_timer_and_goal_files_do_not_panic(){let mut x=0x9E3779B97F4A7C15u64;for i in 0..20000{let cap=(i%300)+1;let mut s=String::new();for _ in 0..cap{x=x.wrapping_mul(6364136223846793005).wrapping_add(1);s.push(b"EPSTIMER1GOALS0123456789-_,:\n\tRxPabcdefgh"[(x>>32) as usize%b"EPSTIMER1GOALS0123456789-_,:\n\tRxPabcdefgh".len()] as char);}let _=Run::decode(&s);let _=GoalConfig::decode(&s);let good_run=b"EPSTIMER1\n1000\n0\n0\n1\n0\n1,2\n1,2\n1:500,2:1000\n";let good_goal=b"EPSGOALS1\nP\tmain\t1,2\nR\tA\tseed\tmain\t1,2\t1\t-\n";for (good,is_run) in [(good_run.as_slice(),true),(good_goal.as_slice(),false)]{let mut b=good.to_vec();let pos=(x as usize)%b.len();match i%3{0=>{b[pos]=b'0'+(x%10) as u8;},1=>{b.remove(pos);},_=>{b.insert(pos,b'X');}}let mutated=String::from_utf8(b).unwrap();if is_run{let _=Run::decode(&mutated);}else{let _=GoalConfig::decode(&mutated);}}}let many=(1..=513).map(|v|v.to_string()).collect::<Vec<_>>().join(",");assert!(set(&many).is_err());}
}
#[cfg(test)]
mod independent_release_stress {
 use super::*;
 use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root(tag:&str)->PathBuf{std::env::temp_dir().join(format!("eps-independent-{tag}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn w(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn denied(_: &Path,_:&[u8])->io::Result<()>{Err(io::Error::other("simulated permission denied"))}
 fn ids(xs:impl IntoIterator<Item=u32>)->BTreeSet<u32>{xs.into_iter().collect()}
 fn options()->GoalOptions {let allowed=ids(1..=208);GoalOptions{mode:"random".into(),default:"main".into(),allowed:allowed.clone(),presets:BTreeMap::from([("main".into(),ids(1..=44)),("all".into(),allowed)])}}
 fn step(t:&mut Timer,p:&GoalPlan,w:&BTreeSet<u32>,live:bool,auto:bool,n:Instant,ms:u64){t.observe(p.scope.as_deref(),&p.category,w,&p.goals,live,auto,n+Duration::from_millis(ms));assert!(t.error.is_none(),"{:?}",t.error);}
 #[test] fn postfinish_optional_undo_keeps_main_pb(){
  let dir=root("postfinish-optional");
  let n=Instant::now();let opt=options();let mut t=Timer::new(dir.clone(),w);let plan=t.goal_plan(Some("A"),"same-seed",&opt).unwrap();let mut wins=BTreeSet::new();
  step(&mut t,&plan,&wins,true,true,n,0);
  for i in 1..=44 {wins.insert(i);step(&mut t,&plan,&wins,true,true,n,i as u64*500);}
  assert_eq!(t.best.as_ref().unwrap().ms,22000);assert!(t.run.as_ref().unwrap().record_eligible());
  wins.insert(45);step(&mut t,&plan,&wins,true,true,n,22500);
  assert_eq!(t.best.as_ref().unwrap().ms,22000);
  wins.remove(&45);step(&mut t,&plan,&wins,true,false,n,23000);
  let r=t.run.as_ref().unwrap();assert!(r.record_eligible(),"Undoing an arena outside the timed run must not invalidate PB");assert_eq!(t.best.as_ref().map(|x|x.ms),Some(22000));
  t.flush();let mut t=Timer::new(dir.clone(),w);let plan=t.goal_plan(Some("A"),"same-seed",&opt).unwrap();step(&mut t,&plan,&wins,false,false,n,24000);
  assert!(t.run.as_ref().unwrap().record_eligible());assert_eq!(t.best.as_ref().map(|x|x.ms),Some(22000));
  wins.remove(&1);step(&mut t,&plan,&wins,false,false,n,24500);assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());
  fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn undo_timed_optional_is_partial(){
  let dir=root("timed-undo");let n=Instant::now();let opt=options();let mut t=Timer::new(dir.clone(),w);let plan=t.goal_plan(Some("A"),"seed",&opt).unwrap();let mut wins=BTreeSet::new();
  step(&mut t,&plan,&wins,true,true,n,0);wins.insert(45);step(&mut t,&plan,&wins,true,true,n,100);
  for i in 1..=44 {wins.insert(i);step(&mut t,&plan,&wins,true,true,n,100+i as u64*500);}
  assert!(t.run.as_ref().unwrap().record_eligible());wins.remove(&45);step(&mut t,&plan,&wins,true,false,n,23000);assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn missing_record_file_index_does_not_prevent_new_valid_pb(){
  let dir=root("stale-record");w(&dir.join("records-cat.txt"),b"A\n").unwrap();let mut t=Timer::new(dir.clone(),w);let n=Instant::now();let g=ids([1]);let empty=BTreeSet::new();
  t.observe(Some("A"),"cat",&empty,&g,true,true,n);
  t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));
  assert!(t.run.as_ref().unwrap().record_eligible());assert_eq!(t.best.as_ref().map(|x|x.ms),Some(1000),"Valid finish should recreate PB from indexed but missing run");
  t.flush();let mut t=Timer::new(dir.clone(),w);t.observe(Some("A"),"cat",&g,&g,false,false,n+Duration::from_secs(2));assert_eq!(t.best.as_ref().map(|x|x.ms),Some(1000));assert_eq!(fs::read_to_string(dir.join("records-cat.txt")).unwrap(),"A\n");fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn randomized_routes_100_attempts_with_scope_switches_fractional_ticks_and_restarts(){
  let dir=root("100attempts");let mut t=Timer::new(dir.clone(),w);let n=Instant::now();let opts=options();let mut x=13548383u64;let mut tick=0u64;let mut last_scope=None::<String>;let mut samples=0;
  for attempt in 0..100 {
   let scope=format!("A{attempt}");let cat=format!("C{attempt}");
   if let Some(ref last)=last_scope{t.link_previous(Some(last),&scope).unwrap();t.commit_previous(&scope);}
   let p=t.goal_plan(Some(&scope),&cat,&opts).unwrap();
   let (kind,custom)=match attempt%3 {0=>("main",BTreeSet::new()),1=>("all",BTreeSet::new()),_=>("custom",ids((1..=208).filter(|v|v%13==attempt%13)))};
   let p=t.configure_goal(p.scope.as_deref().unwrap(),Some(&scope),&cat,&opts,kind,&custom).unwrap();
   let mut order=(1..=208).collect::<Vec<_>>();for i in (1..order.len()).rev(){x=x.wrapping_mul(6364136223846793005).wrapping_add(1);order.swap(i,(x>>32)as usize%(i+1));}
   let mut wins=BTreeSet::new();let mut known_time_ns=0u64;let mut splits=vec![];let mut finished=false;
   t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,true,true,n+Duration::from_nanos(tick));
   for (j,id) in order.into_iter().enumerate(){
    x=x.wrapping_mul(6364136223846793005).wrapping_add(1);let dt=200_100_001+x%800_000_000;
    tick+=dt;if !finished{known_time_ns+=dt}wins.insert(id);
    t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,true,true,n+Duration::from_nanos(tick));
    if !finished {splits.push((id,known_time_ns/1_000_000));if p.goals.is_subset(&wins){finished=true}}
    samples+=1;
    assert_eq!(t.run.as_ref().unwrap().ms,known_time_ns/1_000_000);assert_eq!(t.run.as_ref().unwrap().splits,splits);assert_eq!(t.run.as_ref().unwrap().finished(),finished);assert!(!t.run.as_ref().unwrap().partial);assert!(t.error.is_none());
    // Repeat exactly same snapshot; no duplicate split or time.
    t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,true,true,n+Duration::from_nanos(tick));
    assert_eq!(t.run.as_ref().unwrap().splits,splits);samples+=1;
    // Disconnect cleanly; timer counts no offline time.
    if j%41==20{tick+=500_000_000;t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,false,true,n+Duration::from_nanos(tick));tick+=2_000_000_000_000;t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,true,true,n+Duration::from_nanos(tick));samples+=2;}
   }
   assert!(t.run.as_ref().unwrap().record_eligible());let saved_ms=t.run.as_ref().unwrap().ms;
   assert_eq!(t.best.as_ref().unwrap().ms,saved_ms);
   t.flush();if attempt%5==4 {t=Timer::new(dir.clone(),w);let p=t.goal_plan(Some(&scope),&cat,&opts).unwrap();t.observe(p.scope.as_deref(),&p.category,&wins,&p.goals,false,false,n+Duration::from_nanos(tick));assert_eq!(t.best.as_ref().unwrap().ms,saved_ms);assert_eq!(t.run.as_ref().unwrap().splits,splits);assert!(!t.run.as_ref().unwrap().partial);}
   last_scope=Some(scope);
  }
  eprintln!("Random model: {samples} checked samples, 100 attempts × 208 arenas, 3 goal modes, 20 restarts");
  fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn failed_run_write_recovery_remains_valid_only_when_clock_complete(){
  let dir=root("failed-run-write");let n=Instant::now();let mut t=Timer::new(dir.clone(),w);let g=ids([1,2]);let a=ids([1]);let empty=BTreeSet::new();
  t.observe(Some("A"),"c",&empty,&g,true,true,n);t.write=denied;
  t.observe(Some("A"),"c",&a,&g,true,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert!(t.best.is_none());assert!(t.dirty);
  t.write=w;t.observe(Some("A"),"c",&g,&g,true,true,n+Duration::from_secs(2));assert!(t.error.is_none());assert_eq!(t.run.as_ref().unwrap().ms,2000);assert!(t.run.as_ref().unwrap().record_eligible());assert_eq!(t.best.as_ref().unwrap().ms,2000);
  t.flush();let t2=Timer::new(dir.clone(),w);drop(t2);let r=Run::decode(&fs::read_to_string(dir.join("run-A.txt")).unwrap()).unwrap();assert!(r.record_eligible());fs::remove_dir_all(dir).unwrap();
 }
 #[test] fn same_scope_corrupt_goal_file_and_repeated_reset_no_clobber(){
  let dir=root("error-config");let opts=options();let n=Instant::now();let mut t=Timer::new(dir.clone(),w);let p=t.goal_plan(Some("A"),"cat",&opts).unwrap();let empty=BTreeSet::new();
  step(&mut t,&p,&empty,true,true,n,0);let file=dir.join("goal-config-random.txt");let original=fs::read(&file).unwrap();
  t.write=denied;assert!(t.configure_goal("A",Some("A"),"cat",&opts,"all",&empty).is_err());assert_eq!(fs::read(&file).unwrap(),original);
  step(&mut t,&p,&empty,true,true,n,1000);assert_eq!(t.run.as_ref().unwrap().ms,1000);
  t.write=w;for i in 0..50{let new=format!("reset-{i}");t.link_previous(Some("A"),&new).unwrap();t.abort_previous(&new).unwrap();assert!(!dir.join(format!("previous-{new}.txt")).exists());}t.flush();fs::remove_dir_all(dir).unwrap();
 }
}

#[cfg(test)]
mod repeat_adversarial_0623 {
 use super::*;
 use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root(tag:&str)->PathBuf{std::env::temp_dir().join(format!("eps-repeat-{tag}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn wr(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(xs:impl IntoIterator<Item=u32>)->BTreeSet<u32>{xs.into_iter().collect()}
 fn step(t:&mut Timer,s:&str,c:&str,w:&BTreeSet<u32>,g:&BTreeSet<u32>,live:bool,auto:bool,n:Instant,ms:u64){t.observe(Some(s),c,w,g,live,auto,n+Duration::from_millis(ms));assert!(t.error.is_none(),"{:?}",t.error);}
 #[test] fn rollback_cleanup_can_be_retried_after_unsafe_fs_entry_is_restored(){
  let p=root("retry-cleanup");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1]);let no=ids([]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&g,&g,true,true,n,1000);
  t.link_previous(Some("A"),"B").unwrap();let f=p.join("previous-B.txt");let old=fs::read(&f).unwrap();fs::remove_file(&f).unwrap();fs::create_dir(&f).unwrap();
  assert!(t.abort_previous("B").is_err());assert!(f.is_dir());
  fs::remove_dir(&f).unwrap();wr(&f,&old).unwrap();
  let result=t.abort_previous("B");let removed=!f.exists();fs::remove_dir_all(p).unwrap();
  assert!(result.is_ok(),"A retryable filesystem failure must not discard rollback ownership: {result:?}");assert!(removed);
 }
 #[test] fn profile_switch_aba_400_observations_and_independent_records(){
  let p=root("ABA");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let one=ids([1]);
  for i in 0..100{
   let a=format!("A{i}");let b=format!("B{i}");let start=(i as u64)*200000;
   step(&mut t,&a,"cat-A",&no,&g,true,true,n,start);step(&mut t,&a,"cat-A",&one,&g,true,true,n,start+500);
   step(&mut t,&b,"cat-B",&no,&g,true,true,n,start+4050);step(&mut t,&b,"cat-B",&g,&g,true,true,n,start+5000); // multi-win automatic import must never be PB
   assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());
   step(&mut t,&a,"cat-A",&one,&g,true,true,n,start+95000);
   assert_eq!(t.run.as_ref().unwrap().ms,500);assert_eq!(t.split_ids(),vec![1]);assert!(!t.run.as_ref().unwrap().partial);
   step(&mut t,&a,"cat-A",&g,&g,true,true,n,start+95500);
   assert_eq!(t.run.as_ref().unwrap().ms,1000);assert_eq!(t.best.as_ref().unwrap().ms,1000);assert!(t.run.as_ref().unwrap().record_eligible());
   t.flush();if i%10==0{t=Timer::new(p.clone(),wr);}
  }
  fs::remove_dir_all(p).unwrap();
 }
 #[test] fn corrupt_other_profile_can_recover_without_clobbering_current_timeline(){
  let p=root("corrupt-B");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let one=ids([1]);
  step(&mut t,"A","cat-A",&no,&g,true,true,n,0);step(&mut t,"A","cat-A",&one,&g,true,true,n,500);let bad=p.join("run-B.txt");wr(&bad,b"corrupt sentinel").unwrap();
  t.observe(Some("B"),"cat-B",&no,&g,true,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert_eq!(fs::read(&bad).unwrap(),b"corrupt sentinel");assert!(t.run.is_none());step(&mut t,"A","cat-A",&one,&g,true,true,n,50000);
  assert_eq!(t.run.as_ref().unwrap().ms,500);assert!(!t.run.as_ref().unwrap().partial);step(&mut t,"A","cat-A",&g,&g,true,true,n,50500);assert_eq!(t.best.as_ref().unwrap().ms,1000);fs::remove_dir_all(p).unwrap();
 }
 #[test] fn repeated_fail_write_and_crash_must_never_restore_false_pb(){
  let p=root("crash-write");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let one=ids([1]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&one,&g,true,true,n,500);
  fn denied(_: &Path,_:&[u8])->io::Result<()>{Err(io::Error::other("injected reject"))}
  t.write=denied;t.observe(Some("A"),"cat",&g,&g,false,true,n+Duration::from_secs(1));assert!(t.error.is_some());assert!(t.best.is_none());drop(t);let mut t=Timer::new(p.clone(),wr);step(&mut t,"A","cat",&g,&g,false,true,n,56000);assert!(t.run.as_ref().unwrap().finished());assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());
  fs::remove_dir_all(p).unwrap();
 }
 #[test] fn undo_required_after_optional_correction_and_readd_remains_partial(){
  let p=root("undo-goal");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let mut wins=ids([1]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&wins,&g,true,true,n,500);wins.insert(2);step(&mut t,"A","cat",&wins,&g,true,true,n,1000);wins.insert(45);step(&mut t,"A","cat",&wins,&g,false,true,n,2000);wins.remove(&45);step(&mut t,"A","cat",&wins,&g,false,false,n,3000);assert_eq!(t.best.as_ref().unwrap().ms,1000);
  wins.remove(&1);step(&mut t,"A","cat",&wins,&g,false,false,n,5000);assert!(t.best.is_none());assert!(t.run.as_ref().unwrap().partial);step(&mut t,"A","cat",&wins,&g,true,true,n,6000);wins.insert(1);step(&mut t,"A","cat",&wins,&g,false,true,n,7000);assert!(t.best.is_none());assert!(t.run.as_ref().unwrap().partial);
  t.flush();let mut t=Timer::new(p.clone(),wr);step(&mut t,"A","cat",&wins,&g,false,true,n,8000);assert!(t.best.is_none());assert!(t.run.as_ref().unwrap().partial);fs::remove_dir_all(p).unwrap();
 }
 #[test] fn partial_previous_attempt_disables_split_deltas(){
  let p=root("partial-previous");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let one=ids([1]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&one,&g,true,true,n,500);t.disqualify();assert!(t.run.as_ref().unwrap().partial);t.link_previous(Some("A"),"B").unwrap();t.commit_previous("B");step(&mut t,"B","cat",&no,&g,true,true,n,10000);step(&mut t,"B","cat",&one,&g,true,true,n,10500);
  let j=t.view(|id|id.to_string(),|s|format!("\"{s}\""));assert!(j.contains("\"comparison\":\"previous\"")&&j.contains("\"delta\":null"));
  fs::remove_dir_all(p).unwrap();
 }
 #[test] fn abandoned_snapshot_after_crash_conflicts_on_same_unallocated_base(){
  let p=root("abandoned-snapshot");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1,2]);let no=ids([]);let one=ids([1]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&one,&g,true,true,n,500);
  t.link_previous(Some("A"),"B").unwrap();t.flush();drop(t); // crash before profile B allocation/commit
  let mut t=Timer::new(p.clone(),wr);step(&mut t,"A","cat",&one,&g,true,true,n,55000);step(&mut t,"A","cat",&g,&g,true,true,n,55500);
  let orphan=fs::read(p.join("previous-B.txt")).unwrap();
  let result=t.link_previous(Some("A"),"B");assert!(result.is_err());assert!(result.err().unwrap().contains("already assigned"));
  // A new unused ID must work while preserving the orphan. Never replace a
  // previous reference merely because we cannot tell whether it committed.
  t.link_previous(Some("A"),"C").unwrap();t.commit_previous("C");
  assert_eq!(fs::read(p.join("previous-B.txt")).unwrap(),orphan);assert!(p.join("previous-C.txt").is_file());fs::remove_dir_all(p).unwrap();
 }
 #[test] fn clock_2_5_second_boundary_and_overflow(){
  let p=root("gap-boundary");let mut t=Timer::new(p.clone(),wr);let n=Instant::now();let g=ids([1]);let no=ids([]);
  step(&mut t,"A","cat",&no,&g,true,true,n,0);step(&mut t,"A","cat",&g,&g,true,true,n,2500);assert_eq!(t.best.as_ref().unwrap().ms,2500);
  step(&mut t,"B","cat",&no,&g,true,true,n,5000);step(&mut t,"B","cat",&g,&g,true,true,n,7501);assert!(t.run.as_ref().unwrap().partial);assert_eq!(t.best.as_ref().unwrap().ms,2500);
  step(&mut t,"C","cat2",&no,&g,true,true,n,10000);t.run.as_mut().unwrap().ms=MAX_MS-1;step(&mut t,"C","cat2",&g,&g,true,true,n,10002);assert_eq!(t.run.as_ref().unwrap().ms,MAX_MS);assert!(t.run.as_ref().unwrap().partial);assert!(t.best.is_none());fs::remove_dir_all(p).unwrap();
 }
}
#[cfg(test)]
mod focused_finish_0623 {
 use super::*;
 use std::time::{Duration,SystemTime,UNIX_EPOCH};
 fn root(tag:&str)->PathBuf{std::env::temp_dir().join(format!("eps-finish-{tag}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()))}
 fn wr(p:&Path,b:&[u8])->io::Result<()>{fs::create_dir_all(p.parent().unwrap())?;fs::write(p,b)}
 fn ids(xs:impl IntoIterator<Item=u32>)->BTreeSet<u32>{xs.into_iter().collect()}
 fn status(t:&Timer,s:&str){assert!(t.view(|i|i.to_string(),|s|format!("\"{s}\"")).contains(&format!("\"status\":\"{s}\"")))}
 #[test]fn focused_vanilla_final_groups_no_early_stop_and_persisted_pb(){
  // The exact final destination IDs exposed by DS1, DS3 and ER vanilla
  // adapters. ER Radagon and Beast are one committed final arena.
  for (tag,final_id) in [("DS1",1800800),("DS3",4100800),("ER",19000800)] {
   let p=root(tag);let n=Instant::now();let mut t=Timer::new(p.clone(),wr);let mut wins=BTreeSet::new();let g=ids([final_id]);let all=ids([1,2,3,final_id]);
   let o=GoalOptions{mode:"vanilla".into(),default:"final".into(),allowed:all.clone(),presets:BTreeMap::from([("final".into(),g.clone()),("all".into(),all)])};
   let q=t.goal_plan(Some("A-g2"),"cat-g2",&o).unwrap();t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n);status(&t,"running");assert!(t.best.is_none());
   for i in 1..=3{wins.insert(i);t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n+Duration::from_millis(i as u64*500));status(&t,"running");assert!(t.best.is_none());}
   // Same arena still active: repeating the snapshot, including phase
   // transition not represented as an arena win, cannot finish the timer.
   t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n+Duration::from_secs(2));status(&t,"running");
   wins.insert(final_id);t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,false,true,n+Duration::from_millis(2500));status(&t,"finished");assert_eq!(t.run.as_ref().unwrap().ms,2500);assert_eq!(t.best.as_ref().unwrap().ms,2500);assert_eq!(t.split_ids().last(),Some(&final_id));
   t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n+Duration::from_secs(600));assert_eq!(t.run.as_ref().unwrap().ms,2500);t.flush();let mut t=Timer::new(p.clone(),wr);let q=t.goal_plan(Some("A-g2"),"cat-g2",&o).unwrap();t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,false,false,n+Duration::from_secs(601));status(&t,"finished");assert_eq!(t.best.as_ref().unwrap().ms,2500);assert!(t.error.is_none());
   fs::remove_dir_all(p).unwrap();
  }
 }
 #[test]fn focused_random_main_all_and_one_custom_no_premature_finish(){
  let p=root("random");let n=Instant::now();let mut t=Timer::new(p.clone(),wr);let all=ids(1..=208);let g=ids(1..=44);let o=GoalOptions{mode:"random".into(),default:"main".into(),allowed:all.clone(),presets:BTreeMap::from([("main".into(),g),("all".into(),all)])};
  for (j,kind) in ["main","all","custom"].into_iter().enumerate(){let scope=format!("A{j}");let cat=format!("cat{j}");let q=t.goal_plan(Some(&scope),&cat,&o).unwrap();let custom=if kind=="custom"{ids([137])}else{ids([])};let q=t.configure_goal(q.scope.as_deref().unwrap(),Some(&scope),&cat,&o,kind,&custom).unwrap();let mut wins=ids([]);let start=j as u64*200000;
   let mut order=Vec::new();let end=*q.goals.iter().next().unwrap();for id in (1..=208).rev(){if id!=end{order.push(id)}}order.push(end);
   t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n+Duration::from_millis(start));status(&t,"running");
   for (i,id) in order.into_iter().enumerate(){wins.insert(id);let elapsed=(i as u64+1)*500;t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,true,true,n+Duration::from_millis(start+elapsed));status(&t,if i==207{"finished"}else{"running"});if i<207{assert!(t.best.is_none())}}
   assert_eq!(t.run.as_ref().unwrap().ms,104000);assert_eq!(t.best.as_ref().unwrap().ms,104000);assert_eq!(t.run.as_ref().unwrap().goals.len(),match kind{"main"=>44,"all"=>208,_=>1});t.flush();t=Timer::new(p.clone(),wr);let q=t.goal_plan(Some(&scope),&cat,&o).unwrap();t.observe(q.scope.as_deref(),&q.category,&wins,&q.goals,false,false,n+Duration::from_millis(start+900000));status(&t,"finished");assert_eq!(t.best.as_ref().unwrap().ms,104000);
  }
  fs::remove_dir_all(p).unwrap();
 }
 #[test]fn rollback_auto_retry_or_fresh_scope_does_not_clobber_unsafe_file(){
  let p=root("auto-retry");let n=Instant::now();let mut t=Timer::new(p.clone(),wr);let g=ids([1]);let no=ids([]);t.observe(Some("A"),"cat",&no,&g,true,true,n);
  t.link_previous(Some("A"),"B").unwrap();let file=p.join("previous-B.txt");let bytes=fs::read(&file).unwrap();fs::remove_file(&file).unwrap();fs::create_dir(&file).unwrap();
  assert!(t.link_previous(Some("A"),"C").is_err()); // genuine open transaction
  assert!(t.abort_previous("B").is_err());assert!(file.is_dir());fs::remove_dir(&file).unwrap();wr(&file,&bytes).unwrap();
  t.observe(Some("A"),"cat",&g,&g,true,true,n+Duration::from_secs(1));
  // A new link for the same base automatically retries the failed abort.
  t.link_previous(Some("A"),"B").unwrap();assert_ne!(fs::read(&file).unwrap(),bytes);t.commit_previous("B");
  t.link_previous(Some("A"),"C").unwrap();let file=p.join("previous-C.txt");wr(&file,b"changed external metadata").unwrap();
  assert!(t.abort_previous("C").is_err());t.link_previous(Some("A"),"D").unwrap();t.commit_previous("D");assert_eq!(fs::read(&file).unwrap(),b"changed external metadata");
  fs::remove_dir_all(p).unwrap();
 }
}

#[cfg(test)]mod checked_shutdown_tests{
 use super::*;
 fn write(path:&Path,bytes:&[u8])->io::Result<()>{fs::create_dir_all(path.parent().unwrap())?;fs::write(path,bytes)}
 fn denied(_: &Path,_:&[u8])->io::Result<()>{Err(io::Error::other("blocked final save"))}
 #[test]fn shutdown_reports_write_failure_and_retry(){
  let dir=std::env::temp_dir().join(format!("eps-stop-timer-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let mut t=Timer::new(dir.clone(),write);t.observe(Some("A"),"category",&BTreeSet::new(),&BTreeSet::from([1]),true,true,Instant::now());t.write=denied;
  assert!(t.flush_checked().is_err());assert!(t.dirty);
  t.write=write;assert!(t.flush_checked().is_ok());assert!(!t.dirty);fs::remove_dir_all(dir).unwrap();
 }
}
