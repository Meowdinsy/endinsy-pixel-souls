//! Manual character/journey profiles until the active save identity is verified.
//! No process data is used as a persistent identity. In-world pointer is only
//! an ephemeral guard for explicit user confirmation.
use crate::{er::json,live_map::Layout,live_state::Tracker,uid};
use std::{collections::BTreeMap,fs,io::{self,Read,Write},path::{Path,PathBuf}};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Scope{pub id:String,pub cycle:u32}
impl Scope{
 pub fn new(id:&str,cycle:u32)->Result<Self,String>{
  if !valid_id(id)||!(1..=10000).contains(&cycle){return Err("Недопустимый профиль или цикл".into())}
  Ok(Self{id:id.into(),cycle})
 }
 pub fn parse(body:&str)->Result<Self,String>{
  let (id,cycle)=body.split_once('\t').ok_or("Ожидаю профиль и цикл")?;
  Self::new(id,cycle.parse().map_err(|_|"Недопустимый цикл")?)
 }
}
pub type WorldToken=(u32,u64);
fn valid_id(s:&str)->bool{!s.is_empty()&&s.len()<=96&&s.chars().all(|x|x.is_ascii_alphanumeric()||x=='-')}
fn valid_name(s:&str)->bool{!s.trim().is_empty()&&s.chars().count()<=64&&!s.chars().any(char::is_control)}
pub fn atomic_write(path:&Path,text:&str)->io::Result<()>{
 crate::safe_atomic_write(path,text.as_bytes())
}
/// Persist the source-mode selection before committing the new in-memory mode.
/// Unlike a best-effort write, this creates the data directory and reports errors.
pub fn persist_source_mode(path:&Path,vanilla:bool)->io::Result<()>{atomic_write(path,if vanilla{"vanilla"}else{"random"})}
// Progress/profile registries contain only a few KiB of IDs and counters.
// A generous explicit cap avoids allocating an arbitrary corrupt file, and
// prevents a failed/oversized read from being treated as an empty run.
const PROGRESS_CAP:usize=512*1024;
fn bounded_progress_bytes(path:&Path)->io::Result<Vec<u8>>{
 let f=fs::File::open(path)?;let m=f.metadata()?;
 if !m.is_file()||m.len()>PROGRESS_CAP as u64{return Err(io::Error::new(io::ErrorKind::InvalidData,"Oversized or invalid progress file"))}
 let mut b=Vec::with_capacity(m.len() as usize);f.take(PROGRESS_CAP as u64+1).read_to_end(&mut b)?;
 if b.len()>PROGRESS_CAP{return Err(io::Error::new(io::ErrorKind::InvalidData,"Oversized progress file"))}Ok(b)
}
pub fn read_progress(path:&Path)->io::Result<String>{String::from_utf8(bounded_progress_bytes(path)?).map_err(|e|io::Error::new(io::ErrorKind::InvalidData,e))}
/// Before an explicit reset, archive the exact previous run. Never overwrite an archive.
pub fn archive_reset(path:&Path)->io::Result<Option<PathBuf>>{
 let raw=match bounded_progress_bytes(path){Ok(raw)=>raw,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
 let archive=path.with_extension(format!("before-reset-{}.bak",uid()));
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&archive)?;
 f.write_all(&raw)?;f.sync_all()?;Ok(Some(archive))
}
#[derive(Default,Clone)]
struct Registry{names:BTreeMap<String,String>,imported:Option<Scope>}
impl Registry{
 fn parse(text:&str)->Result<Self,String>{
  let mut it=text.lines();if it.next()!=Some("ERCHAR1"){return Err("Повреждён каталог персонажей".into())}
  let mut out=Self::default();
  for line in it{
   let mut parts=line.splitn(3,'\t');
   let kind=parts.next();let id=parts.next().ok_or("Неверная запись профиля")?;
   let value=parts.next().ok_or("Неверная запись профиля")?;
   if !valid_id(id){return Err("Неверный ID профиля".into())}
   match kind{
    Some("C") if valid_name(value)&&out.names.len()<100=>{if out.names.insert(id.into(),value.into()).is_some(){return Err("Дублирующийся ID профиля".into())}},
    Some("I") if out.imported.is_none()=>{out.imported=Some(Scope::new(id,value.parse().map_err(|_|"Неверный цикл импорта")?)?)},
    _=>return Err("Неверная запись профиля".into()),
   }
  }
  if out.imported.as_ref().is_some_and(|x|!out.names.contains_key(&x.id)){return Err("Неверный получатель импорта".into())}
  Ok(out)
 }
 fn text(&self)->String{
  let mut t="ERCHAR1\n".to_owned();
  for(id,name)in &self.names{t.push_str(&format!("C\t{id}\t{name}\n"))}
  if let Some(v)=&self.imported{t.push_str(&format!("I\t{}\t{}\n",v.id,v.cycle))}
  t
 }
}
pub struct Profiles{
 root:PathBuf,base:String,registry:Registry,pub error:Option<String>,
 pub selected:Option<Scope>,ready:Option<WorldToken>,confirmed:Option<WorldToken>,pub revision:u64,
}
impl Profiles{
 pub fn load(root:&Path,base:&str)->Self{
  let mut s=Self{root:root.into(),base:base.into(),registry:Registry::default(),error:None,selected:None,ready:None,confirmed:None,revision:0};
  match read_progress(&s.registry_path()){
   Ok(text)=>match Registry::parse(&text){Ok(reg)=>s.registry=reg,Err(e)=>s.error=Some(e)},
   Err(e) if e.kind()==io::ErrorKind::NotFound=>{},
   Err(e)=>s.error=Some(format!("Не удалось прочитать каталог персонажей: {e}")),
  }
  s
 }
 fn registry_path(&self)->PathBuf{self.root.join("er-data").join(format!("character-profiles-{}.txt",self.base))}
 fn guard(&self)->Result<(),String>{if let Some(e)=&self.error{Err(e.clone())}else{Ok(())}}
 pub fn legacy_path(&self,layout:&Layout)->PathBuf{self.root.join("er-data").join(format!("live-{}-{}.txt",&layout.digest[..16],self.base))}
 pub fn scope_path(&self,layout:&Layout,s:&Scope)->PathBuf{self.root.join("er-data").join(format!("character-{}-{}-{}-journey{}.txt",&layout.digest[..16],self.base,s.id,s.cycle))}
 fn persist_registry(&self,reg:&Registry)->Result<(),String>{atomic_write(&self.registry_path(),&reg.text()).map_err(|e|format!("Не удалось сохранить каталог персонажей: {e}"))}
 pub fn create(&mut self,name:&str,cycle:u32)->Result<Scope,String>{
  self.guard()?;let name=name.trim();if !valid_name(name)||self.registry.names.len()>=100{return Err("Имя персонажа должно содержать 1–64 символа; максимум 100 персонажей".into())}
  let mut next=self.registry.clone();let id=format!("char-{}",uid());
  let s=Scope::new(&id,cycle)?;
  if next.names.insert(id,name.into()).is_some(){return Err("Повтори создание персонажа".into())}
  self.persist_registry(&next)?;self.registry=next;Ok(s)
 }
 pub fn validate_scope(&self,scope:&Scope)->Result<(),String>{self.guard()?;if !self.registry.names.contains_key(&scope.id){return Err("Персонаж не найден".into())}Scope::new(&scope.id,scope.cycle).map(|_|())}
 pub fn select(&mut self,scope:Option<Scope>){self.selected=scope;self.invalidate();self.revision=self.revision.wrapping_add(1)}
 pub fn invalidate(&mut self){self.ready=None;self.confirmed=None;self.revision=self.revision.wrapping_add(1)}
 pub fn observe_world(&mut self,token:WorldToken)->bool{
  if self.ready!=Some(token){self.ready=Some(token);self.confirmed=None;self.revision=self.revision.wrapping_add(1)}
  self.error.is_none()&&self.selected.is_some()&&self.confirmed==Some(token)
 }
 pub fn auto_confirm(&mut self,token:WorldToken){self.ready=Some(token);self.confirmed=Some(token);}
 pub fn confirm(&mut self)->Result<(),String>{
  self.guard()?;if self.selected.is_none(){return Err("Выбери персонажа и цикл".into())}
  let token=self.ready.ok_or("Сначала загрузи персонажа в игровой мир и включи автосчёт")?;
  self.confirmed=Some(token);self.revision=self.revision.wrapping_add(1);Ok(())
 }
 pub fn selected_path(&self,layout:&Layout)->PathBuf{
  self.selected.as_ref().map(|s|self.scope_path(layout,s)).unwrap_or_else(||self.legacy_path(layout))
 }
 pub fn load_scope(&self,layout:Layout,scope:Option<&Scope>,template:&Tracker)->Result<(Tracker,PathBuf),String>{
  if !layout.vanilla{return Err("Профили доступны только в обычной игре".into())}
  if let Some(sc)=scope{self.validate_scope(sc)?}
  let path=scope.map(|s|self.scope_path(&layout,s)).unwrap_or_else(||self.legacy_path(&layout));
  let mut next=Tracker::new(layout,uid());next.mode=template.mode;next.show_deaths=template.show_deaths;
  match read_progress(&path){
   Ok(text)=>next.restore(&text)?,
   Err(e) if e.kind()==io::ErrorKind::NotFound=>{
    // Never create an unassigned legacy run. New character cycles persist an
    // empty run to establish a separate scope before tracking.
    if scope.is_some(){atomic_write(&path,&next.serialize()).map_err(|e|e.to_string())?}
   },
   Err(e)=>return Err(e.to_string())
  };Ok((next,path))
 }
 pub fn import_legacy(&mut self,t:&Tracker)->Result<Tracker,String>{
  self.guard()?;let scope=self.selected.as_ref().ok_or("Выбери профиль для импорта")?.clone();
  if self.registry.imported.is_some(){return Err("Старый прогресс уже был явно привязан".into())}
  if !t.layout.vanilla||!t.seen.is_empty()||!t.wins.is_empty()||t.deaths!=0{return Err("Импорт возможен только в пустой профиль".into())}
  let path=self.legacy_path(&t.layout);
  let text=read_progress(&path).map_err(|e|format!("Не удалось прочитать непривязанный прогресс: {e}"))?;
  let mut next=Tracker::new(t.layout.clone(),uid());next.restore(&text)?;next.run=uid();
  // Put the explicit association in a durable registry first. If the
  // destination write fails, revert it; never delete or modify legacy data.
  let mut reg=self.registry.clone();reg.imported=Some(scope.clone());self.persist_registry(&reg)?;
  if let Err(e)=atomic_write(&self.scope_path(&t.layout,&scope),&next.serialize()){
   let _=self.persist_registry(&self.registry);return Err(format!("Не удалось импортировать прогресс: {e}"))
  }
  self.registry=reg;self.invalidate();Ok(next)
 }
 pub fn writable(&self)->bool{self.selected.is_some()&&self.error.is_none()}
 pub fn add_json(&self,mut text:String,layout:&Layout)->String{
  if !layout.vanilla{return text}
  text.pop();
  let profiles=self.registry.names.iter().map(|(id,name)|format!("{{\"id\":{},\"name\":{}}}",json(id),json(name))).collect::<Vec<_>>().join(",");
  let scope=self.selected.as_ref().and_then(|s|self.registry.names.get(&s.id).map(|n|format!("{{\"id\":{},\"name\":{},\"cycle\":{}}}",json(&s.id),json(n),s.cycle))).unwrap_or("null".into());
  let error=self.error.as_ref().map(|e|json(e)).unwrap_or("null".into());
  format!("{text},\"characterProfiles\":[{profiles}],\"characterScope\":{scope},\"characterConfirmed\":{},\"characterWorldReady\":{},\"characterIdentity\":\"manual\",\"legacyAvailable\":{},\"legacyImported\":{},\"characterError\":{error}}}",self.selected.is_some()&&self.confirmed.is_some()&&self.confirmed==self.ready,self.ready.is_some(),self.legacy_path(layout).is_file(),self.registry.imported.is_some())
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn setup()->(PathBuf,Layout,Tracker,Profiles){
  let root=std::env::temp_dir().join(uid());let layout=crate::live_map::test_vanilla_layout();let t=Tracker::new(layout.clone(),uid());let p=Profiles::load(&root,"default");(root,layout,t,p)
 }
 #[test]fn names_cycles_and_reload_are_isolated(){
  let(root,l,t,mut p)=setup();let a=p.create("same",1).unwrap();let b=p.create("same",1).unwrap();assert_ne!(a.id,b.id);
  let a2=Scope::new(&a.id,2).unwrap();let (mut ta,pa)=p.load_scope(l.clone(),Some(&a),&t).unwrap();ta.mark_group(10000800);ta.deaths=2;atomic_write(&pa,&ta.serialize()).unwrap();
  let (mut tb,pb)=p.load_scope(l.clone(),Some(&b),&ta).unwrap();assert!(tb.wins.is_empty());assert_ne!(pa,pb);tb.mark_group(10000850);atomic_write(&pb,&tb.serialize()).unwrap();
  let (ta2,pa2)=p.load_scope(l.clone(),Some(&a2),&ta).unwrap();assert!(ta2.wins.is_empty());assert_ne!(pa,pa2);
  let mut restored=Profiles::load(&root,"default");let (tr,_)=restored.load_scope(l.clone(),Some(&a),&t).unwrap();assert_eq!(tr.wins,ta.wins);assert_eq!(tr.deaths,2);assert!(restored.selected.is_none());
  restored.select(Some(a));assert!(!restored.observe_world((3,10)));assert!(restored.confirm().is_ok());assert!(restored.observe_world((3,10)));
  restored.invalidate();assert!(!restored.observe_world((3,10)));restored.confirm().unwrap();assert!(!restored.observe_world((3,11)));restored.confirm().unwrap();assert!(!restored.observe_world((4,11)));
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn explicit_reset_archives_exact_previous_file(){
  let root=std::env::temp_dir().join(uid());fs::create_dir_all(&root).unwrap();let p=root.join("live.txt");
  assert!(archive_reset(&p).unwrap().is_none());let old=b"old progress\n";fs::write(&p,old).unwrap();
  let copy=archive_reset(&p).unwrap().unwrap();assert_eq!(fs::read(&copy).unwrap(),old);assert_eq!(fs::read(&p).unwrap(),old);
  atomic_write(&p,"new run").unwrap();assert_eq!(fs::read(&copy).unwrap(),old);assert_eq!(fs::read_to_string(&p).unwrap(),"new run");
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_failed_legacy_import_keeps_original_and_retry_is_safe(){
  let(root,l,mut t,mut p)=setup();t.mark_group(10000800);t.deaths=8;let legacy=p.legacy_path(&l);atomic_write(&legacy,&t.serialize()).unwrap();let original=fs::read(&legacy).unwrap();
  let a=p.create("audit",1).unwrap();let (blank,path)=p.load_scope(l.clone(),Some(&a),&t).unwrap();p.select(Some(a.clone()));
  let registry=fs::read(p.registry_path()).unwrap();let old_dest=fs::read(&path).unwrap();fs::create_dir(path.with_extension("tmp")).unwrap();
  assert!(p.import_legacy(&blank).is_err());assert!(p.registry.imported.is_none());assert_eq!(fs::read(p.registry_path()).unwrap(),registry);assert_eq!(fs::read(&legacy).unwrap(),original);assert_eq!(fs::read(&path).unwrap(),old_dest);
  fs::remove_dir(path.with_extension("tmp")).unwrap();let imported=p.import_legacy(&blank).unwrap();assert_eq!(imported.wins,t.wins);assert_eq!(imported.deaths,8);assert_eq!(fs::read(&legacy).unwrap(),original);fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_large_progress_file_never_overwritten_on_archive_reset(){
  let root=std::env::temp_dir().join(uid());fs::create_dir_all(&root).unwrap();let p=root.join("oversized.txt");fs::File::create(&p).unwrap().set_len(512*1024+1).unwrap();
  assert!(archive_reset(&p).is_err());assert_eq!(fs::metadata(&p).unwrap().len(),512*1024+1);assert_eq!(fs::read_dir(&root).unwrap().count(),1);fs::remove_dir_all(root).unwrap();
 }
 #[test]fn legacy_is_read_only_and_explicitly_imported_once(){
  let(root,l,mut t,mut p)=setup();t.mark_group(10000800);let legacy=p.legacy_path(&l);atomic_write(&legacy,&t.serialize()).unwrap();
  let original=fs::read(&legacy).unwrap();let a=p.create("A",1).unwrap();let b=p.create("B",1).unwrap();
  let (ta,_)=p.load_scope(l.clone(),Some(&a),&t).unwrap();assert!(ta.wins.is_empty());p.select(Some(a));let imported=p.import_legacy(&ta).unwrap();assert_eq!(imported.wins,t.wins);assert_eq!(fs::read(&legacy).unwrap(),original);
  let (tb,_)=p.load_scope(l.clone(),Some(&b),&t).unwrap();p.select(Some(b));assert!(p.import_legacy(&tb).is_err());assert!(tb.wins.is_empty());
  let p=Profiles::load(&root,"default");let (legacy_view,_)=p.load_scope(l.clone(),None,&t).unwrap();assert_eq!(legacy_view.wins,t.wins);assert!(!p.writable());
  let mut r=l;r.vanilla=false;assert_eq!(p.add_json("{}".into(),&r),"{}");
  std::fs::remove_dir_all(root).unwrap();
 }
}

#[cfg(test)]mod source_mode_tests{
 use super::*;
 #[test]fn source_mode_creates_directory_and_preserves_old_value_on_failure(){
  let root=std::env::temp_dir().join(uid());let path=root.join("er-data").join("source-mode.txt");
  persist_source_mode(&path,true).unwrap();assert_eq!(fs::read_to_string(&path).unwrap(),"vanilla");
  fs::create_dir(path.with_extension("tmp")).unwrap();
  assert!(persist_source_mode(&path,false).is_err());assert_eq!(fs::read_to_string(&path).unwrap(),"vanilla");
  fs::remove_dir(path.with_extension("tmp")).unwrap();persist_source_mode(&path,false).unwrap();assert_eq!(fs::read_to_string(&path).unwrap(),"random");
  fs::remove_dir_all(root).unwrap();
 }
}
