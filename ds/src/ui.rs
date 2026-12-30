#[path="ui_language.rs"] mod ui_language;
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},net::{TcpListener,TcpStream},path::{Path,PathBuf},time::{Duration,Instant}};
use endinsy_pixel_souls::{ds3,placements::{self,Arena,Mapping,Placement}};
#[path="profiles.rs"]mod profiles;
#[path="wide_history.rs"]mod wide_history;
#[path="layout_guard.rs"]mod layout_guard;
use profiles::{Book,Run,Prefs,CharacterScope,fingerprint};
use crate::identity::Observation;
#[derive(Clone)]struct ClosingSave{prior:Observation,id:u64,started:Instant,probe:Option<Observation>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Game{Ds1,Ds3}
impl Game{fn key(self)->&'static str{match self{Self::Ds1=>"ds1",Self::Ds3=>"ds3"}}}
const PORT:u16=17847;
const HOST:&str="127.0.0.1:17847";
const BOSSES:&[(u32,u8,&str,&str)]=&[
(1810800,0,"Демон Прибежища","Asylum Demon"),(1410800,1,"Ложе Хаоса","Bed of Chaos"),
(1010800,2,"Горгульи Колокола","Bell Gargoyles"),(1210401,3,"Чёрный дракон Каламит","Black Dragon Kalameet"),
(1010750,4,"Демон Капра","Capra Demon"),(1410600,5,"Неутомимый воин","Ceaseless Discharge"),
(1410700,6,"Демон-стоног","Centipede Demon"),(1400800,7,"Ведьма Хаоса Квилег","Chaos Witch Quelaag"),
(1100160,8,"Присцилла Полукровка","Crossbreed Priscilla"),(1510650,9,"Тёмное Солнце Гвиндолин","Dark Sun Gwyndolin"),
(1410400,10,"Мудрый демон Огня","Demon Firesage"),(1510800,11,"Орнштейн и Смоуг","Ornstein and Smough"),
(1600800,12,"Четыре Короля","Four Kings"),(1000800,13,"Разверстый дракон","Gaping Dragon"),
(1310800,14,"Нито, Повелитель Могил","Gravelord Nito"),(1800800,15,"Гвин, Повелитель Пепла","Gwyn, Lord of Cinder"),
(1500800,16,"Стальной голем","Iron Golem"),(1210820,17,"Арториас Путник Бездны","Knight Artorias"),
(1210840,18,"Манус, Отец Бездны","Manus, Father of the Abyss"),(1200801,19,"Лунная бабочка","Moonlight Butterfly"),
(1300800,20,"Вихрь","Pinwheel"),(1210800,21,"Страж святилища","Sanctuary Guardian"),
(1700800,22,"Нагой Сит","Seath the Scaleless"),(1200800,23,"Великий Волк Сиф","Great Grey Wolf Sif"),
(1810810,24,"Бродячий демон","Stray Demon"),(1010700,25,"Демон-телец","Taurus Demon"),
(1510801,27,"Орнштейн","Ornstein"),(1510811,28,"Смоуг","Smough")];
fn names(id:u32)->(u8,&'static str,&'static str){BOSSES.iter().find(|x|x.0==id).map(|x|(x.1,x.2,x.3)).unwrap_or((26,"Неизвестный босс","Unknown boss"))}
fn dlc(id:u32)->bool{matches!(id,1210401|1210800|1210820|1210840)}
fn vanilla()->Mapping{Mapping{seed:0,arenas:placements::ARENAS.iter().map(|&(destination,flag,observed)|Arena{destination,flag,observed,first:Placement{destination,source:destination,name:names(destination).2.into()},branches:vec![]}).collect()}}
const DS3_BOSSES:&[(u32,u8,u8,&str,&str,&str,&str)]=&[
(4000800,0,0,"Судия Гундир","Iudex Gundyr","Судия Гундир","Iudex Gundyr"),
(3000800,1,1,"Вордт из Холодной долины","Vordt of the Boreal Valley","Вордт из Холодной долины","Vordt of the Boreal Valley"),
(3100800,2,2,"Проклятое Великое древо","Curse-rotted Greatwood","Проклятое Великое древо","Curse-rotted Greatwood"),
(3300850,3,3,"Знаток кристальных чар","Crystal Sage","Знаток кристальных чар","Crystal Sage"),
(3500800,4,4,"Дьяконы глубин","Deacons of the Deep","Дьяконы глубин","Deacons of the Deep"),
(3300801,5,5,"Хранители Бездны","Abyss Watchers","Хранители Бездны","Abyss Watchers"),
(3800800,6,6,"Верховный повелитель Вольнир","High Lord Wolnir","Верховный повелитель Вольнир","High Lord Wolnir"),
(3800830,7,7,"Старый король демонов","Old Demon King","Старый король демонов","Old Demon King"),
(3700850,8,8,"Понтифик Саливан","Pontiff Sulyvahn","Понтифик Саливан","Pontiff Sulyvahn"),
(3900800,9,9,"Гигант Йорм","Yhorm the Giant","Гигант Йорм","Yhorm the Giant"),
(3700800,10,10,"Олдрик, пожиратель богов","Aldrich, Devourer of Gods","Олдрик, пожиратель богов","Aldrich, Devourer of Gods"),
(3000899,11,11,"Танцовщица Холодной долины","Dancer of the Boreal Valley","Танцовщица Холодной долины","Dancer of the Boreal Valley"),
(3010800,12,12,"Доспехи драконоборца","Dragonslayer Armour","Доспехи драконоборца","Dragonslayer Armour"),
(3000830,13,13,"Оцейрос, Снедаемый король","Oceiros, the Consumed King","Оцейрос, Снедаемый король","Oceiros, the Consumed King"),
(4000830,14,14,"Чемпион Гундир","Champion Gundyr","Чемпион Гундир","Champion Gundyr"),
(3200800,15,15,"Древняя виверна","Ancient Wyvern","Древняя виверна","Ancient Wyvern"),
(3200851,16,34,"Безымянный король","Nameless King","Безымянный король","Nameless King"),
(3410830,17,35,"Лотрик, младший принц","Lothric, Younger Prince","Лориан и Лотрик","Twin Princes"),
(4100800,18,18,"Душа пепла","Soul of Cinder","Душа пепла","Soul of Cinder"),
(4500800,19,36,"Фриде · II–III фазы","Friede · phases II–III","Сестра Фриде","Sister Friede"),
(4500860,20,20,"Хранитель могилы чемпиона и великий волк","Champion’s Gravetender and Greatwolf","Хранитель могилы чемпиона и великий волк","Champion’s Gravetender and Greatwolf"),
(5000801,21,21,"Демон-принц","Demon Prince","Демон-принц","Demon Prince"),
(5100800,22,22,"Сумрак, копьё церкви","Halflight, Spear of the Church","Сумрак, копьё церкви","Halflight, Spear of the Church"),
(5100850,23,23,"Мидир Пожиратель Тьмы","Darkeater Midir","Мидир Пожиратель Тьмы","Darkeater Midir"),
(5110800,24,37,"Рыцарь-раб Гаэль · II–III фазы","Slave Knight Gael · phases II–III","Рыцарь-раб Гаэль","Slave Knight Gael"),
(3200850,16,30,"Повелитель шторма","King of the Storm","Безымянный король","Nameless King"),
(3410832,17,31,"Лориан, старший принц","Lorian, Elder Prince","Лориан и Лотрик","Twin Princes"),
(4500801,19,32,"Сестра Фриде · I фаза","Sister Friede · phase I","Сестра Фриде","Sister Friede"),
(5110801,24,33,"Рыцарь-раб Гаэль · I фаза","Slave Knight Gael · phase I","Рыцарь-раб Гаэль","Slave Knight Gael")];
fn names_for(game:Game,id:u32,random:bool)->(u8,&'static str,&'static str){
 if game==Game::Ds1{return names(id)}
 DS3_BOSSES.iter().find(|x|x.0==id).map(|x|if random{(x.2,x.3,x.4)}else{(x.1,x.5,x.6)}).unwrap_or((25,"Неизвестный босс","Unknown boss"))
}
fn dlc_for(game:Game,id:u32)->bool{if game==Game::Ds1{dlc(id)}else{matches!(id,4500800|4500801|4500860|5000801|5100800|5100850|5110800|5110801)}}
fn vanilla_for(game:Game)->Mapping{
 if game==Game::Ds1{return vanilla()}
 Mapping{seed:0,arenas:ds3::ARENAS.iter().map(|&(destination,flag,_)|Arena{destination,flag,observed:true,first:Placement{destination,source:destination,name:names_for(game,destination,false).2.into()},branches:vec![]}).collect()}
}
fn ds3_mapping(input:&str,seed:u32)->Result<Mapping,String>{
 let m=ds3::parse(input,seed)?;
 let mut arenas=Vec::new();
 for a in m.arenas{
  let &(_,_,extra)=ds3::ARENAS.iter().find(|x|x.0==a.destination).ok_or("Unknown DS3 arena")?;
  let source=*a.portraits.last().ok_or("Missing final portrait")?;
  let branches=if let Some(dest)=extra{let source=a.portraits[0];vec![Placement{destination:dest,source,name:names_for(Game::Ds3,source,true).2.into()}]}else{vec![]};
  // Every final flag is explicitly set by the installed game's final defeat event.
  arenas.push(Arena{destination:a.destination,flag:a.flag,observed:true,first:Placement{destination:a.destination,source,name:names_for(Game::Ds3,source,true).2.into()},branches});
 }
 Ok(Mapping{seed,arenas})
}
fn json(s:&str)->String{let mut o=String::from("\"");for c in s.chars(){match c{'"'=>o.push_str("\\\""),'\\'=>o.push_str("\\\\"),'\n'=>o.push_str("\\n"),'\r'=>o.push_str("\\r"),c if c.is_control()=>o.push_str(&format!("\\u{:04x}",c as u32)),c=>o.push(c)}}o.push('"');o}
fn latest(game:Game,folder:&Path)->Result<(Mapping,PathBuf),String>{mapping_for_seed(game,folder,None)}
fn named_seed(p:&Path)->Option<u32>{p.file_name()?.to_str()?.split("_log_").nth(1)?.split('_').next()?.parse().ok()}
fn log_files(folder:&Path,wanted:Option<u32>)->Result<Vec<(std::time::SystemTime,PathBuf,u32)>,String>{
 let dir=if folder.join("spoiler_logs").is_dir(){folder.join("spoiler_logs")}else{folder.to_path_buf()};
 let mut files=fs::read_dir(dir).map_err(|_|"Папка логов недоступна".to_string())?.filter_map(Result::ok)
  .filter_map(|e|{let p=e.path();let m=e.metadata().ok()?;let seed=named_seed(&p)?;if !m.is_file()||p.extension()?.to_str()?!="txt"||wanted.is_some_and(|x|x!=seed){return None;}Some((m.modified().ok()?,p,seed))}).collect::<Vec<_>>();
 files.sort_by(|a,b|b.0.cmp(&a.0).then_with(||b.1.cmp(&a.1)));Ok(files)
}
fn map_file(game:Game,p:&Path,wanted:Option<u32>)->Result<Mapping,String>{
 let meta=fs::metadata(p).map_err(|e|e.to_string())?;if !meta.is_file()||meta.len()>16*1024*1024||p.extension().and_then(|x|x.to_str())!=Some("txt"){return Err("Invalid spoiler log".into());}
 let text=endinsy_pixel_souls::read_bounded_text(p,16*1024*1024).map_err(|e|e.to_string())?;
 let mut seeds=Vec::new();for raw in text.lines(){if let Some(h)=raw.trim().trim_start_matches('\u{feff}').strip_prefix("Options and seed:"){for token in h.split_whitespace(){if let Some(x)=token.strip_prefix("seed:"){seeds.push(x.parse::<u32>().map_err(|_|"Invalid seed")?);}}}}
 if seeds.len()!=1||wanted.is_some_and(|x|x!=seeds[0])||named_seed(p).is_some_and(|x|x!=seeds[0]){return Err("Wrong or ambiguous spoiler-log seed".into());}
 if game==Game::Ds1{placements::parse(&text,seeds[0])}else{ds3_mapping(&text,seeds[0])}
}
fn mapping_for_seed(game:Game,folder:&Path,wanted:Option<u32>)->Result<(Mapping,PathBuf),String>{
 // A direct log path intentionally pins that file (including on New Run).
 if folder.is_file(){return Ok((map_file(game,folder,wanted)?,folder.to_path_buf()));}
 let files=log_files(folder,wanted)?;let (_,p,seed)=files.first().ok_or("Папка не содержит подходящих логов")?;
 Ok((map_file(game,p,Some(*seed))?,p.clone()))
}
fn unique_legacy_mapping(game:Game,folder:&Path,seed:u32)->Result<Mapping,String>{
 if folder.is_file(){return map_file(game,folder,Some(seed));}
 let mut unique:Option<Mapping>=None;
 for (_,file,_) in log_files(folder,Some(seed))?{
  let map=map_file(game,&file,Some(seed))?;if unique.as_ref().is_some_and(|old|fingerprint(game,true,old)!=fingerprint(game,true,&map)){return Err("Неоднозначный старый сид; укажите точный лог / Ambiguous saved seed".into());}
  unique=Some(map);
 }
 unique.ok_or("Сохранённый лог недоступен / Saved log missing".into())
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum LoadBlock{MissingLog(u32),InvalidSettings,InvalidProfiles}
struct State{book:Book,wide_history:wide_history::WideHistory,character_auto:bool,closing_save:Option<ClosingSave>,auto_probe:Option<(Observation,BTreeMap<u32,bool>)>,auto_current:Option<Observation>,character_error:String,character_confirmed:bool,character_ready:bool,character_token:Option<(u64,u64)>,character_probe:Option<BTreeMap<u32,bool>>,blocked_pid:Option<u32>,layout_guard:Option<layout_guard::Guard>,layout_guard_invalid:bool,load_block:Option<LoadBlock>,game:Game,map:Mapping,folder:PathBuf,mode:bool,done:BTreeSet<u32>,branches:BTreeSet<u32>,undo:Vec<(BTreeSet<u32>,BTreeSet<u32>,u32)>,selected:u32,last:u32,deaths:u32,death_counter:crate::death_counter::DeathCounter,show_deaths:bool,show_dlc:bool,lang:bool,status:String,auto:bool,waiting:bool,seed_changed:bool,await_fresh:bool,next_attach:Instant,probe:Option<BTreeMap<u32,bool>>,previous:Option<BTreeMap<u32,bool>>,pending:BTreeSet<u32>,active:Vec<u32>,data:PathBuf,stop:bool,timer:Option<crate::run_timer::Timer>,timer_world:Option<(u64,u64)>,
#[cfg(all(windows,target_pointer_width="64"))]reader:Option<crate::windows::UiReader>}
impl State{
 fn new(data:PathBuf)->Self{Self::for_game(Game::Ds1,data)}
 fn for_game(game:Game,data:PathBuf)->Self{let death_counter=crate::death_counter::DeathCounter::new(data.join("death-mode.txt"));Self{book:Book::default(),wide_history:wide_history::WideHistory::default(),character_auto:false,closing_save:None,auto_probe:None,auto_current:None,character_error:String::new(),character_confirmed:false,character_ready:false,character_token:None,character_probe:None,blocked_pid:None,layout_guard:None,layout_guard_invalid:false,load_block:None,game,map:vanilla_for(game),folder:PathBuf::new(),mode:false,done:BTreeSet::new(),branches:BTreeSet::new(),undo:vec![],selected:0,last:0,deaths:0,death_counter,show_deaths:true,show_dlc:true,lang:false,status:"Ручной режим / Manual mode".into(),auto:false,waiting:false,seed_changed:false,await_fresh:false,next_attach:Instant::now(),probe:None,previous:None,pending:BTreeSet::new(),active:Vec::new(),data,stop:false,timer:None,timer_world:None,#[cfg(all(windows,target_pointer_width="64"))]reader:None}}
 // The optional journal is derived exclusively from committed progress and
 // coherent gauge observations, even when no OBS client is connected.
 fn sync_wide(&mut self){
  let key=if self.load_block.is_none()&&self.book.active!=0{Some(format!("{}-{}",self.book.active,fingerprint(self.game,self.mode,&self.map)))}else{None};
  let mut allowed=BTreeSet::new();let mut done=Vec::new();
  for a in &self.map.arenas{
   allowed.insert(a.destination);if self.done.contains(&a.destination){done.push(a.destination);}
   for p in &a.branches{
    allowed.insert(p.destination);
    if if self.game==Game::Ds3{self.done.contains(&a.destination)}else{self.branches.contains(&p.destination)}{done.push(p.destination);}
   }
  }
  self.wide_history.sync(&self.data,key,&allowed,&self.active,&done,self.last);
 }
 fn current_run(&self)->Run{Run{mode:self.mode,map:self.map.clone(),done:self.done.clone(),branches:self.branches.clone(),last:self.last,deaths:self.deaths}}
 fn prefs(&self,folder:PathBuf)->Prefs{Prefs{folder,show_deaths:self.show_deaths,show_dlc:self.show_dlc,lang:self.lang}}
 // Allocate all new profile identities centrally. A crashed New Run can
 // leave a previous timer file even if the user next creates a character,
 // selects a different NG cycle, imports legacy progress or restores a log.
 // Never reuse an orphan identity, even when the timer is not initialized.
 fn append_run(&self,book:&mut Book,run:Run)->Result<u64,String>{
  let mut id=book.runs.keys().next_back().copied().unwrap_or(0).checked_add(1).ok_or("Too many history entries")?;
  let fp=run.fingerprint(self.game);let mut attempts=0;
  loop{
   let base=format!("{}-{}{}",id,fp,if run.mode{""}else{"-g2"});
   let path=self.data.join("timer").join(format!("previous-{base}.txt"));
   match fs::symlink_metadata(path){Err(e) if e.kind()==std::io::ErrorKind::NotFound=>break,Err(e)=>return Err(format!("Previous attempt path unavailable: {e}")),Ok(_)=>{}}
   attempts+=1;if attempts>=1024{return Err("Too many orphan previous-attempt files; original history protected".into())}
   id=id.checked_add(1).ok_or("Too many history entries")?;
  }
  book.runs.insert(id,run);Ok(id)
 }
 fn snapshot_book(&self)->Result<Book,String>{
  let mut book=self.book.clone();let run=self.current_run();
  // Direct State tests or a migrated legacy run may not yet have a profile.
  if !book.runs.get(&book.active).is_some_and(|old|old.fingerprint(self.game)==run.fingerprint(self.game)){
   let id=self.append_run(&mut book,run)?;book.select(id)?;
  }else{book.runs.insert(book.active,run);}
  Ok(book)
 }
 fn save(&mut self)->Result<(),String>{
  if self.load_block.is_some(){return Ok(());}
  let book=self.snapshot_book()?;profiles::write(&self.data,self.game,&book,&self.prefs(self.folder.clone()))?;self.book=book;Ok(())
 }
 fn set_run(&mut self,run:Run){self.death_counter.reset();self.mode=run.mode;self.map=run.map;self.done=run.done;self.branches=run.branches;self.last=run.last;self.deaths=run.deaths;self.selected=0;self.undo.clear();}
 // Legacy migration must not silently turn damaged values into plausible progress.
 fn legacy_progress(game:Game,v:&[&str])->Result<(u32,BTreeSet<u32>,BTreeSet<u32>,u32),String>{
  if v.len()!=10||!matches!(v[0],"0"|"1")||v[1].parse::<u32>().is_err()||!v[3..6].iter().all(|x|matches!(*x,"0"|"1")){return Err("Invalid legacy settings".into());}
  if v[0]=="0"&&v[1].parse::<u32>().ok()!=Some(0){return Err("Invalid vanilla seed".into());}
  let deaths=v[2].parse::<u32>().map_err(|_|"Invalid legacy deaths")?;if deaths>999999{return Err("Invalid legacy deaths".into());}
  fn csv(v:&str)->Result<BTreeSet<u32>,String>{let mut out=BTreeSet::new();if !v.is_empty(){for x in v.split(','){if !out.insert(x.parse::<u32>().map_err(|_|"Invalid legacy progress id")?){return Err("Duplicate legacy progress ID".into());}}}Ok(out)}
  let done=csv(v[7])?;let branches=csv(v[8])?;let last=v[9].parse::<u32>().map_err(|_|"Invalid legacy last winner")?;
  if !done.iter().all(|id|vanilla_for(game).arenas.iter().any(|a|a.destination==*id))||(!branches.is_empty()&&(game!=Game::Ds1||v[0]!="1"||branches.len()!=1||!done.contains(&1510800)||!branches.iter().all(|id|matches!(*id,1510801|1510811))))||(last!=0&&!done.contains(&last)&&!branches.contains(&last)){return Err("Inconsistent legacy progress IDs".into());}
  Ok((deaths,done,branches,last))
 }
 fn load(&mut self){
  self.load_layout_guard();
  match profiles::read(&self.data,self.game){
   Ok(Some((book,prefs)))=>{
    let run=book.runs[&book.active].clone();self.set_run(run);self.folder=prefs.folder;self.show_deaths=prefs.show_deaths;self.show_dlc=prefs.show_dlc;self.lang=prefs.lang;self.await_fresh=book.fresh.contains(&book.active);self.book=book;
    if self.mode{match latest(self.game,&self.folder){Ok((m,_)) if fingerprint(self.game,true,&m)!=fingerprint(self.game,true,&self.map)=>self.status="Есть другая раскладка; сохранённый забег восстановлен / Another layout available; saved run restored".into(),Err(_)=>self.status="Сохранённая раскладка восстановлена; лог нужен для автосчёта / Saved layout restored; log needed for auto".into(),_=>{}}}return;
   },
   Err(_)=>{self.load_block=Some(LoadBlock::InvalidProfiles);self.status="История повреждена; исходный файл защищён / Invalid history protected".into();return;},Ok(None)=>{}
  }
  let t=match endinsy_pixel_souls::read_bounded_text(&self.data.join("settings.txt"),profiles::LEGACY_CAP){
   Ok(t)=>t,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return,
   Err(_)=>{self.load_block=Some(LoadBlock::InvalidSettings);self.status="Не удалось прочитать сохранение; исходный файл защищён / Saved progress protected".into();return;}
  };
  let v:Vec<_>=t.lines().collect();
  let Ok((deaths,done,branches,last))=Self::legacy_progress(self.game,&v)else{self.load_block=Some(LoadBlock::InvalidSettings);self.status="Сохранение повреждено; исходный файл защищён / Invalid save protected".into();return;};
  self.deaths=deaths;self.show_deaths=v[3]=="1";self.show_dlc=v[4]=="1";self.lang=v[5]=="1";self.folder=PathBuf::from(v[6]);
  if v[0]=="1"{
   let seed=v[1].parse::<u32>().unwrap();self.mode=true;
   if let Ok(map)=unique_legacy_mapping(self.game,&self.folder,seed){self.map=map;}
   else{self.map.seed=seed;self.load_block=Some(LoadBlock::MissingLog(seed));self.status="Сохранённый лог недоступен или неоднозначен: укажите точный лог / Saved log missing or ambiguous; progress protected".into();}
  }
  self.done=done;self.branches=branches;self.last=last;
  if self.load_block.is_none(){
   // Migration is additive: never rewrite the legacy settings.txt.
   if let Err(e)=self.save(){self.load_block=Some(LoadBlock::InvalidSettings);self.status=format!("Миграция не завершена; исходное сохранение защищено / Migration failed: {e}");}
   else if self.mode&&latest(self.game,&self.folder).is_ok_and(|(m,_)|fingerprint(self.game,true,&m)!=fingerprint(self.game,true,&self.map)){self.status="Есть другая раскладка; старый прогресс сохранён / Another layout available; previous progress retained".into();}
  }
 }
 fn backup_blocked_settings(&self)->Result<(),String>{
  let Some(block)=self.load_block else{return Ok(());};let(src,name)=if block==LoadBlock::InvalidProfiles{(self.data.join(profiles::FILE),"profiles")}else{(self.data.join("settings.txt"),"settings")};
  let cap=if block==LoadBlock::InvalidProfiles{profiles::CAP}else{profiles::LEGACY_CAP};
  let raw=endinsy_pixel_souls::read_bounded(&src,cap).map_err(|e|format!("Не удалось сохранить резервную копию / Backup failed: {e}"))?;
  let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
  let path=self.data.join(format!("{name}-recovery-{stamp}.bak"));let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;f.write_all(&raw).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;
  if matches!(block,LoadBlock::MissingLog(_)){
   // An unresolved legacy map cannot be assigned a fingerprint. Keep its exact
   // snapshot so a later explicit log selection can still recover it.
   let pending=self.data.join("legacy-unresolved.txt");match fs::OpenOptions::new().write(true).create_new(true).open(&pending){
    Ok(mut f)=>{f.write_all(&raw).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{if endinsy_pixel_souls::read_bounded(&pending,profiles::LEGACY_CAP).map_err(|e|e.to_string())?!=raw{return Err("Conflicting unresolved legacy snapshot".into());}},Err(e)=>return Err(e.to_string())
   }
  }
  Ok(())
 }
 fn restore_missing_log(&mut self,folder:PathBuf)->Result<bool,String>{
  let Some(LoadBlock::MissingLog(seed))=self.load_block else{return Ok(false);};
  if let Ok(map)=unique_legacy_mapping(self.game,&folder,seed){
   let mut run=self.current_run();run.map=map;run.branches.retain(|id|run.map.arenas.iter().any(|a|a.branches.iter().any(|b|b.destination==*id)));
   let mut book=Book::default();let id=self.append_run(&mut book,run)?;book.select(id)?;self.require_layout_restart_for(&book.runs[&id].fingerprint(self.game))?;profiles::write(&self.data,self.game,&book,&self.prefs(folder.clone()))?;
   self.set_run(book.runs[&id].clone());self.folder=folder;self.book=book;self.load_block=None;self.detach();self.status="Сохранённый сид и прогресс восстановлены / Saved seed restored".into();
  }else{latest(self.game,&folder)?;self.folder=folder;self.status="Старого сида здесь нет или он неоднозначен; прогресс защищён / Saved seed unresolved; start new run or select exact log".into();}
  Ok(true)
 }
 fn legacy_pending_run(&self,map:&Mapping,folder:&Path)->Result<Option<Run>,String>{
  let text=endinsy_pixel_souls::read_bounded_text(&self.data.join("legacy-unresolved.txt"),profiles::LEGACY_CAP).map_err(|e|e.to_string())?;let v:Vec<_>=text.lines().collect();
  let (deaths,done,branches,last)=Self::legacy_progress(self.game,&v)?;
  if v[0]!="1"{return Err("Invalid unresolved legacy snapshot".into());}let seed=v[1].parse::<u32>().map_err(|_|"Invalid legacy seed")?;
  if seed!=map.seed{return Ok(None);}let exact=unique_legacy_mapping(self.game,folder,seed)?;if fingerprint(self.game,true,&exact)!=fingerprint(self.game,true,map){return Ok(None);}
  let mut run=Run::blank(true,map.clone(),deaths);run.done=done;run.branches=branches;run.last=last;
  if !run.done.iter().all(|id|run.map.arenas.iter().any(|a|a.destination==*id))||!run.branches.iter().all(|id|run.map.arenas.iter().any(|a|a.branches.iter().any(|b|b.destination==*id))){return Err("Legacy IDs do not match exact mapping".into());}Ok(Some(run))
 }
 fn commit_profile(&mut self,mut book:Book,id:u64,folder:PathBuf,restart:bool)->Result<(),String>{
  let previous=fingerprint(self.game,self.mode,&self.map);let run=book.runs.get(&id).ok_or("Unknown history entry")?.clone();let changed_layout=previous!=run.fingerprint(self.game);let changed_profile=self.book.active!=id||changed_layout||self.load_block.is_some();
  book.select(id)?;if restart{book.fresh.insert(id);}
  if changed_layout||self.layout_guard_invalid{self.require_layout_restart_for(&run.fingerprint(self.game))?;}
  profiles::write(&self.data,self.game,&book,&self.prefs(folder.clone()))?;
  // Snapshot+index were committed together before changing visible or detector state.
  let armed=self.auto;
  self.book=book;self.folder=folder;self.load_block=None;
  if changed_profile||restart{
   self.detach();self.set_run(run);self.await_fresh=self.book.fresh.contains(&id);
   if restart&&armed{
    self.auto=true;self.waiting=true;self.status="Ожидаем нового персонажа / Waiting for fresh run".into();
   }else if restart{self.status="Новый забег; предыдущий сохранён / New run; previous saved".into();}
   else{self.status="Профиль выбран; включите автосчёт для текущей игры / Profile selected; enable auto for matching game".into();}
  }
  Ok(())
 }
 fn select_mapping(&mut self,mode:bool,map:Mapping,folder:PathBuf,restore_legacy:bool)->Result<(),String>{
  let mut book=self.snapshot_book()?;let fp=fingerprint(self.game,mode,&map);
  let mut recovered=None;if restore_legacy&&mode&&book.pending_legacy{if let Some(run)=self.legacy_pending_run(&map,&folder)?{let id=self.append_run(&mut book,run)?;book.pending_legacy=false;recovered=Some(id);}}
  let id=if let Some(id)=recovered.or_else(||book.latest_fingerprint(self.game,&fp)){id}else{self.append_run(&mut book,Run::blank(mode,map,0))?};
  self.commit_profile(book,id,folder,false)
 }
 fn switch_mode(&mut self,mode:bool)->Result<(),String>{
  if mode==self.mode{return self.save();}
  let book=self.snapshot_book()?;
  if mode&&book.last_random!=0{return self.commit_profile(book.clone(),book.last_random,self.folder.clone(),false);}
  if !mode&&book.last_vanilla!=0{return self.commit_profile(book.clone(),book.last_vanilla,self.folder.clone(),false);}
  let map=if mode{latest(self.game,&self.folder)?.0}else{vanilla_for(self.game)};
  self.select_mapping(mode,map,self.folder.clone(),false)
 }
 fn new_run(&mut self)->Result<(),String>{
  let map=if self.mode{latest(self.game,&self.folder)?.0}else{vanilla_for(self.game)};
  let blocked=self.load_block;let mut book=if blocked.is_some(){self.backup_blocked_settings()?;Book{pending_legacy:matches!(blocked,Some(LoadBlock::MissingLog(_))),..Book::default()}}else{self.snapshot_book()?};
  let same=blocked.is_none()&&fingerprint(self.game,self.mode,&self.map)==fingerprint(self.game,self.mode,&map);let deaths=if same{if self.death_counter.enabled(){self.deaths}else{self.deaths.saturating_add(1).min(999999)}}else{0};
  let old_base=self.timer_context().0;
  let scope=book.scope();let fp=fingerprint(self.game,self.mode,&map);
  let id=self.append_run(&mut book,Run::blank(self.mode,map,deaths))?;if let Some(scope)=scope{book.assign(id,scope)?;}
  // Stage the previous-attempt reference before resetting persisted boss progress.
  // Invalid/missing old timers stage an explicit empty reference; genuine write
  // failures stop before reset, leaving the old profile and timer intact.
  let new_base=(self.mode||scope.is_some()).then(||format!("{}-{}{}",id,fp,if self.mode{""}else{"-g2"}));
  if let (Some(base),Some(timer))=(new_base.as_deref(),self.timer.as_mut()){timer.link_previous(old_base.as_deref(),base)?;}
  if let Err(e)=self.commit_profile(book,id,self.folder.clone(),true){
   if let (Some(base),Some(timer))=(new_base.as_deref(),self.timer.as_mut()){if let Err(cleanup)=timer.abort_previous(base){return Err(format!("{e}; previous reference cleanup: {cleanup}"));}}
   return Err(e);
  }
  if let (Some(base),Some(timer))=(new_base.as_deref(),self.timer.as_mut()){timer.commit_previous(base);}
  Ok(())
 }
 fn invalidate_character(&mut self){self.death_counter.reset();self.character_auto=false;self.closing_save=None;self.auto_probe=None;self.auto_current=None;self.character_error.clear();self.character_confirmed=false;self.character_ready=false;self.character_token=None;self.character_probe=None;}
 fn character_action(&mut self,cmd:&str,value:&str)->Result<(),String>{
  let (game,value)=value.split_once(':').ok_or("Game scope is required")?;if game!=self.game.key(){return Err("Game tab changed; reopen character profiles".into())}
  if self.mode{return Err("Character profiles are available in ordinary mode only".into());}
  let mut book=self.snapshot_book()?;
  let id=match cmd{
   "character/create"=>{let (cycle,name)=value.split_once('\t').ok_or("Expected cycle and character name")?;let cycle:u32=cycle.parse().map_err(|_|"Invalid cycle")?;if cycle>999{return Err("Invalid cycle".into())}let char_id=book.new_character(name.trim().into())?;let id=self.append_run(&mut book,Run::blank(false,vanilla_for(self.game),0))?;book.assign(id,CharacterScope{id:char_id,cycle})?;id},
   "character/select"=>{let (id,cycle)=value.split_once('\t').ok_or("Expected character ID and cycle")?;let scope=CharacterScope{id:id.parse().map_err(|_|"Invalid character")?,cycle:cycle.parse().map_err(|_|"Invalid cycle")?};if !book.characters.contains_key(&scope.id)||scope.cycle>999{return Err("Unknown character or invalid cycle".into())}if let Some(id)=book.latest_scope(scope){id}else{let id=self.append_run(&mut book,Run::blank(false,vanilla_for(self.game),0))?;book.assign(id,scope)?;id}},
   "character/legacy"=>{if !value.is_empty(){return Err("Unexpected parameter".into())}book.latest_legacy().ok_or("No legacy progress")?},
   "character/import-legacy"=>{if !value.is_empty(){return Err("Unexpected parameter".into())}let scope=book.scope().ok_or("Select character and cycle first")?;if book.imports.contains(&scope){return Err("Legacy progress already imported into this scope".into())}let legacy=book.latest_legacy().ok_or("No legacy progress")?;let active=book.runs.get(&book.active).ok_or("No active run")?;if !active.done.is_empty()||active.deaths!=0{return Err("Target scope must be empty".into())}
    // Copy, never bind or alter the original unbound history. New run ID also resets UI transitions.
    let id={let run=book.runs[&legacy].clone();self.append_run(&mut book,run)?};book.assign(id,scope)?;book.imports.insert(scope);id},
   "character/confirm"=>{if !value.is_empty(){return Err("Unexpected parameter".into())}if !self.auto||!self.character_ready||self.character_token.is_none(){return Err("Wait for a stable loaded character before confirming".into());}self.character_auto=false;self.auto_probe=None;self.auto_current=None;self.character_error.clear();self.character_confirmed=true;self.previous=None;self.probe=None;self.pending.clear();self.waiting=false;self.status="Character manually confirmed; tracking this loaded session".into();return Ok(())},
   _=>return Err("Unknown character action".into())
  };
  self.commit_profile(book,id,self.folder.clone(),false)
 }
 fn character_scope_json(&self,scope:Option<CharacterScope>)->String{match scope{Some(s)=>format!("{{\"id\":{},\"name\":{},\"cycle\":{}}}",json(&s.id.to_string()),json(self.book.characters.get(&s.id).map(String::as_str).unwrap_or("")),s.cycle),None=>"null".into()}}
 fn character_view(&self)->String{let scope=self.book.scope();let list=self.book.characters.iter().map(|(id,name)|{let cycles:BTreeSet<_>=self.book.scopes.values().filter(|s|s.id==*id).map(|s|s.cycle).collect();format!("{{\"id\":{},\"name\":{},\"cycles\":[{}]}}",json(&id.to_string()),json(name),cycles.iter().map(u32::to_string).collect::<Vec<_>>().join(","))}).collect::<Vec<_>>().join(",");
  format!("\"characterProfiles\":[{}],\"characterScope\":{},\"characterConfirmed\":{},\"characterWorldReady\":{},\"characterIdentity\":{},\"legacyAvailable\":{},\"legacyImported\":{},\"characterError\":{}",list,self.character_scope_json(scope),!self.mode&&self.character_confirmed,!self.mode&&self.character_ready,json(if !self.mode&&self.character_confirmed{if self.character_auto{"auto"}else{"manual"}}else{"unknown"}),self.book.latest_legacy().is_some(),scope.is_some_and(|s|self.book.imports.contains(&s)),json(if !self.character_error.is_empty(){&self.character_error}else if !self.mode&&self.auto&&!self.character_ready{"Waiting for a coherent loaded character; automatic identity unverified"}else{""}))
 }
 // Select only an actual stable automatic slot observation. The save payload
 // digest prevents restoring a different/recreated character into old deaths.
 // While the same verified loaded session is continuously observed, normal
 // autosave changes are adopted. On any gap or unrecognized changed digest
 // automatic restoration fails closed rather than guessing.
 fn automatic_scope(&mut self,obs:Observation,now:&BTreeMap<u32,bool>,token:(u64,u64))->Result<bool,String>{
  if self.mode||!obs.valid()||obs.entries.len()!=(if self.game==Game::Ds1{11}else{12})||obs.cycle>999{return Err("Automatic character identity unavailable".into());}
  // A fresh-run marker protects its own verified character scope, not
  // unrelated loaded characters. If the current scope is unbound or identity
  // still matches it, retain the conservative all-zero requirement.
  let same_fresh_scope=self.book.scope().is_none_or(|scope|self.book.bindings.get(&scope.id).is_none_or(|binding|binding.same_slot(&obs.binding)&&scope.cycle==obs.cycle));
  if self.await_fresh&&same_fresh_scope&&self.map.arenas.iter().any(|a|now.get(&a.flag)!=Some(&false)){self.status="Waiting for a fresh loaded character".into();return Ok(false);}
  let current=self.auto_current.clone();
  if self.character_auto&&self.character_confirmed&&self.character_token==Some(token)&&current.as_ref().is_some_and(|old|old.binding.same_slot(&obs.binding)&&old.binding.generation==obs.binding.generation&&old.cycle==obs.cycle&&(self.game==Game::Ds1||old.name==obs.name))&&!self.regressed(now){
   if current.as_ref().is_some_and(|old|old.binding.digest!=obs.binding.digest){
    if !current.as_ref().is_some_and(|old|old.only_active_changed(&obs)){return Err("Other save slots changed; automatic identity paused".into());}
    let scope=self.book.scope().ok_or("Automatic character profile missing")?;
    let old=self.book.bindings.insert(scope.id,obs.binding.clone()).ok_or("Automatic identity binding missing")?;
    if let Err(e)=self.save(){self.book.bindings.insert(scope.id,old);self.note_storage_gap();return Err(e);}
   }
   self.auto_current=Some(obs);self.character_error.clear();return Ok(true)
  }
  // Different loaded state, including switching characters with reused object
  // addresses: do not compare its flags with the old scope.
  // The only changed-digest cycle transition we may recognize automatically
  // is a continuous verified observation of the *same* slot/account/generation
  // advancing exactly one NG cycle without an observed title/load gap.
  let continuous_next=self.character_auto&&self.character_token.is_some_and(|t|t.0==token.0)&&current.as_ref().is_some_and(|old|old.binding.same_slot(&obs.binding)&&old.binding.generation==obs.binding.generation&&old.cycle.checked_add(1)==Some(obs.cycle)&&(self.game==Game::Ds1||old.name==obs.name));
  if self.character_auto&&!continuous_next{self.invalidate_character();self.previous=None;self.probe=None;self.pending.clear();self.active.clear();}
  if self.auto_probe.as_ref()!=Some(&(obs.clone(),now.clone())){self.auto_probe=Some((obs,now.clone()));self.character_ready=false;self.character_confirmed=false;self.waiting=true;self.active.clear();self.status="Verifying save slot and NG cycle".into();return Ok(false);}
  let mut book=self.snapshot_book()?;
  let existing=book.bindings.iter().find(|(_,b)|b.same_slot(&obs.binding)).map(|(&id,b)|(id,b.clone()));
  let char_id=if let Some((id,old))=existing{
   if (self.game==Game::Ds3&&book.characters.get(&id)!=Some(&obs.name))||old.generation!=obs.binding.generation||(!continuous_next&&old.digest!=obs.binding.digest){return Err("Save changed outside a verified session; character generation is ambiguous. Select profile manually.".into());}if continuous_next{if !current.as_ref().is_some_and(|old|old.only_active_changed(&obs)){return Err("Unrelated save slots changed during NG transition".into())}book.bindings.insert(id,obs.binding.clone());}id
  }else{
   // Fresh automatically identified character. Never attach old unbound
   // manual deaths or marks to this identity without explicit user choice.
   let id=book.new_character(if profiles::valid_name(&obs.name){obs.name.clone()}else{format!("Slot {}",obs.binding.slot+1)})?;
   book.bindings.insert(id,obs.binding.clone());id
  };
  let scope=CharacterScope{id:char_id,cycle:obs.cycle};
  let wins:BTreeSet<_>=vanilla_for(self.game).arenas.iter().filter(|a|now.get(&a.flag)==Some(&true)).map(|a|a.destination).collect();
  let id=if let Some(id)=if book.scope()==Some(scope){Some(book.active)}else{book.latest_scope(scope)}{
   if book.fresh.contains(&id)&&vanilla_for(self.game).arenas.iter().any(|a|now.get(&a.flag)!=Some(&false)){return Err("Waiting for a fresh loaded character; previous flags not imported".into())}
   let r=book.runs.get_mut(&id).ok_or("Character history missing")?;
   if !r.done.is_subset(&wins){return Err("Saved victories differ from this loaded save; automatic reconciliation paused".into());}
   r.done.extend(wins);id
  }else{
   let mut run=Run::blank(false,vanilla_for(self.game),0);run.done=wins;let id=self.append_run(&mut book,run)?;book.assign(id,scope)?;id
  };
  book.fresh.remove(&id);
  // Profile selection is persisted atomically with scope and baseline.
  // Preserve the same open read-only game handle only for this verified switch.
  #[cfg(all(windows,target_pointer_width="64"))]let reader=self.reader.take();
  let result=self.commit_profile(book,id,self.folder.clone(),false);
  #[cfg(all(windows,target_pointer_width="64"))]{self.reader=reader;}
  result?;
  let run=self.book.runs[&id].clone();self.set_run(run);
  self.auto=true;self.waiting=false;self.await_fresh=false;self.character_auto=true;self.character_confirmed=true;self.character_ready=true;self.character_token=Some(token);self.auto_current=Some(obs);self.auto_probe=None;self.character_error.clear();self.previous=Some(now.clone());self.probe=None;self.pending.clear();self.active.clear();self.status="Character and NG cycle selected automatically".into();
  // Baseline reconciliation is not a newly observed victory and must not
  // produce a victory animation or change last defeated boss.
  Ok(false)
 }
 // One short closing window begins only after a verified loaded session
 // transitions to title in the same process. No flag sample is accepted there.
 // The Windows caller independently requires the exact prior active slot in
 // the game save manager and matching occupied profile summary.
 fn begin_closing(&mut self){let prior=self.auto_current.clone();let id=self.book.scope().map(|s|s.id);self.connection_lost("Game returned to title; waiting for final save");if let (Some(prior),Some(id))=(prior,id){self.closing_save=Some(ClosingSave{prior,id,started:Instant::now(),probe:None});}}
 fn close_save_sample(&mut self,sample:Option<Observation>)->Result<bool,String>{
  let Some(mut close)=self.closing_save.take()else{return Ok(false)};
  if close.started.elapsed()>Duration::from_millis(1800){return Ok(false);}
  // A read can be temporarily unavailable while the game writes the final
  // save. Keep the bounded title window, but require two new consecutive
  // valid snapshots after every gap. A mismatched actual slot still aborts.
  let Some(sample)=sample else{close.probe=None;self.closing_save=Some(close);return Ok(false);};
  if !sample.valid()||!close.prior.only_active_changed(&sample)||sample.name!=close.prior.name||sample.cycle!=close.prior.cycle||self.book.scope().map(|s|s.id)!=Some(close.id){return Ok(false);}
  // If the last loaded digest is unchanged, the final save may not yet have
  // finished; keep watching only within the bounded closing window.
  if sample.binding.digest==close.prior.binding.digest{close.probe=None;self.closing_save=Some(close);return Ok(false);}
  if close.probe.as_ref()!=Some(&sample){close.probe=Some(sample);self.closing_save=Some(close);return Ok(false);}
  let old=self.book.bindings.insert(close.id,sample.binding.clone()).ok_or("Closing identity binding missing")?;
  if let Err(e)=self.save(){self.book.bindings.insert(close.id,old);close.probe=None;self.closing_save=Some(close);return Err(e);}
  self.status="Final save recorded; waiting for loaded character".into();Ok(true)
 }
 #[cfg(all(windows,target_pointer_width="64"))]
 fn poll_closing(&mut self)->bool{
  if self.character_auto&&self.character_confirmed{self.begin_closing();}
  let Some(close)=self.closing_save.clone()else{return false;};
  let title_ok=self.reader.as_ref().is_some_and(|r|r.title_slot_matches(close.prior.binding.slot,close.prior.binding.generation,&close.prior.name));
  // A failed native title-slot guard is not a transient file read. End
  // the window rather than carrying a previous slot across a menu switch.
  if !title_ok{self.closing_save=None;return true}
  let read=if self.game==Game::Ds1{crate::identity::dsr_observation}else{crate::identity::ds3_observation};
  let sample=read(close.prior.binding.slot,close.prior.binding.generation,close.prior.cycle,close.prior.name.clone(),None,true);
  if let Err(e)=self.close_save_sample(sample){self.status=e;}true
 }
 // A loaded-session token is only a runtime boundary indicator, never a
 // persistent character identifier. The user must confirm after every boundary.
 fn character_gate(&mut self,token:Option<(u64,u64)>,now:&BTreeMap<u32,bool>)->bool{
  if self.mode{
   // Randomizer progress is bound to the selected seed, but native flag
   // transitions still require a continuously loaded world. A title screen,
   // load gap or new runtime slot may contain another character's flags.
   let Some(token)=token else{self.connection_lost("Waiting for a coherent loaded randomizer world");self.character_token=None;return false;};
   if self.character_token!=Some(token){self.connection_lost("Randomizer world changed; verify pending flags");self.character_token=Some(token);}
   return true
  }
  let Some(token)=token else{self.connection_lost("Character identity unavailable; automatic tracking paused");return false;};
  if self.character_token!=Some(token)||self.regressed(now){self.connection_lost("Character or world changed; select and confirm the loaded character");self.character_token=Some(token);}
  if self.character_confirmed&&self.character_ready{return true;}
  if self.character_probe.as_ref()==Some(now){self.character_ready=true;self.status="Loaded world ready; choose and confirm character / NG cycle".into();}
  else{self.character_probe=Some(now.clone());self.character_ready=false;self.status="Verifying loaded world".into();}
  self.active.clear();false
 }
 fn checkpoint(&mut self){if self.undo.len()>=100{self.undo.remove(0);}self.undo.push((self.done.clone(),self.branches.clone(),self.last));}
 // The old-process barrier belongs to the layout, not to the toggle state.
 fn load_layout_guard(&mut self){
  match layout_guard::read(&self.data,self.game){
   Ok(guard)=>{self.blocked_pid=guard.as_ref().map(|g|g.pid);self.layout_guard=guard;self.layout_guard_invalid=false;},
   Err(e)=>{self.layout_guard_invalid=true;self.status=format!("Ошибка защиты раскладки / Layout guard unreadable: {e}");}
  }
 }
 fn remember_running_layout_process(&mut self,pid:u32,creation:Option<u64>,fingerprint:&str)->Result<(),String>{
  let guard=layout_guard::Guard{pid,creation,fingerprint:fingerprint.to_owned()};
  layout_guard::write(&self.data,self.game,&guard)?;
  self.blocked_pid=Some(pid);self.layout_guard=Some(guard);self.layout_guard_invalid=false;Ok(())
 }
 fn require_layout_restart_for(&mut self,target:&str)->Result<(),String>{
  #[cfg(all(windows,target_pointer_width="64"))]let pid=crate::windows::find_game_for(self.game==Game::Ds3);
  #[cfg(not(all(windows,target_pointer_width="64")))]let pid:Option<u32>=None;
  if let Some(pid)=pid{
   #[cfg(all(windows,target_pointer_width="64"))]let creation=crate::windows::process_creation_for(pid,self.game==Game::Ds3);
   #[cfg(not(all(windows,target_pointer_width="64")))]let creation:Option<u64>=None;
   self.remember_running_layout_process(pid,creation,target)?;
  }else if self.layout_guard_invalid{return Err("Layout guard unreadable: open game, reselect layout, then restart game".into())}
  Ok(())
 }
 fn layout_allows_process(&mut self,pid:u32,creation:Option<u64>)->Result<bool,String>{
  if self.layout_guard_invalid{return Err("Layout guard unreadable: reselect layout while game runs, then restart game".into())}
  let blocked=if let Some(g)=self.layout_guard.as_ref(){g.blocks(pid,creation)}else{self.blocked_pid==Some(pid)};
  if blocked{return Ok(false)}
  if self.layout_guard.is_some()||self.blocked_pid.is_some(){layout_guard::clear(&self.data)?;self.layout_guard=None;self.blocked_pid=None;}
  Ok(true)
 }
 fn detach(&mut self){self.timer_world=None;self.invalidate_character();self.auto=false;self.waiting=false;self.seed_changed=false;self.await_fresh=false;self.next_attach=Instant::now();self.probe=None;self.previous=None;self.pending.clear();self.active.clear();#[cfg(all(windows,target_pointer_width="64"))]{self.reader=None;}}
 fn card_marked(&self,id:u32)->Result<bool,String>{
  let arena=self.map.arenas.iter().find(|a|a.destination==id||a.branches.iter().any(|b|b.destination==id)).ok_or("Unknown arena")?;
  Ok(if self.game==Game::Ds3||arena.destination==id{self.done.contains(&arena.destination)}else{self.branches.contains(&id)})
 }
 fn mark(&mut self,id:u32,toggle:bool)->Result<(),String>{
  let arena=self.map.arenas.iter().find(|a|a.destination==id||a.branches.iter().any(|b|b.destination==id)).ok_or("Unknown arena")?;let dest=arena.destination;let branch=id!=dest;let alternative_ids:Vec<u32>=arena.branches.iter().map(|b|b.destination).collect();
  // Repeating an already completed manual victory is a no-op, not another undo step.
  if !toggle&&(if self.game==Game::Ds3||!branch{self.done.contains(&dest)}else{self.branches.contains(&id)}){self.selected=0;return Ok(());}
  let snapshot=(self.done.clone(),self.branches.clone(),self.last,self.selected,self.pending.clone(),self.undo.clone());
  self.checkpoint();if self.game==Game::Ds3{if toggle&&self.done.contains(&dest){self.done.remove(&dest);}else{self.done.insert(dest);}self.branches.clear();}else if branch {if toggle&&self.branches.contains(&id){self.branches.remove(&id);}else{self.branches.retain(|old|!alternative_ids.contains(old));self.branches.insert(id);self.done.insert(dest);}}else if toggle&&self.done.contains(&dest){self.done.remove(&dest);if dest==1510800{self.branches.clear();}}else{self.done.insert(dest);}
  self.pending.remove(&dest);let marked=if self.game==Game::Ds3{self.done.contains(&dest)}else if branch{self.branches.contains(&id)}else{self.done.contains(&dest)};if marked{self.last=if self.game==Game::Ds3{dest}else{id};}else if self.last==id||self.last==dest{self.last=0;}if !self.done.contains(&self.last)&&!self.branches.contains(&self.last){self.last=0;}self.selected=0;if let Err(e)=self.save(){(self.done,self.branches,self.last,self.selected,self.pending,self.undo)=snapshot;return Err(e);}Ok(())
 }
 // The last coherent in-game sample is retained across process exits; never
 // treat missing memory as a win or present a stale active battle.
 fn connection_lost(&mut self,status:&str){self.death_counter.reset();self.timer_world=None;if !self.mode&&self.character_token.is_some(){self.invalidate_character();self.previous=None;self.pending.clear();}self.active.clear();self.waiting=true;self.probe=None;self.status=status.into();}
 fn regressed(&self,now:&BTreeMap<u32,bool>)->bool{
  self.previous.as_ref().is_some_and(|old|self.map.arenas.iter().any(|a|old.get(&a.flag)==Some(&true)&&now.get(&a.flag)!=Some(&true)))
 }
 // The completed Anor Londo arena has exactly one final phase. The installed
 // event 11510001 sets 11510902 after entity 1510801 dies, or 11510903
 // after entity 1510811 dies, then sets the common arena completion flag 12.
 // Resolve the entity via the current seed map, never via a boss name.
 fn apply_ds1_final_phase(&mut self,now:&BTreeMap<u32,bool>)->bool{
  if self.game!=Game::Ds1 || !self.mode || !self.done.contains(&1510800) || now.get(&12)!=Some(&true){return false;}
  let id=match (now.get(&11510902),now.get(&11510903)){(Some(true),Some(false))=>1510801,(Some(false),Some(true))=>1510811,_=>return false};
  if self.branches.len()==1&&self.branches.contains(&id){return false;}
  if self.map.arenas.iter().any(|a|a.destination==1510800&&a.branches.iter().any(|p|p.destination==id)){
   // Resolving the portrait is part of the same arena victory, including a
   // delayed final flag. Do not push another undo checkpoint.
   self.branches.clear();self.branches.insert(id);
   if matches!(self.last,1510800|1510801|1510811){self.last=id;}
   // Preserve the revealed final branch in any earlier checkpoint that
   // already includes the arena, including after a later unrelated win.
   for (done,branches,last) in &mut self.undo{if done.contains(&1510800){branches.clear();branches.insert(id);if matches!(*last,1510800|1510801|1510811){*last=id;}}}
   return true;
  }
  false
 }
 fn sync_ds1_final_phase(&mut self,now:&BTreeMap<u32,bool>)->Result<(),String>{
  let snapshot=(self.branches.clone(),self.last,self.undo.clone());
  if self.apply_ds1_final_phase(now){if let Err(e)=self.save(){(self.branches,self.last,self.undo)=snapshot;return Err(e);}}
  Ok(())
 }
 fn note_storage_gap(&mut self){
  let base=self.timer_context().0;
  if let Some(t)=self.timer.as_mut(){t.storage_gap(base.as_deref());}
  self.timer_world=None;
 }
 fn accept_sample(&mut self,now:BTreeMap<u32,bool>,gauges:Vec<u32>)->bool{
  if self.seed_changed||self.load_block.is_some(){return false;}
  if self.await_fresh&&self.map.arenas.iter().any(|a|now.get(&a.flag)!=Some(&false)){self.connection_lost("Ожидаем нового персонажа; прежние флаги не засчитываются / Waiting for fresh run");return false;}
  if self.previous.is_none()&&self.book.active!=0&&self.map.arenas.iter().any(|a|self.done.contains(&a.destination)&&now.get(&a.flag)!=Some(&true)){self.connection_lost("Прогресс сохранённого профиля отличается от игры / Waiting for matching saved character");return false;}
  if self.regressed(&now){self.connection_lost("Ожидаем прежнего персонажа; прогресс игры отличается / Waiting for previous character");return false;}
  let reconnect=self.waiting;
  // Do not immediately use the first read from a new/loading process.
  if reconnect&&self.probe.as_ref()!=Some(&now){self.active.clear();self.probe=Some(now);self.status="Проверяем состояние игры / Verifying game state".into();return false;}
  if reconnect&&self.mode {
   match latest(self.game,&self.folder){
    Ok((m,_)) if fingerprint(self.game,true,&m)==fingerprint(self.game,true,&self.map)=>{},
    Ok((m,_))=>{self.active.clear();self.probe=None;self.seed_changed=true;self.waiting=true;#[cfg(all(windows,target_pointer_width="64"))]{self.reader=None;if let Err(e)=self.require_layout_restart_for(&fingerprint(self.game,true,&m)){self.status=format!("Ошибка защиты раскладки / Layout guard save error: {e}");return false;}}#[cfg(not(all(windows,target_pointer_width="64")))]let _=m;self.status="Сид или раскладка изменились; выберите лог или новый забег / Seed changed or layout changed; select log or new run".into();return false;},
    Err(_)=>{self.active.clear();self.status="Ожидаем лог текущего сида / Waiting for current seed log".into();return false;}
   }
  }
  if self.await_fresh&&self.book.fresh.contains(&self.book.active){
   let mut book=self.book.clone();book.fresh.remove(&book.active);
   if let Err(e)=profiles::write(&self.data,self.game,&book,&self.prefs(self.folder.clone())){self.note_storage_gap();self.status=format!("Ошибка сохранения нового забега / Fresh run save error: {e}");return false;}
   self.book=book;
  }
  self.waiting=false;self.await_fresh=false;self.probe=None;
  self.active=gauges.into_iter().map(|id|if self.game==Game::Ds3&&!self.mode{ds3::ARENAS.iter().find(|x|x.2==Some(id)).map(|x|x.0).unwrap_or(id)}else{id}).filter(|id|self.map.arenas.iter().any(|a|(a.destination==*id||a.branches.iter().any(|b|b.destination==*id))&&now.get(&a.flag)==Some(&false))).collect();
  let Some(old)=self.previous.clone()else{if self.sync_ds1_final_phase(&now).is_err(){self.note_storage_gap();self.status="Ошибка сохранения / Save error".into();return false;}self.previous=Some(now.clone());self.status=if !self.active.is_empty(){"Сейчас в бою / In battle".into()}else{"Флаги читаются; прежние победы можно импортировать / Flags ready; import previous wins".into()};return true;};
  let changes:Vec<_>=self.map.arenas.iter().filter(|a|old.get(&a.flag)==Some(&false)&&now.get(&a.flag)==Some(&true)).map(|a|a.destination).collect();
  // A changed flag while disconnected is not an observed kill. Keep it
  // pending, even for an otherwise validated flag; don't invent a victory.
  for id in changes{if self.done.contains(&id){continue;}if !reconnect{if self.mark(id,false).is_err(){self.note_storage_gap();self.status="Ошибка сохранения / Save error".into();return false;}}else{self.pending.insert(id);}}
  if (reconnect||[12,11510902,11510903].iter().any(|f|old.get(f)!=now.get(f)))&&self.sync_ds1_final_phase(&now).is_err(){self.note_storage_gap();self.status="Ошибка сохранения / Save error".into();return false;}
  self.previous=Some(now);
  self.status=if !self.active.is_empty(){"Сейчас в бою / In battle".into()}else if self.pending.is_empty(){if reconnect{"Автосчёт переподключён / Reconnected".into()}else{"Флаги игры активны / Game flags active".into()}}else{"Проверка новых флагов: подтвердите отмеченные арены / Confirm candidate victories".into()};
  true
 }
 fn death_sample_key(&self,token:(u64,u64),total:u32)->Option<(String,u32)>{
  // Use only the same loaded-world and profile safeguards as the timer.
  if !self.death_counter.enabled()||!self.timer_live()||self.book.active==0||(!self.mode&&self.book.scope().is_none()){return None}
  Some((format!("{}-{:x}-{:x}",self.book.active,token.0,token.1),total))
 }
 fn observe_deaths(&mut self,sample:Option<(String,u32)>){
  let checkpoint=self.death_counter.clone();let before=self.deaths;
  let delta=self.death_counter.observe(sample);
  if delta==0{return}
  self.deaths=self.deaths.saturating_add(delta).min(999999);
  if self.deaths!=before{if self.save().is_err(){self.deaths=before;self.death_counter=checkpoint;self.note_storage_gap();self.status="Ошибка сохранения смертей / Death counter save error".into();}}
 }
 fn poll(&mut self){let mut death_sample=None;self.poll_inner(&mut death_sample);self.observe_deaths(death_sample);self.sync_wide();}
 fn poll_inner(&mut self,_death_sample:&mut Option<(String,u32)>){let _timer_previous=self.timer_world.take();if !self.auto||self.seed_changed||self.load_block.is_some(){return;}#[cfg(all(windows,target_pointer_width="64"))]{
  if self.reader.as_ref().is_some_and(|r|!r.is_running()){self.reader=None;self.connection_lost("Игра закрыта; жду перезапуска / Waiting for game restart");self.next_attach=Instant::now();}
  if self.reader.is_none(){
   if Instant::now()<self.next_attach{return;}
   self.next_attach=Instant::now()+Duration::from_secs(2);
   if let Some(pid)=crate::windows::find_game_for(self.game==Game::Ds3){let creation=crate::windows::process_creation_for(pid,self.game==Game::Ds3);match self.layout_allows_process(pid,creation){Ok(true)=>{},Ok(false)=>{self.connection_lost("Ждём перезапуска игры с новой раскладкой / Waiting for game restart with new layout");return;},Err(e)=>{self.connection_lost(&format!("Ошибка защиты раскладки / Layout guard error: {e}"));return;}}match crate::windows::UiReader::open_for(pid,self.game==Game::Ds3,self.mode){Ok(r)=>{self.reader=Some(r);self.waiting=true;self.probe=None;},Err(e)=>{self.next_attach=Instant::now()+Duration::from_secs(if e.contains("version")||e.contains("hash"){15}else{2});self.connection_lost(&format!("Ожидание подключения / Waiting to connect: {e}"));return;}}}
   else{self.connection_lost("Ожидание игры / Waiting for game");return;}
  }
  let token_before=self.reader.as_ref().and_then(|r|r.character_world_token());
  let raw_before=self.reader.as_ref().and_then(|r|r.raw_character());
  let slot_verified=self.reader.as_ref().is_some_and(|r|r.automatic_slot_verified());
  if !self.mode&&slot_verified{
   if token_before.is_none(){if self.poll_closing(){return;}}
   else{self.closing_save=None;}
  }
  let Some(now)=self.reader.as_ref().and_then(|r|r.sample())else{
   if self.reader.as_ref().is_some_and(|r|!r.is_running()){self.reader=None;self.next_attach=Instant::now();}
   self.connection_lost("Ожидание персонажа / Waiting for character");return;
  };
  let gauges=self.reader.as_ref().and_then(|r|r.active_gauges()).unwrap_or_default();
  let token_after=self.reader.as_ref().and_then(|r|r.character_world_token());
  let raw_after=self.reader.as_ref().and_then(|r|r.raw_character());
  let coherent_token=if token_before==token_after&&raw_before==raw_after{token_after}else{None};
  // Timer uses the same loaded-world observation as this flag sample. A world
  // transition is not evidence for a timed split, even in randomizer mode.
  let timer_world=coherent_token.filter(|token|_timer_previous.is_none_or(|prior|prior==*token));
  let slot_token=coherent_token.map(|(a,p)|if let Some((slot,generation,cycle,_))=&raw_after{(a,p^(u64::from(*slot)<<56)^(u64::from(*cycle)<<40)^u64::from(*generation))}else{(a,p)});
  let death_total=if self.death_counter.enabled(){
   coherent_token.and_then(|token|self.reader.as_ref().and_then(|r|{
    let total=r.death_total(token)?;
    if r.raw_character()!=raw_after{return None}
    Some(total)
   }))
  }else{None};
  if !self.mode&&slot_verified&&coherent_token.is_none()&&self.poll_closing(){return;}
  if !self.mode&&slot_verified&&(!self.character_confirmed||self.character_auto)&&(self.character_error.is_empty()||self.character_token!=slot_token){
   let result=if let (Some(token),Some((slot,generation,cycle,name)))=(slot_token,raw_after){
    let observe=if self.game==Game::Ds1{crate::identity::dsr_observation}else{crate::identity::ds3_observation};
    if let Some(obs)=observe(slot,generation,cycle,name,self.auto_current.as_ref().or_else(||self.auto_probe.as_ref().map(|p|&p.0)),false){self.automatic_scope(obs,&now,token)}else{Err("Save identity unavailable; automatic tracking paused".into())}
   }else{Err("Waiting for a coherent loaded slot".into())};
   match result{Ok(true)=>{if self.accept_sample(now,gauges){self.timer_world=timer_world;*_death_sample=slot_token.zip(death_total).and_then(|(token,total)|self.death_sample_key(token,total));}return;},Ok(false)=>return,Err(e)=>{
    self.connection_lost(&e);
    // Keep the explicit fallback reason and allow a stable manual confirmation.
    // A changed token will retry automatic recognition rather than inheriting it.
    self.character_token=slot_token;self.character_probe=Some(now.clone());self.character_error=e;
    return;
   }}
  }
  if !self.character_gate(slot_token,&now){return;}
  if self.accept_sample(now,gauges){self.timer_world=timer_world;*_death_sample=slot_token.zip(death_total).and_then(|(token,total)|self.death_sample_key(token,total));}
 }#[cfg(not(all(windows,target_pointer_width="64")))]{self.detach();self.status="Windows only".into();}}
 fn act(&mut self,cmd:&str,value:&str)->Result<(),String>{
 if self.load_block.is_some()&&!matches!(cmd,"browse"|"folder"|"new"|"stop"|"show-deaths"|"dlc"|"lang"){
  return Err("Исходное сохранение защищено: восстановите старый лог или начните новый забег / Saved progress protected".into());
 }
 if cmd.starts_with("character/"){return self.character_action(cmd,value);}
 let rollback=matches!(cmd,"select"|"undo"|"death"|"plus"|"minus"|"death-reset"|"show-deaths"|"dlc"|"lang").then(||(self.deaths,self.show_deaths,self.show_dlc,self.lang,self.selected,self.last,self.done.clone(),self.branches.clone(),self.undo.clone()));
 match cmd{
 "browse"=>{#[cfg(all(windows,target_pointer_width="64"))]{if let Some(folder)=crate::windows::browse_folder(){return self.act("folder",&folder);}return Ok(());}#[cfg(not(all(windows,target_pointer_width="64")))]{return Err("Use the full path on this platform".into());}},
 "folder"=>{let folder=PathBuf::from(value);if self.restore_missing_log(folder.clone())?{return Ok(());}if matches!(self.load_block,Some(LoadBlock::InvalidSettings|LoadBlock::InvalidProfiles)){latest(self.game,&folder)?;self.folder=folder;self.mode=true;self.status="Папка нового сида выбрана; исходный файл защищён до нового забега / New run required".into();return Ok(());}let(map,_)=latest(self.game,&folder)?;return self.select_mapping(true,map,folder,true);},
 "mode"=>{let mode=match value{"random"=>true,"vanilla"=>false,_=>return Err("Invalid mode".into())};return self.switch_mode(mode);},
 "new"=>return self.new_run(),
 "profile"=>{let raw=if let Some((game,id))=value.split_once(':'){if game!=self.game.key(){return Err("Game tab changed; reopen history".into());}id}else{value};let id=raw.parse::<u64>().map_err(|_|"Invalid history entry")?;let book=self.snapshot_book()?;return self.commit_profile(book,id,self.folder.clone(),false);},
 "select"=>{let id=value.parse::<u32>().map_err(|_|"Invalid ID")?;if id!=0&&!self.map.arenas.iter().any(|a|a.destination==id||a.branches.iter().any(|p|p.destination==id)){return Err("Invalid arena".into());}self.selected=id;},
 "toggle"=>{let (raw,desired)=match value.split_once(':'){Some((raw,"0"))=>(raw,Some(false)),Some((raw,"1"))=>(raw,Some(true)),Some(_)=>return Err("Invalid desired mark".into()),None=>(value,None)};
  let id=raw.parse::<u32>().map_err(|_|"Invalid ID")?;
  if let Some(desired)=desired{if self.card_marked(id)?==desired{return Ok(());}self.mark(id,!desired)?;}else{self.mark(id,true)?;}
  if id==1510800{if let Some(sample)=self.previous.clone(){self.sync_ds1_final_phase(&sample)?;}}return Ok(());},
 "win"=>{let id=if value.is_empty(){self.selected}else{value.parse::<u32>().map_err(|_|"Invalid ID")?};return self.mark(id,false);},
 "undo"=>{if let Some((a,b,c))=self.undo.pop(){self.done=a;self.branches=b;self.last=c;self.selected=0;}},
 "death-mode"=>{let enabled=match value{"0"=>false,"1"=>true,_=>return Err("Invalid death mode".into())};return self.death_counter.set_enabled(&self.data.join("death-mode.txt"),profiles::atomic_write,enabled);},
 "death"=>{let n=value.parse::<u32>().map_err(|_|"Invalid deaths")?;if n>999999{return Err("Invalid deaths".into());}self.deaths=n;},
 "plus"=>self.deaths=(self.deaths+1).min(999999),"minus"=>self.deaths=self.deaths.saturating_sub(1),"death-reset"=>self.deaths=0,
 "show-deaths"=>self.show_deaths=match value{"0"=>false,"1"=>true,_=>return Err("Invalid show-deaths value".into())},"dlc"=>self.show_dlc=match value{"0"=>false,"1"=>true,_=>return Err("Invalid DLC value".into())},"lang"=>self.lang=match value{"ru"=>false,"en"=>true,_=>return Err("Invalid language".into())},
 "auto"=>{let enabled=match value{"0"=>false,"1"=>true,_=>return Err("Invalid auto value".into())};if enabled==self.auto{return Ok(());}self.save()?;let fresh=self.await_fresh;self.detach();self.await_fresh=fresh;if enabled{self.auto=true;self.waiting=true;self.status="Ожидание игры / Waiting for game".into();}else{self.status="Ручной режим / Manual mode".into();}return Ok(());},
 "import"=>{if !self.mode&&!self.character_confirmed{return Err("Confirm the loaded character first".into())}if self.waiting{return Err("Waiting for a fresh game sample".into());}let sample=self.previous.as_ref().ok_or("No recent flags")?.clone();let ids:Vec<_>=self.map.arenas.iter().filter(|a|sample.get(&a.flag)==Some(&true)).map(|a|a.destination).collect();let snapshot=(self.done.clone(),self.branches.clone(),self.last,self.pending.clone(),self.undo.clone());self.checkpoint();self.done.extend(ids);self.pending.clear();self.apply_ds1_final_phase(&sample);
  if let Err(e)=self.save(){(self.done,self.branches,self.last,self.pending,self.undo)=snapshot;return Err(e);}return Ok(());},
 "stop"=>{self.save()?;self.stop=true;return Ok(());},_=>return Err("Unknown action".into())};
 let result=self.save();
 if result.is_ok()&&matches!(cmd,"death"|"plus"|"minus"|"death-reset"){self.death_counter.reset();}
 if result.is_err(){if let Some((deaths,show_deaths,show_dlc,lang,selected,last,done,branches,undo))=rollback{self.deaths=deaths;self.show_deaths=show_deaths;self.show_dlc=show_dlc;self.lang=lang;self.selected=selected;self.last=last;self.done=done;self.branches=branches;self.undo=undo;}}
 result}
 // The ordinary category ends at the final base-game arena, not optional
 // encounters; randomizer completion remains every destination in its mapping.
 fn timer_context(&self)->(Option<String>,String,BTreeSet<u32>){
  let fp=fingerprint(self.game,self.mode,&self.map);
  let suffix=if self.mode{""}else{"-g2"};
  let scope=if self.load_block.is_none()&&self.book.active!=0&&(self.mode||self.book.scope().is_some()){Some(format!("{}-{}{}",self.book.active,fp,suffix))}else{None};
  let category=format!("{}-{}{}",fp,self.book.scope().map(|x|x.cycle).unwrap_or(0),suffix);
  let final_arena=match self.game{Game::Ds1=>1800800,Game::Ds3=>4100800};
  let goals=self.map.arenas.iter().filter(|a|self.mode||a.destination==final_arena).map(|a|a.destination).collect::<BTreeSet<_>>();
  (scope,category,goals)
 }
 fn timer_options(&self)->crate::run_timer::GoalOptions{
  let allowed=self.map.arenas.iter().map(|a|a.destination).collect::<BTreeSet<_>>();
  let final_id=match self.game{Game::Ds1=>1800800,Game::Ds3=>4100800};
  let final_goals=allowed.iter().copied().filter(|id|*id==final_id).collect();
  let mut presets=BTreeMap::from([("all".into(),allowed.clone())]);if !self.mode{presets.insert("final".into(),final_goals);}
  crate::run_timer::GoalOptions{mode:if self.mode{"random"}else{"vanilla"}.into(),default:if self.mode{"all"}else{"final"}.into(),allowed,presets}
 }
 fn timer_goal_json(&self,plan:&crate::run_timer::GoalPlan,options:&crate::run_timer::GoalOptions)->String{
  let ids=|set:&BTreeSet<u32>|set.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
  let presets=options.presets.iter().map(|(kind,g)|format!("{{\"kind\":{},\"count\":{}}}",json(kind),g.len())).collect::<Vec<_>>().join(",");
  // Goal selection exposes canonical destinations, never randomizer sources or phase IDs.
  let items=options.allowed.iter().map(|id|{let(_,ru,en)=names_for(self.game,*id,false);format!("{{\"id\":{id},\"ru\":{},\"en\":{}}}",json(ru),json(en))}).collect::<Vec<_>>().join(",");
  format!("{{\"scope\":{},\"profile\":{},\"game\":{},\"kind\":{},\"goals\":[{}],\"locked\":{},\"pendingKind\":{},\"pendingGoals\":[{}],\"presets\":[{presets}],\"items\":[{items}]}}",json(plan.scope.as_deref().unwrap_or("")),json(&self.book.active.to_string()),json(self.game.key()),json(&plan.kind),ids(&plan.goals),plan.locked,json(&plan.pending_kind),ids(&plan.pending_goals))
 }
 fn timer_goals_view(&mut self)->Result<String,String>{
  let (base,category,_)=self.timer_context();let options=self.timer_options();
  let plan=self.timer.as_mut().ok_or("Timer unavailable")?.goal_plan(base.as_deref(),&category,&options)?;
  Ok(self.timer_goal_json(&plan,&options))
 }
 fn timer_goals_action(&mut self,expected:&str,kind:&str,custom:&BTreeSet<u32>)->Result<String,String>{
  let (base,category,_)=self.timer_context();let options=self.timer_options();
  if self.load_block.is_some(){return Err("Saved progress protected".into())}
  let plan=self.timer.as_mut().ok_or("Timer unavailable")?.configure_goal(expected,base.as_deref(),&category,&options,kind,custom)?;
  if !plan.locked{self.timer_sync(false);}
  Ok(self.timer_goal_json(&plan,&options))
 }
 fn timer_observe(&mut self,live:bool,automatic:bool,now:Instant){
  if self.timer.is_none(){return}
  let (scope,category,_)=self.timer_context();let options=self.timer_options();
  let untracked=live&&self.previous.as_ref().is_some_and(|sample|self.map.arenas.iter().any(|a|sample.get(&a.flag)==Some(&true)&&!self.done.contains(&a.destination)));
  let timer=self.timer.as_mut().unwrap();
  // Only coherent loaded-world observations may carry automatic split credit.
  match timer.goal_plan(scope.as_deref(),&category,&options){
   Ok(plan)=>timer.observe(plan.scope.as_deref(),&plan.category,&self.done,&plan.goals,live,automatic&&live,now),
   Err(_)=>return,
  }
  if untracked{timer.disqualify();}
 }
 fn timer_live(&self)->bool{
  self.auto&&!self.waiting&&!self.seed_changed&&!self.await_fresh&&self.load_block.is_none()&&(self.mode||self.character_confirmed)&&self.timer_world.is_some()
   && self.previous.as_ref().is_some_and(|sample|self.map.arenas.iter().all(|a|sample.contains_key(&a.flag)))
 }
 fn timer_sync(&mut self,automatic:bool){
  self.timer_observe(self.timer_live(),automatic,Instant::now());
 }
 fn timer_view(&self)->String{
  let Some(t)=&self.timer else{return "{\"scope\":\"\",\"status\":\"waiting\",\"elapsed\":0,\"splits\":[]}".into()};
  let names=|id|self.map.arenas.iter().find(|a|a.destination==id).map(|a|{let(_,ru,en)=names_for(self.game,if self.mode{a.destination}else{a.first.source},false);if self.mode{(format!("Арена: {ru}"),format!("Arena: {en}"))}else{(ru.to_string(),en.to_string())}}).unwrap_or_else(||(id.to_string(),id.to_string()));
  let mut result=t.view(|id|{let (ru,en)=names(id);if self.lang{en}else{ru}},json);
  let split_names=t.split_ids().into_iter().map(|id|{let (ru,en)=names(id);format!("\"{id}\":{{\"ru\":{},\"en\":{}}}",json(&ru),json(&en))}).collect::<Vec<_>>().join(",");
  result.pop();format!("{result},\"profile\":{},\"game\":{},\"en\":{},\"arenaMode\":{},\"splitNames\":{{{split_names}}},\"goalKind\":{}}}",json(&self.book.active.to_string()),json(self.game.key()),self.lang,self.mode,json(t.goal_kind().unwrap_or("")))
 }
 fn history(&self)->String{let history=self.book.runs.iter().rev().map(|(id,r)|format!("{{\"id\":{},\"random\":{},\"seed\":{},\"fingerprint\":{},\"count\":{},\"deaths\":{},\"characterScope\":{}}}",json(&id.to_string()),r.mode,r.map.seed,json(&r.fingerprint(self.game)),r.done.len(),r.deaths,self.character_scope_json(self.book.scopes.get(id).copied()))).collect::<Vec<_>>().join(",");format!("{{\"active\":{},\"lastRandom\":{},\"pendingLegacy\":{},\"runs\":[{}]}}",json(&self.book.active.to_string()),json(&self.book.last_random.to_string()),self.book.pending_legacy,history)}
 fn view(&self)->String{let mut cards=Vec::new();for a in &self.map.arenas{if self.load_block.is_some()||(!self.show_dlc&&dlc_for(self.game,a.destination)){continue;}for (p,branch) in std::iter::once((&a.first,false)).chain(a.branches.iter().map(|p|(p,true))){let (icon,ru,en)=names_for(self.game,p.source,self.mode);cards.push((icon,format!("{{\"id\":{},\"arena\":{},\"icon\":{},\"ru\":{},\"en\":{},\"done\":{},\"branch\":{},\"pending\":{},\"dlc\":{},\"source\":{}}}",p.destination,a.destination,icon,json(ru),json(en),if self.game==Game::Ds3{self.done.contains(&a.destination)}else if branch{self.branches.contains(&p.destination)}else{self.done.contains(&a.destination)},branch,self.pending.contains(&a.destination),dlc_for(self.game,a.destination),p.source)));}}
 cards.sort_by_key(|x|x.0);let total=self.map.arenas.iter().filter(|a|self.show_dlc||!dlc_for(self.game,a.destination)).count();let count=self.map.arenas.iter().filter(|a|(self.show_dlc||!dlc_for(self.game,a.destination))&&self.done.contains(&a.destination)).count();
 format!("{{\"game\":\"{}\",\"timerOverlay\":{},\"seed\":{},\"random\":{},\"count\":{},\"total\":{},\"deaths\":{},\"deathAuto\":{},\"deathAutoReady\":{},\"showDeaths\":{},\"dlc\":{},\"en\":{},\"status\":{},\"auto\":{},\"readable\":{},\"selected\":{},\"active\":[{}],\"last\":{},\"folder\":{},\"profileId\":{},\"mappingFingerprint\":{},\"historySize\":{},\"wideHistory\":[{}],\"wideHistoryApproximate\":{},{},\"cards\":[{}]}}",self.game.key(),self.timer.as_ref().is_some_and(|t|t.widget_enabled()),self.map.seed,self.mode,count,total,self.deaths,self.death_counter.enabled(),self.death_counter.ready(),self.show_deaths,self.show_dlc,self.lang,json(&self.status),self.auto,self.previous.is_some()&&!self.waiting,self.selected,self.active.iter().map(u32::to_string).collect::<Vec<_>>().join(","),self.last,json(&self.folder.to_string_lossy()),json(&self.book.active.to_string()),json(&fingerprint(self.game,self.mode,&self.map)),self.book.runs.len(),self.wide_history.ids.iter().map(u32::to_string).collect::<Vec<_>>().join(","),self.wide_history.approximate,self.character_view(),cards.into_iter().map(|x|x.1).collect::<Vec<_>>().join(","))}
}
// Bound the entire response, not each individual write. TCP may accept only
// part of a response, so a per-write timeout alone can stall the state loop.
fn response_write(s:&mut TcpStream,mut bytes:&[u8],deadline:std::time::Instant)->std::io::Result<()>{
 while !bytes.is_empty(){
  let remaining=deadline.checked_duration_since(std::time::Instant::now()).filter(|d|!d.is_zero()).ok_or_else(||std::io::Error::new(std::io::ErrorKind::TimedOut,"Response deadline"))?;
  s.set_write_timeout(Some(remaining.max(Duration::from_millis(1))))?;
  match s.write(bytes){
   Ok(0)=>return Err(std::io::Error::new(std::io::ErrorKind::WriteZero,"Connection closed")),
   Ok(n)=>bytes=&bytes[n..],
   Err(e) if e.kind()==std::io::ErrorKind::Interrupted=>continue,
   Err(e)=>return Err(e),
  }
 }Ok(())
}
fn response(s:&mut TcpStream,code:&str,mime:&str,body:&[u8]){let cache=if mime=="image/png"&&code=="200 OK"{"private, max-age=86400, immutable"}else{"no-store"};let deadline=Instant::now()+Duration::from_millis(700);let head=format!("HTTP/1.1 {code}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: {cache}\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self'; style-src 'self'; script-src 'self'; frame-src http://127.0.0.1:17848; frame-ancestors 'none'\r\n\r\n",body.len());if response_write(s,head.as_bytes(),deadline).is_ok(){let _=response_write(s,body,deadline);}}
// Reject malformed/oversized assets before allocation; cap reads even if a file grows.
fn read_asset(path:&Path,cap:usize)->std::io::Result<Vec<u8>>{
 let m=fs::symlink_metadata(path)?;
 if !m.is_file()||m.file_type().is_symlink()||m.len()==0||m.len()>=cap as u64{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}
 let f=fs::File::open(path)?;let m=f.metadata()?;
 if !m.is_file()||m.len()==0||m.len()>=cap as u64{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}
 let mut bytes=Vec::with_capacity(m.len() as usize);f.take(cap as u64).read_to_end(&mut bytes)?;
 if bytes.is_empty()||bytes.len()>=cap{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}Ok(bytes)
}
fn web(s:&mut TcpStream,assets:&Path,name:&str,mime:&str,fallback:&[u8]){let bytes=assets.parent().and_then(|p|read_asset(&p.join("web").join(name),512*1024).ok());response(s,"200 OK",mime,bytes.as_deref().unwrap_or(fallback));}
fn deadline_read(s:&mut TcpStream,b:&mut [u8],deadline:Instant)->std::io::Result<usize>{
 let left=deadline.checked_duration_since(Instant::now()).filter(|d|!d.is_zero()).ok_or_else(||std::io::Error::new(std::io::ErrorKind::TimedOut,"Request deadline"))?;
 s.set_read_timeout(Some(left.min(Duration::from_millis(700))))?;s.read(b)
}
struct PreparedRequest{method:String,path:String,query:Option<String>,body:String}
fn prepare_request(s:&mut TcpStream)->Option<PreparedRequest>{
 // Accepted sockets may inherit the listener's nonblocking mode on Windows.
 // A valid browser connection may arrive before its HTTP request bytes.
 s.set_nonblocking(false).ok()?;
 s.set_read_timeout(Some(Duration::from_millis(700))).ok()?;s.set_write_timeout(Some(Duration::from_millis(700))).ok()?;
 let deadline=Instant::now()+Duration::from_secs(2);
 let mut buf=Vec::new();let mut b=[0u8;4096];let cut=loop{if buf.len()>16384{response(s,"400 Bad Request","text/plain",b"Header too large");return None;}let Ok(n)=deadline_read(s,&mut b,deadline)else{return None};if n==0{return None;}buf.extend_from_slice(&b[..n]);if let Some(i)=buf.windows(4).position(|w|w==b"\r\n\r\n"){if i+4>16384{response(s,"400 Bad Request","text/plain",b"Header too large");return None;}break i+4;}};
 let Ok(head)=std::str::from_utf8(&buf[..cut])else{return None};let mut lines=head.lines();let first=lines.next().unwrap_or("");let mut pieces=first.split_whitespace();let method=pieces.next().unwrap_or("").to_string();let uri=pieces.next().unwrap_or("");let (path,query)=uri.split_once('?').map_or((uri,None),|(p,q)|(p,Some(q)));let path=path.to_string();let query=query.map(str::to_owned);
 if !matches!(pieces.next(),Some("HTTP/1.1"|"HTTP/1.0"))||pieces.next().is_some()||!uri.starts_with('/'){response(s,"400 Bad Request","text/plain",b"Invalid request line");return None;}
 let mut headers=BTreeMap::new();for line in lines.filter(|x|!x.is_empty()){
  let Some((k,v))=line.split_once(':')else{response(s,"400 Bad Request","text/plain",b"Invalid header");return None;};
  if k.is_empty()||!k.bytes().all(|c|c.is_ascii_alphanumeric()||b"!#$%&'*+-.^_`|~".contains(&c))||headers.insert(k.to_ascii_lowercase(),v.trim().to_string()).is_some(){response(s,"400 Bad Request","text/plain",b"Invalid or duplicate header");return None;}
 }
 if headers.get("host").map(String::as_str)!=Some(HOST){response(s,"403 Forbidden","text/plain",b"Invalid Host");return None;}
 if headers.get("sec-fetch-site").is_some_and(|x|x.eq_ignore_ascii_case("cross-site"))&&!(method=="GET"&&matches!(path.as_str(),"/"|"/obs"|"/timer"|"/timer-obs")&&headers.get("sec-fetch-mode").is_some_and(|x|x=="navigate")&&headers.get("sec-fetch-dest").is_some_and(|x|x=="document")){response(s,"403 Forbidden","text/plain",b"Cross-site browser request");return None;}
 let n=match headers.get("content-length").map(|x|x.parse::<usize>()).transpose(){Ok(n)=>n.unwrap_or(0),Err(_)=>{response(s,"400 Bad Request","text/plain",b"Invalid length");return None;}};if n>8192||headers.contains_key("transfer-encoding")||(method!="POST"&&n!=0){response(s,"400 Bad Request","text/plain",b"Invalid length");return None;}
 if method=="POST"&&path=="/action/shutdown-all"&&headers.get("origin").map(String::as_str)!=Some("http://127.0.0.1:17847"){response(s,"403 Forbidden","text/plain",b"Local UI origin required");return None;}
 if method=="POST" {if headers.get("x-endinsy-local").map(String::as_str)!=Some("1")||headers.get("origin").is_some_and(|o|o!=&format!("http://{HOST}")){response(s,"403 Forbidden","text/plain",b"Local UI only");return None;}
 while buf.len()<cut+n{let Ok(r)=deadline_read(s,&mut b,deadline)else{return None};if r==0{return None;}buf.extend_from_slice(&b[..r]);}
 }
 let body=match std::str::from_utf8(&buf[cut..cut+n]){Ok(s)=>s.to_owned(),Err(_)=>return None};
 Some(PreparedRequest{method,path,query,body})
}
#[cfg(test)]
fn handle(s:&mut TcpStream,states:&mut [State;2],current:&mut usize,assets:&Path){if let Some(request)=prepare_request(s){handle_prepared(s,states,current,assets,request,None);}}
struct PendingBrowse {stream:TcpStream,target:usize,profile:u64,mode:bool,mapping:String,folder:PathBuf,stale:bool,result:std::sync::mpsc::Receiver<Option<String>>}
// A local-only fixed peer protocol: no browser CORS, no PID termination,
// no arbitrary URL or user-supplied endpoint. A capability probe avoids
// sending a shutdown command to an unrelated application on the ER port.
fn peer_request(addr:std::net::SocketAddr,method:&str,path:&str)->Result<Option<(u16,String)>,String>{
 let mut stream=match TcpStream::connect_timeout(&addr,Duration::from_millis(500)){
  Ok(s)=>s,Err(e) if e.kind()==std::io::ErrorKind::ConnectionRefused=>return Ok(None),Err(e)=>return Err(e.to_string())};
 let deadline=Instant::now()+Duration::from_secs(3);
 let message=format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:17848\r\nOrigin: http://127.0.0.1:17848\r\nX-Endinsy-Local: 1\r\nContent-Type: text/plain\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
 response_write(&mut stream,message.as_bytes(),deadline).map_err(|e|e.to_string())?;
 let mut data=Vec::new();let mut chunk=[0u8;1024];
 loop{let n=deadline_read(&mut stream,&mut chunk,deadline).map_err(|e|e.to_string())?;if n==0{break}if data.len()+n>16384{return Err("ER response too large".into())}data.extend_from_slice(&chunk[..n]);}
 let raw=std::str::from_utf8(&data).map_err(|_|"Invalid ER response")?;
 let (head,body)=raw.split_once("\r\n\r\n").ok_or("Incomplete ER response")?;
 let mut lines=head.lines();let status=lines.next().and_then(|l|l.strip_prefix("HTTP/1.1 ")).and_then(|l|l.split_whitespace().next()).and_then(|n|n.parse::<u16>().ok()).ok_or("Invalid ER status")?;
 let lengths=lines.filter_map(|l|{let(k,v)=l.split_once(':')?;k.eq_ignore_ascii_case("Content-Length").then(||v.trim().parse::<usize>().ok())}).collect::<Vec<_>>();
 if lengths!=[Some(body.len())]{return Err("Incomplete ER response body".into())}
 Ok(Some((status,body.into())))
}
fn stop_er(addr:std::net::SocketAddr)->Result<&'static str,String>{
 match peer_request(addr,"GET","/live/shutdown-capability")?{
  None=>return Ok("offline"),
  Some((200,body)) if body=="EPS-ER-SHUTDOWN-V1"=>{},
  _=>return Err("ER did not identify its shutdown protocol; no stop request sent".into()),
 }
 match peer_request(addr,"POST","/live/shutdown-all")?{
  Some((200,body)) if body=="EPS-ER-SHUTDOWN-ACCEPTED"=>Ok("accepted"),
  Some((code,body))=>Err(format!("ER rejected shutdown ({code}): {body}")),
  None=>Err("ER stopped responding after identification; shutdown unconfirmed".into()),
 }
}
fn save_all_for_stop(states:&mut [State;2])->Result<(),String>{
 for st in states.iter_mut(){st.save().map_err(|e|format!("{} progress: {e}",st.game.key()))?;}
 for st in states.iter_mut(){if let Some(t)=st.timer.as_mut(){t.flush_checked().map_err(|e|format!("{} timer: {e}",st.game.key()))?;}}
 Ok(())
}
fn global_stop(states:&mut [State;2],peer:impl FnOnce()->Result<&'static str,String>)->Result<&'static str,String>{
 save_all_for_stop(states)?;
 let status=peer()?;
 for st in states{st.stop=true;}
 Ok(status)
}
fn handle_prepared(s:&mut TcpStream,states:&mut [State;2],current:&mut usize,assets:&Path,request:PreparedRequest,mut browse:Option<&mut Option<PendingBrowse>>){
 let PreparedRequest{method,path,query,body}=request;
 let language_path=ui_language::path(assets.parent().unwrap_or(assets));
 if let Ok(en)=ui_language::read(&language_path){for st in states.iter_mut(){st.lang=en;}}
 if method=="POST"{
 let Some(cmd)=path.strip_prefix("/action/")else{response(s,"404 Not Found","text/plain",b"Not found");return;};let value=body.as_str();
 if cmd=="shutdown-all"{
  if query.is_some()||!value.is_empty(){response(s,"400 Bad Request","text/plain",b"Invalid global shutdown command");return;}
  if browse.as_ref().is_some_and(|p|p.is_some()){response(s,"409 Conflict","text/plain",b"Close folder selection before shutting down");return;}
  match global_stop(states,||stop_er(([127,0,0,1],17848).into())){
   Ok(peer)=>response(s,"200 OK","application/json",format!("{{\"shutdown\":\"accepted\",\"er\":\"{peer}\"}}").as_bytes()),
   Err(e)=>response(s,"409 Conflict","text/plain; charset=utf-8",format!("Pixel Souls remains open; shutdown not confirmed: {e}").as_bytes())
  }return;
 }
 let (scope,profile)=match query.as_deref(){
  None=>(None,None),
  Some(q)=>{
   let (g,p)=q.split_once('&').map_or((q,None),|(g,p)|(g,Some(p)));
   let game=match g{"game=ds1"=>0,"game=ds3"=>1,_=>{response(s,"400 Bad Request","text/plain",b"Invalid game scope");return;}};
   let profile=match p{None=>None,Some(p)=>{let Some(raw)=p.strip_prefix("profile=")else{response(s,"400 Bad Request","text/plain",b"Invalid profile scope");return;};let Ok(id)=raw.parse::<u64>()else{response(s,"400 Bad Request","text/plain",b"Invalid profile scope");return;};if raw!=id.to_string(){response(s,"400 Bad Request","text/plain",b"Invalid profile scope");return;}Some(id)}};
   (Some(game),profile)
  }
 };

 if cmd=="game"{if scope.is_some(){response(s,"400 Bad Request","text/plain",b"Game selection is unscoped");return;}let next=match value{"ds1"=>0,"ds3"=>1,_=>{response(s,"400 Bad Request","text/plain",b"Invalid game");return;}};if next!=*current{select_game(current,next);let dir=assets.parent().unwrap().join("data");let _=profiles::atomic_write(&dir.join("active-game.txt"),value.as_bytes());}response(s,"200 OK","application/json",states[*current].view().as_bytes());return;}
 if cmd=="stop"{
  if !value.is_empty(){response(s,"400 Bad Request","text/plain",b"Invalid stop command");return;}
  match save_all_for_stop(states){Ok(())=>{for st in states.iter_mut(){st.stop=true;}response(s,"200 OK","application/json",states[*current].view().as_bytes());},Err(e)=>response(s,"409 Conflict","text/plain; charset=utf-8",e.as_bytes())}return;
 }
 let target=scope.unwrap_or(*current);
 if cmd=="lang"{
  if profile.is_some_and(|id|id!=states[target].book.active){response(s,"409 Conflict","text/plain",b"Profile changed; refresh the tab");return;}
  let en=match value{"ru"=>false,"en"=>true,_=>{response(s,"400 Bad Request","text/plain",b"Invalid language");return;}};
  match ui_language::write(&language_path,en){Ok(())=>{for st in states.iter_mut(){st.lang=en;}response(s,"200 OK","application/json",states[target].view().as_bytes())},Err(e)=>response(s,"500 Internal Server Error","text/plain",format!("Cannot save UI language: {e}").as_bytes())}return;
 }
 if cmd!="stop"&&profile.is_some_and(|id|id!=states[target].book.active){response(s,"409 Conflict","text/plain; charset=utf-8","Профиль изменился, обновите вкладку / Profile changed; refresh the tab".as_bytes());return;}
 // A native folder chooser can remain open for minutes; run it on a separate
 // STA thread. Only the main state thread applies the resulting selection.
 #[cfg(all(windows,target_pointer_width="64"))]
 if cmd=="browse"{if let Some(pending)=browse.as_deref_mut(){
  if !value.is_empty(){response(s,"400 Bad Request","text/plain",b"Invalid browse command");return;}
  if pending.is_some(){response(s,"409 Conflict","text/plain",b"Folder selection already open");return;}
  let stream=match s.try_clone(){Ok(x)=>x,Err(_)=>{response(s,"500 Internal Server Error","text/plain",b"Folder selection unavailable");return;}};
  let (tx,rx)=std::sync::mpsc::sync_channel(1);
  let launch=std::thread::Builder::new().name("eps-folder-picker".into()).spawn(move||{let _=tx.send(crate::windows::browse_folder());});
  if launch.is_err(){response(s,"500 Internal Server Error","text/plain",b"Folder selection unavailable");return;}
  let st=&states[target];
  *pending=Some(PendingBrowse{stream,target,profile:st.book.active,mode:st.mode,mapping:fingerprint(st.game,st.mode,&st.map),folder:st.folder.clone(),stale:false,result:rx});return;
 }}
 // A tab may outlive the server-wide selected game. Always apply and return the scoped state.
 // Stop remains a whole server operation, regardless of tab.
 if cmd=="timer-widget"{
  if scope.is_none()||profile.is_none(){response(s,"409 Conflict","text/plain",b"Timer needs explicit profile");return;}
  let enabled=match value{"0"=>false,"1"=>true,_=>{response(s,"400 Bad Request","text/plain",b"Invalid timer widget preference");return;}};
  let result=states[target].timer.as_mut().ok_or("Timer unavailable".to_string()).and_then(|t|t.set_widget_enabled(enabled));
  match result{Ok(())=>response(s,"200 OK","application/json",states[target].view().as_bytes()),Err(e)=>response(s,"409 Conflict","text/plain",e.as_bytes())}return;
 }
 if cmd=="timer-goals"{
  if scope.is_none()||profile.is_none(){response(s,"409 Conflict","text/plain",b"Timer needs explicit profile");return;}
  let parts=value.split('|').collect::<Vec<_>>();
  if parts.len()!=3||parts[0].len()>160||!matches!(parts[1],"all"|"final"|"custom"){response(s,"400 Bad Request","text/plain",b"Invalid timer goal command");return;}
  let mut custom=BTreeSet::new();
  if !parts[2].is_empty(){for raw in parts[2].split(','){
   let Ok(id)=raw.parse::<u32>()else{response(s,"400 Bad Request","text/plain",b"Invalid goal arena ID");return;};
   if raw!=id.to_string()||!custom.insert(id)||custom.len()>512{response(s,"400 Bad Request","text/plain",b"Invalid goal arena ID");return;}
  }}
  if (parts[1]=="custom")==custom.is_empty(){response(s,"400 Bad Request","text/plain",b"Invalid custom goal list");return;}
  let options=states[target].timer_options();
  if parts[1]!="custom"&&!options.presets.contains_key(parts[1]){response(s,"400 Bad Request","text/plain",b"Unsupported timer goal preset");return;}
  if !custom.is_subset(&options.allowed){response(s,"400 Bad Request","text/plain",b"Unknown goal arena ID");return;}
  match states[target].timer_goals_action(parts[0],parts[1],&custom){Ok(value)=>response(s,"200 OK","application/json",value.as_bytes()),Err(e)=>response(s,"409 Conflict","text/plain",e.as_bytes())}return;
 }
 if cmd=="timer-pause"{
  if scope.is_none()||profile.is_none(){response(s,"409 Conflict","text/plain",b"Timer needs explicit profile");return;}
  let Some((id,v))=value.rsplit_once(':')else{response(s,"400 Bad Request","text/plain",b"Invalid timer command");return;};
  let paused=match v{"0"=>false,"1"=>true,_=>{response(s,"400 Bad Request","text/plain",b"Invalid timer command");return;}};
  let result=states[target].timer.as_mut().ok_or("Timer unavailable".to_string()).and_then(|t|t.pause(id,paused));
  match result{Ok(())=>response(s,"200 OK","application/json",states[target].timer_view().as_bytes()),Err(e)=>response(s,"409 Conflict","text/plain",e.as_bytes())}return;
 }
 let old_done=states[target].done.clone();let old_profile=states[target].book.active;
 let outcome=states[target].act(cmd,value);
 if outcome.is_ok()&&(matches!(cmd,"folder"|"new"|"profile"|"mode")||cmd.starts_with("character/")){
  if let Some(pending)=browse.as_deref_mut().and_then(Option::as_mut){if pending.target==target{pending.stale=true;}}
 }
 if outcome.is_ok()&&(old_done!=states[target].done||old_profile!=states[target].book.active||cmd=="auto"||cmd=="stop"){states[target].timer_sync(false);}
 if outcome.is_ok(){states[target].sync_wide();}
 if outcome.is_ok()&&cmd=="stop"{states[*current].stop=true;}
 match outcome{Ok(())=>response(s,"200 OK","application/json",states[target].view().as_bytes()),Err(e)=>response(s,"400 Bad Request","text/plain; charset=utf-8",e.as_bytes())}return;
 }
 if method!="GET"{response(s,"405 Method Not Allowed","text/plain",b"GET or POST");return;}
 match path.as_str(){
 "/timer"|"/timer-obs"=>web(s,assets,"timer.html","text/html; charset=utf-8",include_bytes!("../web/timer.html")),
 "/timer.js"=>web(s,assets,"timer.js","application/javascript; charset=utf-8",include_bytes!("../web/timer.js")),
 "/timer.css"=>web(s,assets,"timer.css","text/css; charset=utf-8",include_bytes!("../web/timer.css")),
 "/timer-goals/ds1"|"/timer-goals/ds3"=>{let target=if path.ends_with("ds1"){0}else{1};match states[target].timer_goals_view(){Ok(value)=>response(s,"200 OK","application/json",value.as_bytes()),Err(e)=>response(s,"409 Conflict","text/plain",e.as_bytes())}},
 "/timer-state/ds1"=>response(s,"200 OK","application/json",states[0].timer_view().as_bytes()),
 "/timer-state/ds3"=>response(s,"200 OK","application/json",states[1].timer_view().as_bytes()),
 "/"|"/obs"=>web(s,assets,"index.html","text/html; charset=utf-8",include_bytes!("../web/index.html")),"/app.js"=>web(s,assets,"app.js","application/javascript; charset=utf-8",include_bytes!("../web/app.js")),"/style.css"=>web(s,assets,"style.css","text/css",include_bytes!("../web/style.css")),"/state"=>response(s,"200 OK","application/json",states[*current].view().as_bytes()),"/state/ds1"=>response(s,"200 OK","application/json",states[0].view().as_bytes()),"/state/ds3"=>response(s,"200 OK","application/json",states[1].view().as_bytes()),"/history"=>response(s,"200 OK","application/json",states[*current].history().as_bytes()),"/history/ds1"=>response(s,"200 OK","application/json",states[0].history().as_bytes()),"/history/ds3"=>response(s,"200 OK","application/json",states[1].history().as_bytes()),_=>{
 let (prefix,dir,max)=if path.starts_with("/portraits3/"){("/portraits3/",assets.parent().unwrap().join("portraits3"),37)}else{("/portraits/",assets.to_path_buf(),28)};
 if let Some(id)=path.strip_prefix(prefix).and_then(|s|s.strip_suffix(".png")).and_then(|s|s.parse::<u8>().ok()).filter(|x|*x<=max){if let Ok(bytes)=read_asset(&dir.join(format!("{id}.png")),4*1024*1024){response(s,"200 OK","image/png",&bytes);return;}}response(s,"404 Not Found","text/plain",b"Not found");}}
}
// Choosing a browser tab only selects the displayed state. Both armed
// detectors remain attached to their own game and continue sampling.
fn select_game(current:&mut usize,next:usize){*current=next;}
fn browse_matches(pending:&PendingBrowse,st:&State)->bool{
 !pending.stale&&st.book.active==pending.profile&&st.mode==pending.mode&&fingerprint(st.game,st.mode,&st.map)==pending.mapping&&st.folder==pending.folder
}
fn finish_browse(pending:&mut Option<PendingBrowse>,states:&mut [State;2]){
 let result=match pending.as_ref().map(|p|p.result.try_recv()){
  Some(Ok(x))=>x,Some(Err(std::sync::mpsc::TryRecvError::Disconnected))=>None,_=>return,
 };
 let Some(mut pending)=pending.take()else{return};let st=&mut states[pending.target];
 if !browse_matches(&pending,st){
  response(&mut pending.stream,"409 Conflict","text/plain",b"Profile changed during folder selection");return;
 }
 if let Some(folder)=result{let old_done=st.done.clone();let old_profile=st.book.active;match st.act("folder",&folder){
  Ok(())=>{if old_done!=st.done||old_profile!=st.book.active{st.timer_sync(false);}st.sync_wide();response(&mut pending.stream,"200 OK","application/json",st.view().as_bytes());},
  Err(e)=>response(&mut pending.stream,"400 Bad Request","text/plain; charset=utf-8",e.as_bytes()),
 }}else{response(&mut pending.stream,"200 OK","application/json",st.view().as_bytes());}
}
pub fn serve(root:PathBuf)->Result<(),String>{
 use std::sync::{Arc,Mutex,mpsc,atomic::{AtomicBool,Ordering}};
 let listener=TcpListener::bind(("127.0.0.1",PORT)).map_err(|e|e.to_string())?;listener.set_nonblocking(true).map_err(|e|e.to_string())?;
 let mut states=[State::new(root.join("data")),State::for_game(Game::Ds3,root.join("data-ds3"))];for state in &mut states{state.load();state.sync_wide();state.timer=Some(crate::run_timer::Timer::new(state.data.join("timer"),profiles::atomic_write));state.timer_sync(false);}let mut current=if endinsy_pixel_souls::read_bounded_text(&root.join("data").join("active-game.txt"),64).ok().as_deref()==Some("ds3"){1}else{0};let locale=ui_language::path(&root);if let Err(e)=ui_language::seed(&locale,states[current].lang){eprintln!("UI language migration: {e}");}let lang=ui_language::read(&locale).unwrap_or(states[current].lang);for state in &mut states{state.lang=lang;}println!("Endinsy Pixel Souls Rust: http://{HOST}/");let mut last=Instant::now();
 // Parsing is bounded and independent of detector state. At most four
 // slow readers plus eight queued sockets and one pending accepted socket,
 // with eight parsed actions; workers wait for space rather than disconnect.
 // Never move game-memory handles or mutable progress to worker threads.
 let (accept_tx,accept_rx)=mpsc::sync_channel::<TcpStream>(8);let accept_rx=Arc::new(Mutex::new(accept_rx));
 let (ready_tx,ready_rx)=mpsc::sync_channel::<(TcpStream,PreparedRequest)>(8);
 let stop=Arc::new(AtomicBool::new(false));let mut workers=Vec::new();
 for _ in 0..4{let accept_rx=accept_rx.clone();let ready_tx=ready_tx.clone();let stop=stop.clone();workers.push(std::thread::spawn(move||{
  while !stop.load(Ordering::Relaxed){
   let received={accept_rx.lock().unwrap().recv_timeout(Duration::from_millis(100))};
   let mut stream=match received{Ok(s)=>s,Err(mpsc::RecvTimeoutError::Timeout)=>continue,Err(mpsc::RecvTimeoutError::Disconnected)=>break};
   if stop.load(Ordering::Relaxed){break;}
   if let Some(request)=prepare_request(&mut stream){if ready_tx.send((stream,request)).is_err(){break;}}
  }
 }));}drop(ready_tx);
 let mut browse:Option<PendingBrowse>=None;let mut error=None;
 // Backpressure: keep one admitted socket when the bounded parse queue is full.
 // Stop accepting until it can be queued; the listener backlog absorbs bursts.
 let mut pending_accept:Option<TcpStream>=None;
 while !states[current].stop{
  if last.elapsed()>=Duration::from_millis(500){for st in &mut states{st.poll();st.timer_sync(true);}last=Instant::now();if let Some(p)=browse.as_mut(){if !browse_matches(p,&states[p.target]){p.stale=true;}}}
  finish_browse(&mut browse,&mut states);
  let mut worked=false;
  for _ in 0..4{
   let stream=if let Some(stream)=pending_accept.take(){stream}else{match listener.accept(){
    Ok((s,_))=>{worked=true;s},
    Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>break,
    Err(e)=>{error=Some(e.to_string());break;}
   }};
   match accept_tx.try_send(stream){
    Ok(())=>worked=true,
    Err(mpsc::TrySendError::Full(stream))=>{pending_accept=Some(stream);break;},
    Err(mpsc::TrySendError::Disconnected(_))=>{error=Some("HTTP parser stopped".into());break;}
   }
  }
  if error.is_some(){break}
  if let Ok((mut stream,request))=ready_rx.try_recv(){worked=true;handle_prepared(&mut stream,&mut states,&mut current,&root.join("portraits"),request,Some(&mut browse));}
  if !worked{std::thread::sleep(Duration::from_millis(10));}
 }
 stop.store(true,Ordering::Relaxed);drop(accept_tx);drop(ready_rx);drop(browse);
 for worker in workers{let _=worker.join();}
 for st in &mut states{if let Some(t)=&mut st.timer{t.flush();}}
 if let Some(e)=error{Err(e)}else{Ok(())}
}
#[cfg(test)]mod browse_worker_tests{
 use super::*;
 fn check(stale:bool,aba:bool){
  let root=std::env::temp_dir().join(format!("eps-browse-test-{}-{}-{stale}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let mut states=[State::new(root.join("data")),State::for_game(Game::Ds3,root.join("data-ds3"))];
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();let mut client=TcpStream::connect(addr).unwrap();let (stream,_)=listener.accept().unwrap();
  let (tx,rx)=std::sync::mpsc::sync_channel(1);let mut pending=Some(PendingBrowse{stream,target:0,profile:states[0].book.active,mode:states[0].mode,mapping:fingerprint(states[0].game,states[0].mode,&states[0].map),folder:states[0].folder.clone(),stale:false,result:rx});
  finish_browse(&mut pending,&mut states);assert!(pending.is_some());
  if stale{states[0].folder=PathBuf::from("new-folder");}if aba{pending.as_mut().unwrap().stale=true;}
  tx.send(if stale||aba{Some("never-load-stale".into())}else{None}).unwrap();finish_browse(&mut pending,&mut states);assert!(pending.is_none());
  let mut text=String::new();client.read_to_string(&mut text).unwrap();
  if stale||aba{assert!(text.starts_with("HTTP/1.1 409"));if stale{assert_eq!(states[0].folder,PathBuf::from("new-folder"));}}else{assert!(text.starts_with("HTTP/1.1 200"));}
 }
 #[test]fn cancelled_folder_picker_leaves_state_unchanged(){check(false,false)}
 #[test]fn delayed_folder_picker_cannot_overwrite_changed_profile(){check(true,false)}
 #[test]fn delayed_folder_picker_rejects_aba_navigation(){check(false,true)}
}
#[cfg(test)]mod tests{use super::*;#[test]fn vanilla_count(){assert_eq!(vanilla().arenas.len(),26);assert_eq!(vanilla().arenas.iter().filter(|a|!dlc(a.destination)).count(),22);}
#[test]fn names_mapped(){for a in vanilla().arenas{assert_ne!(names(a.destination).0,26);}}#[test]fn escaped_json(){assert_eq!(json("a\"b\nc"),"\"a\\\"b\\nc\"");}}

#[cfg(test)]mod reconnect_tests{
 use super::*;
 // Cross-compiled tests must not resolve the build host's absolute source paths.
 const FIXTURE_OLD:&str="synthetic_log_610000001_1.txt";
 pub(super) const FIXTURE_NEW:&str="synthetic_log_610000002_1.txt";
 pub(super) struct LogFixtures(pub(super) PathBuf);
 impl LogFixtures{
  pub(super) fn new()->Self{
   let root=std::env::temp_dir().join(format!("eps-ds-log-fixtures-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
   fs::create_dir(&root).unwrap();
   let dir=Self(root);
   for (name,log,seconds) in [(FIXTURE_OLD,include_str!("../research/fixtures/synthetic_log_610000001_1.txt"),10),(FIXTURE_NEW,include_str!("../research/fixtures/synthetic_log_610000002_1.txt"),20)]{
    let path=dir.0.join(name);
    fs::write(&path,log).unwrap();
    // Distinct deterministic mtimes: the saved-seed test must actually select
    // older content rather than accidentally pass on identical mtimes.
    fs::File::options().write(true).open(path).unwrap().set_modified(std::time::UNIX_EPOCH+Duration::from_secs(1_700_000_000+seconds)).unwrap();
   }
   dir
  }
 }
 impl Drop for LogFixtures{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
 fn sample(won:&[u32])->BTreeMap<u32,bool>{placements::ARENAS.iter().map(|&(_,f,_)|(f,won.contains(&f))).collect()}
 #[test]fn disconnect_preserves_progress_and_reconnects(){
  let mut s=State::new(std::env::temp_dir().join("endinsy-reconnect-test"));s.auto=true;s.done.insert(1810800);s.deaths=7;s.previous=Some(sample(&[16]));s.active=vec![1010700];
  s.connection_lost("exit");assert!(s.auto&&s.waiting&&s.active.is_empty());assert_eq!(s.done.len(),1);assert_eq!(s.deaths,7);assert!(s.act("import","").is_err());
  s.accept_sample(sample(&[16]),vec![]);assert!(s.waiting);s.accept_sample(sample(&[16]),vec![1010700]);assert!(!s.waiting&&s.auto);assert_eq!(s.active,vec![1010700]);assert_eq!(s.done.len(),1);assert_eq!(s.deaths,7);
 }
 #[test]fn loading_or_other_character_cannot_rebase(){
  let mut s=State::new(std::env::temp_dir());s.auto=true;s.previous=Some(sample(&[16]));s.connection_lost("exit");
  for _ in 0..4{s.accept_sample(sample(&[]),vec![1810800]);assert!(s.waiting&&s.active.is_empty());}
  assert_eq!(s.previous.as_ref().unwrap().get(&16),Some(&true));
  s.accept_sample(sample(&[16]),vec![]);s.accept_sample(sample(&[16]),vec![]);assert!(s.auto&&!s.waiting);
 }
 #[test]fn unknown_gap_victory_is_pending_not_counted(){
  let mut s=State::new(std::env::temp_dir());s.auto=true;s.previous=Some(sample(&[]));s.connection_lost("exit");
  s.accept_sample(sample(&[16]),vec![]);s.accept_sample(sample(&[16]),vec![]);assert!(s.pending.contains(&1810800));assert!(s.done.is_empty());
 }

 #[test]fn changed_seed_never_reuses_old_run(){
  let logs=LogFixtures::new();let mut s=State::new(logs.0.join("data"));s.auto=true;s.mode=true;s.map.seed=42;s.folder=logs.0.clone();
  s.done.insert(1810800);s.previous=Some(sample(&[16]));s.connection_lost("exit");
  s.accept_sample(sample(&[16]),vec![]);s.accept_sample(sample(&[16]),vec![]);
  assert!(s.auto&&s.seed_changed&&s.waiting&&s.status.contains("Seed changed"));assert!(s.done.contains(&1810800));assert_eq!(s.map.seed,42);
 }
 #[test]fn completed_boss_after_reconnect_is_still_counted_once(){
  let data=std::env::temp_dir().join(format!("endinsy-reconnect-live-{}",std::process::id()));
  let mut s=State::new(data.clone());s.auto=true;s.previous=Some(sample(&[]));s.connection_lost("exit");
  s.accept_sample(sample(&[]),vec![]);s.accept_sample(sample(&[]),vec![1810800]);
  s.accept_sample(sample(&[16]),vec![]);s.accept_sample(sample(&[16]),vec![]);
  assert!(s.done.contains(&1810800));assert_eq!(s.done.len(),1);assert!(s.pending.is_empty());assert!(s.active.is_empty());
  let _=std::fs::remove_file(data.join("settings.txt"));let _=std::fs::remove_dir(data);
 }
 #[test]fn manual_stop_clears_armed_state(){
  let mut s=State::new(std::env::temp_dir());s.auto=true;s.previous=Some(sample(&[16]));s.connection_lost("exit");s.detach();assert!(!s.auto&&!s.waiting&&s.previous.is_none()&&s.probe.is_none());
 }
}

#[cfg(test)] mod multigame_tests{
use super::*;
#[test] fn ds3_vanilla_25_and_random_29(){
 let m=vanilla_for(Game::Ds3);assert_eq!(m.arenas.len(),25);
 let random=ds3_mapping(include_str!("../research/ds3-fixtures/620000005.txt"),620000005).unwrap();
 assert_eq!(random.arenas.len(),25);
 assert_eq!(random.arenas.iter().map(|x|1+x.branches.len()).sum::<usize>(),29);
 assert_eq!(random.arenas.iter().filter(|x|!x.branches.is_empty()).count(),4);
 let mut s=State::for_game(Game::Ds3,std::env::temp_dir());s.map=random;s.mode=true;
 s.done.insert(13200850); // flag values are not destination entity IDs
 assert!(!s.map.arenas.iter().any(|a|s.done.contains(&a.destination)));
 s.done.clear();s.done.insert(3200851);
 let view=s.view();assert!(view.contains("\"count\":1,\"total\":25"));
 assert!(view.contains("\"id\":3200850,\"arena\":3200851"));
 let two=view.split("\"done\":true").count()-1;assert_eq!(two,2);
}
#[test]fn separate_game_state(){
 let mut a=State::new(std::env::temp_dir());let mut b=State::for_game(Game::Ds3,std::env::temp_dir());
 a.done.insert(1810800);a.deaths=8;b.done.insert(4000800);b.deaths=2;
 assert!(a.view().contains("\"game\":\"ds1\""));assert!(b.view().contains("\"game\":\"ds3\""));
 assert!(a.view().contains("\"total\":26"));assert!(b.view().contains("\"total\":25"));
 assert_eq!(a.deaths,8);assert_eq!(b.deaths,2);
}
}

#[cfg(test)]
mod new_run_auto_tests {
 use super::reconnect_tests::{LogFixtures,FIXTURE_NEW};
 use super::*;
 fn sample(won:&[u32])->BTreeMap<u32,bool>{placements::ARENAS.iter().map(|&(_,f,_)|(f,won.contains(&f))).collect()}
 #[test]fn new_run_retains_armed_autodetect_and_waits_for_clean_sample(){
  let data=std::env::temp_dir().join(format!("endinsy-new-run-auto-{}",std::process::id()));
  let mut s=State::new(data.clone());s.auto=true;s.done.insert(1810800);s.deaths=4;s.previous=Some(sample(&[16]));
  s.act("new","").unwrap();assert!(s.auto&&s.waiting&&s.await_fresh);assert_eq!(s.deaths,5);assert!(s.done.is_empty());
  s.accept_sample(sample(&[16]),vec![1810800]);assert!(s.await_fresh&&s.waiting&&s.active.is_empty()&&s.done.is_empty());
  s.accept_sample(sample(&[]),vec![]);s.accept_sample(sample(&[]),vec![1810800]);assert!(s.auto&&!s.waiting&&!s.await_fresh);assert_eq!(s.active,vec![1810800]);
  s.accept_sample(sample(&[16]),vec![]);assert!(s.done.contains(&1810800));assert_eq!(s.done.len(),1);
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
 #[test]fn new_run_keeps_manual_mode_if_disabled(){
  let data=std::env::temp_dir().join(format!("endinsy-new-run-manual-{}",std::process::id()));
  let mut s=State::new(data.clone());s.act("new","").unwrap();assert!(!s.auto&&!s.waiting&&s.await_fresh);
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
 #[test]fn changed_seed_stays_armed_until_new_run(){
  let data=std::env::temp_dir().join(format!("endinsy-new-seed-auto-{}",std::process::id()));
  let logs=LogFixtures::new();let mut s=State::new(data.clone());s.auto=true;s.mode=true;s.map=placements::parse(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004).unwrap();s.folder=logs.0.join(FIXTURE_NEW);
  s.previous=Some(sample(&[]));s.connection_lost("exit");s.accept_sample(sample(&[]),vec![]);s.accept_sample(sample(&[]),vec![]);
  assert!(s.auto&&s.seed_changed);s.act("new","").unwrap();assert!(s.auto&&s.waiting&&s.await_fresh&&!s.seed_changed);assert_eq!(s.map.seed,610000002);
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
 #[test]fn saved_seed_loads_exact_log_not_newest(){
  let data=std::env::temp_dir().join(format!("endinsy-saved-seed-{}",std::process::id()));
  let logs=LogFixtures::new();let mut s=State::new(data.clone());s.folder=logs.0.clone();assert_eq!(latest(Game::Ds1,&s.folder).unwrap().0.seed,610000002);s.map=mapping_for_seed(Game::Ds1,&s.folder,Some(610000001)).unwrap().0;s.mode=true;s.done.insert(1810800);s.deaths=3;s.save().unwrap();
  let mut a=State::new(data.clone());a.load();assert_eq!(a.map.seed,610000001);assert!(a.mode&&a.done.contains(&1810800));assert_eq!(a.deaths,3);
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
}

#[cfg(test)]
mod ds1_live_arena_tests{
 use super::*;
 fn sample(won:&[u32])->BTreeMap<u32,bool>{placements::ARENAS.iter().map(|&(_,f,_)|(f,won.contains(&f))).collect()}
 #[test]fn every_mapped_live_arena_counts_once(){
  let data=std::env::temp_dir().join(format!("endinsy-arena-live-{}",std::process::id()));
  for &(dest,flag,_) in placements::ARENAS{
   let mut s=State::new(data.clone());s.auto=true;s.previous=Some(sample(&[]));
   s.accept_sample(sample(&[flag]),vec![]);s.accept_sample(sample(&[flag]),vec![]);
   assert_eq!(s.done.len(),1,"duplicate or missing arena {dest}");
   assert!(s.done.contains(&dest),"arena {dest}");assert!(s.pending.is_empty());
  }
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
 #[test]fn smough_ornstein_and_pair_count_as_three_distinct_arenas(){
  let data=std::env::temp_dir().join(format!("endinsy-smough-run-{}",std::process::id()));
  let mut s=State::new(data.clone());s.mode=true;s.map=placements::parse(include_str!("../research/fixtures/synthetic_log_610000005_1.txt"),610000005).unwrap();s.auto=true;s.previous=Some(sample(&[]));
  let a=s.map.arenas.iter().find(|a|a.destination==1400800).unwrap();assert_eq!((a.first.source,a.flag),(1510811,9));
  let a=s.map.arenas.iter().find(|a|a.destination==1410800).unwrap();assert_eq!((a.first.source,a.flag),(1510801,10));
  let a=s.map.arenas.iter().find(|a|a.destination==1200800).unwrap();assert_eq!((a.first.source,a.flag),(1510800,5));
  s.accept_sample(sample(&[9]),vec![]);assert_eq!(s.done.len(),1);assert!(s.done.contains(&1400800));assert!(s.view().contains("\"id\":1400800,\"arena\":1400800,\"icon\":28"));
  s.accept_sample(sample(&[9,10]),vec![]);assert_eq!(s.done.len(),2);assert!(s.done.contains(&1410800));assert!(s.view().contains("\"id\":1410800,\"arena\":1410800,\"icon\":27"));
  s.accept_sample(sample(&[9,10,5]),vec![]);s.accept_sample(sample(&[9,10,5]),vec![]);assert_eq!(s.done.len(),3);assert!(s.done.contains(&1200800));assert!(s.view().contains("\"id\":1200800,\"arena\":1200800,\"icon\":11"));assert!(s.pending.is_empty());
  let _=fs::remove_file(data.join("settings.txt"));let _=fs::remove_dir(data);
 }
 #[test]fn reconnect_candidate_still_requires_confirmation(){
  let mut s=State::new(std::env::temp_dir());s.auto=true;s.previous=Some(sample(&[]));s.connection_lost("exit");
  s.accept_sample(sample(&[9]),vec![]);s.accept_sample(sample(&[9]),vec![]);
  assert!(s.done.is_empty()&&s.pending.contains(&1400800));
 }
}

#[cfg(test)]mod ds1_final_phase_tests{
 use super::*;
 fn sample(won:&[u32])->BTreeMap<u32,bool>{placements::ARENAS.iter().map(|&(_,f,_)|f).chain([11510902,11510903]).map(|f|(f,won.contains(&f))).collect()}
 const LOGS:[(&str,u32);5]=[
 (include_str!("../research/fixtures/synthetic_log_610000005_1.txt"),610000005),
 (include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004),
 (include_str!("../research/fixtures/synthetic_log_610000003_1.txt"),610000003),
 (include_str!("../research/fixtures/synthetic_log_610000002_1.txt"),610000002),
 (include_str!("../research/fixtures/synthetic_log_610000001_1.txt"),610000001)];
 fn state(seed_index:usize,label:&str)->State{let data=std::env::temp_dir().join(format!("endinsy-phase-{}-{}",label,std::process::id()));let mut s=State::new(data);let (log,seed)=LOGS[seed_index];s.map=placements::parse(log,seed).unwrap();s.mode=true;s.auto=true;s.previous=Some(sample(&[]));s}
 fn cleanup(s:&State){let _=fs::remove_file(s.data.join("settings.txt"));let _=fs::remove_dir(&s.data);}
 #[test]fn both_alternatives_follow_five_real_seeds(){
  for i in 0..LOGS.len(){for (flag,id,other) in [(11510902,1510801,1510811),(11510903,1510811,1510801)]{
   let mut s=state(i,"all");let p=s.map.arenas.iter().find(|a|a.destination==1510800).unwrap().branches.iter().find(|b|b.destination==id).unwrap();let expected=names(p.source).0;
   s.accept_sample(sample(&[flag]),vec![]);assert!(s.done.is_empty()&&s.branches.is_empty());
   s.accept_sample(sample(&[flag,12]),vec![]);s.accept_sample(sample(&[flag,12]),vec![]);
   assert_eq!(s.done.len(),1);assert!(s.done.contains(&1510800));assert!(s.branches.contains(&id)&&!s.branches.contains(&other));
   assert!(s.view().contains(&format!("\"id\":{},\"arena\":1510800,\"icon\":{}",id,expected)));
   cleanup(&s);
  }}
 }
 #[test]fn delayed_phase_flag(){let mut s=state(0,"late");s.accept_sample(sample(&[12]),vec![]);assert!(s.branches.is_empty());s.accept_sample(sample(&[12,11510902]),vec![]);assert!(s.branches.contains(&1510801));assert_eq!(s.done.len(),1);cleanup(&s);}
 #[test]fn ambiguous_flags_no_guess(){let mut s=state(0,"ambiguous");s.accept_sample(sample(&[12,11510902,11510903]),vec![]);assert_eq!(s.done.len(),1);assert!(s.branches.is_empty());cleanup(&s);}
 #[test]fn repair_existing_after_restart(){let mut s=state(0,"repair");s.done.insert(1510800);s.previous=None;s.accept_sample(sample(&[12,11510902]),vec![]);assert!(s.branches.contains(&1510801));assert_eq!(s.done.len(),1);cleanup(&s);}
 #[test]fn baseline_unconfirmed_arena_not_counted(){let mut s=state(0,"base");s.previous=None;s.accept_sample(sample(&[12,11510902]),vec![]);assert!(s.done.is_empty()&&s.branches.is_empty());cleanup(&s);}
 #[test]fn confirmed_gap_restores_second_phase(){let mut s=state(0,"gap");s.folder=s.data.join("logs");fs::create_dir_all(&s.folder).unwrap();fs::write(s.folder.join("synthetic_log_610000005_1.txt"),LOGS[0].0).unwrap();s.connection_lost("exit");s.accept_sample(sample(&[12,11510903]),vec![]);s.accept_sample(sample(&[12,11510903]),vec![]);assert!(s.done.is_empty()&&s.branches.is_empty()&&s.pending.contains(&1510800));s.act("toggle","1510800").unwrap();assert_eq!(s.done.len(),1);assert!(s.branches.contains(&1510811));let _=fs::remove_dir_all(&s.folder);cleanup(&s);}
 #[test]fn ordinary_mode_one_portrait(){let mut s=State::new(std::env::temp_dir().join(format!("endinsy-phase-vanilla-{}",std::process::id())));s.previous=Some(sample(&[]));s.accept_sample(sample(&[12,11510902]),vec![]);assert_eq!(s.done.len(),1);assert!(s.branches.is_empty());cleanup(&s);}
}


#[cfg(test)]
mod ds3_audit_tests {
 use super::*;
 const LOGS:[(&str,u32);8]=[
 (include_str!("../research/ds3-fixtures/620000003.txt"),620000003),
 (include_str!("../research/ds3-fixtures/620000008.txt"),620000008),
 (include_str!("../research/ds3-fixtures/620000004.txt"),620000004),
 (include_str!("../research/ds3-fixtures/620000007.txt"),620000007),
 (include_str!("../research/ds3-fixtures/620000006.txt"),620000006),
 (include_str!("../research/ds3-fixtures/620000002.txt"),620000002),
 (include_str!("../research/ds3-fixtures/620000005.txt"),620000005),
 (include_str!("../research/ds3-fixtures/620000001.txt"),620000001)];
 fn sample(flags:&[u32])->BTreeMap<u32,bool>{ds3::ARENAS.iter().map(|&(_,f,_)|(f,flags.contains(&f))).collect()}
 fn state(map:Mapping,random:bool,label:&str)->State{
  let mut s=State::for_game(Game::Ds3,std::env::temp_dir().join(format!("endinsy-ds3-audit-{label}-{}",std::process::id())));
  s.map=map;s.mode=random;s.auto=true;s.previous=Some(sample(&[]));s
 }
 fn count_icons(s:&State)->usize{s.view().matches("\"done\":true").count()}
 fn card_done(s:&State,id:u32)->bool{s.view().split("{\"id\":").skip(1).find(|x|x.starts_with(&format!("{id},"))).is_some_and(|x|x.split('}').next().unwrap().contains("\"done\":true"))}
 fn clean(s:&State){let _=fs::remove_file(s.data.join("settings.txt"));let _=fs::remove_dir(&s.data);}
 #[test]fn every_arena_on_eight_actual_seeds(){
  for (log,seed) in LOGS{
   let map=ds3_mapping(log,seed).unwrap();
   let source_icons:BTreeSet<_>=map.arenas.iter().flat_map(|a|std::iter::once(&a.first).chain(a.branches.iter())).map(|p|names_for(Game::Ds3,p.source,true).0).collect();
   assert_eq!(source_icons.len(),29);assert!(!source_icons.contains(&25));
   for a in map.arenas.clone(){let mut s=state(map.clone(),true,"all");
    let ids:Vec<_>=std::iter::once(a.destination).chain(a.branches.iter().map(|p|p.destination)).collect();
    for &id in &ids {s.accept_sample(sample(&[]),vec![id]);assert_eq!(s.active,vec![id]);assert_eq!(s.done.len(),0);}
    // player death/arena exit before final flag must not mark anything.
    s.accept_sample(sample(&[]),vec![]);assert!(s.done.is_empty()&&s.active.is_empty());
    s.accept_sample(sample(&[a.flag]),ids.clone());s.accept_sample(sample(&[a.flag]),vec![]);
    assert_eq!(s.done.len(),1);assert_eq!(count_icons(&s),ids.len());assert!(s.active.is_empty());assert!(ids.iter().all(|id|card_done(&s,*id)));
    for p in std::iter::once(&a.first).chain(a.branches.iter()){
     let icon=names_for(Game::Ds3,p.source,true).0;
     assert!(s.view().contains(&format!("\"id\":{},\"arena\":{},\"icon\":{}",p.destination,a.destination,icon)));
    }
    clean(&s);
   }
   let mut s=state(map,true,"full");let mut flags=Vec::new();
   for &(_,flag,_) in ds3::ARENAS{flags.push(flag);s.accept_sample(sample(&flags),vec![]);}
   assert_eq!(s.done.len(),25);assert_eq!(count_icons(&s),29);clean(&s);
  }
 }
 #[test]fn vanilla_all_25_arenas(){
  let map=vanilla_for(Game::Ds3);
  for &(dest,flag,extra) in ds3::ARENAS{
   let mut s=state(map.clone(),false,"vanilla");
   if let Some(extra)=extra{s.accept_sample(sample(&[]),vec![extra]);assert_eq!(s.active,vec![dest]);}
   s.accept_sample(sample(&[flag]),vec![]);s.accept_sample(sample(&[flag]),vec![]);
   assert_eq!(s.done.len(),1);assert_eq!(count_icons(&s),1);assert!(card_done(&s,dest));clean(&s);
  }
 }
 #[test]fn split_king_phases_on_separate_arenas_current_seed(){
  let (log,seed)=LOGS[7];let mut s=state(ds3_mapping(log,seed).unwrap(),true,"split");
  s.accept_sample(sample(&[13100800]),vec![]);assert_eq!(s.done.len(),1);assert!(card_done(&s,3100800));assert!(!card_done(&s,5100800));
  s.accept_sample(sample(&[13100800,15100800]),vec![]);assert_eq!(s.done.len(),2);assert!(card_done(&s,5100800));clean(&s);
 }
 #[test]fn seed_change_remaps_all_29_and_rearms(){
  let (log1,seed1)=LOGS[0];let (log2,seed2)=LOGS[7];let mut s=state(ds3_mapping(log1,seed1).unwrap(),true,"seed");s.folder=s.data.join("logs");fs::create_dir_all(&s.folder).unwrap();
  let name=s.folder.join(format!("actual_log_{seed2}_49639.txt"));fs::write(&name,log2).unwrap();
  s.done.insert(4000800);s.previous=Some(sample(&[14000800]));s.connection_lost("restart");
  s.accept_sample(sample(&[14000800]),vec![]);s.accept_sample(sample(&[14000800]),vec![]);assert!(s.seed_changed&&s.auto);assert_eq!(s.map.seed,seed1);
  s.act("new","").unwrap();assert_eq!(s.map.seed,seed2);assert!(s.auto&&s.await_fresh&&s.done.is_empty());for (a,b) in s.map.arenas.iter().zip(ds3_mapping(log2,seed2).unwrap().arenas.iter()){assert_eq!((a.destination,a.flag,a.first.source),(b.destination,b.flag,b.first.source));assert_eq!(a.branches.iter().map(|p|(p.destination,p.source)).collect::<Vec<_>>(),b.branches.iter().map(|p|(p.destination,p.source)).collect::<Vec<_>>());}
  s.accept_sample(sample(&[14000800]),vec![]);assert!(s.await_fresh&&s.done.is_empty());
  s.accept_sample(sample(&[]),vec![]);s.accept_sample(sample(&[]),vec![4000800]);assert!(!s.waiting&&s.auto);
  s.accept_sample(sample(&[14000800]),vec![]);assert!(card_done(&s,4000800));assert_eq!(s.done.len(),1);assert_eq!(count_icons(&s),1);
  fs::remove_file(name).unwrap();fs::remove_dir(&s.folder).unwrap();clean(&s);
 }
 #[test]fn reconnect_pending_and_manual_confirmation_marks_both(){
  let (log,seed)=LOGS[7];let mut s=state(ds3_mapping(log,seed).unwrap(),true,"gap");s.folder=s.data.join("logs");fs::create_dir_all(&s.folder).unwrap();let name=s.folder.join(format!("actual_log_{seed}_49639.txt"));fs::write(&name,log).unwrap();
  s.connection_lost("restart");s.accept_sample(sample(&[13200850]),vec![]);s.accept_sample(sample(&[13200850]),vec![]);
  assert!(s.pending.contains(&3200851));assert_eq!(count_icons(&s),0);
  s.act("toggle","3200850").unwrap();assert_eq!(s.done.len(),1);assert_eq!(count_icons(&s),2);assert!(s.pending.is_empty());
  fs::remove_file(name).unwrap();fs::remove_dir(&s.folder).unwrap();clean(&s);
 }
}


#[cfg(test)]mod audit_20261229{
 use super::*;
 const LOG_A:&str=include_str!("../research/fixtures/synthetic_log_610000004_1.txt");
 const LOG_B:&str=include_str!("../research/fixtures/synthetic_log_610000002_1.txt");
 fn temp(label:&str)->PathBuf{let d=std::env::temp_dir().join(format!("endinsy-audit-{label}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();d}
 fn sample(won:&[u32])->BTreeMap<u32,bool>{placements::ARENAS.iter().map(|&(_,f,_)|f).chain([11510902,11510903]).map(|f|(f,won.contains(&f))).collect()}
 fn missing(label:&str)->(State,PathBuf,String){
  let d=temp(label);let path=d.join("missing");
  let old=format!("1\n610000004\n7\n1\n1\n0\n{}\n1810800,1510800\n1510801\n1510801",path.display());
  fs::write(d.join("settings.txt"),&old).unwrap();
  let mut s=State::new(d.clone());s.load();(s,d,old)
 }
 #[test]fn missing_log_protects_saved_bytes_and_can_restore(){
  let(mut s,d,old)=missing("restore");
  assert_eq!(s.load_block,Some(LoadBlock::MissingLog(610000004)));assert_eq!(s.map.seed,610000004);assert_eq!(s.done.len(),2);assert!(s.branches.contains(&1510801));
  assert!(s.act("auto","1").is_err());assert!(s.act("toggle","1810800").is_err());s.act("lang","en").unwrap();s.save().unwrap();
  assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);
  let logs=d.join("logs");fs::create_dir_all(&logs).unwrap();fs::write(logs.join("x_log_610000004_1.txt"),LOG_A).unwrap();
  s.act("folder",logs.to_str().unwrap()).unwrap();assert_eq!(s.load_block,None);assert_eq!(s.done.len(),2);assert!(s.branches.contains(&1510801));assert_eq!(s.last,1510801);
  let mut restarted=State::new(d);restarted.load();assert_eq!(restarted.map.seed,610000004);assert_eq!(restarted.done.len(),2);assert!(restarted.branches.contains(&1510801));
 }
 #[test]fn new_run_preserves_broken_log_save_as_backup(){
  let(mut s,d,old)=missing("new");
  let logs=d.join("logs");fs::create_dir_all(&logs).unwrap();fs::write(logs.join("x_log_610000002_1.txt"),LOG_B).unwrap();
  s.act("folder",logs.to_str().unwrap()).unwrap();assert!(s.load_block.is_some());assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);
  s.act("new","").unwrap();assert_eq!(s.load_block,None);assert_eq!(s.map.seed,610000002);assert!(s.done.is_empty());
  let backups:Vec<_>=fs::read_dir(&d).unwrap().flatten().map(|e|e.path()).filter(|p|p.file_name().unwrap().to_string_lossy().starts_with("settings-recovery-")).collect();
  assert_eq!(backups.len(),1);assert_eq!(fs::read_to_string(&backups[0]).unwrap(),old);
 }
 #[test]fn invalid_save_never_overwritten_by_passive_action(){
  let d=temp("bad");let old="broken settings";
  fs::write(d.join("settings.txt"),old).unwrap();let mut s=State::new(d.clone());s.load();assert_eq!(s.load_block,Some(LoadBlock::InvalidSettings));
  s.save().unwrap();s.act("dlc","0").unwrap();s.act("stop","").unwrap();assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);
 }
 fn phase_state(label:&str)->State{let d=temp(label);let mut s=State::new(d);s.map=placements::parse(LOG_A,610000004).unwrap();s.mode=true;s}
 #[test]fn manual_final_alternatives_are_exclusive(){
  let mut s=phase_state("manual");s.mark(1510801,false).unwrap();s.mark(1510811,false).unwrap();
  assert_eq!(s.done.len(),1);assert_eq!(s.branches,BTreeSet::from([1510811]));
  s.act("undo","").unwrap();assert_eq!(s.done.len(),1);assert_eq!(s.branches,BTreeSet::from([1510801]));
 }
 #[test]fn arena_and_final_phase_one_undo_checkpoint(){
  let mut s=phase_state("undo");s.previous=Some(sample(&[]));s.accept_sample(sample(&[12,11510902]),vec![]);
  assert_eq!(s.done.len(),1);assert_eq!(s.branches,BTreeSet::from([1510801]));assert_eq!(s.undo.len(),1);
  s.act("undo","").unwrap();assert!(s.done.is_empty()&&s.branches.is_empty());
 }
 #[test]fn delayed_final_phase_keeps_later_last_victory(){
  let mut s=phase_state("delay");s.previous=Some(sample(&[]));s.accept_sample(sample(&[12]),vec![]);
  s.accept_sample(sample(&[12,16]),vec![]);assert_eq!(s.last,1810800);
  s.accept_sample(sample(&[12,16,11510903]),vec![]);assert_eq!(s.last,1810800);assert_eq!(s.branches,BTreeSet::from([1510811]));assert_eq!(s.undo.len(),2);s.act("undo","").unwrap();assert_eq!(s.done,BTreeSet::from([1510800]));assert_eq!(s.branches,BTreeSet::from([1510811]));
 }
 #[test]fn selected_tab_does_not_change_other_detectors_or_progress(){
  let mut a=State::new(temp("tab-a"));a.auto=true;a.active=vec![1810800];a.previous=Some(sample(&[]));a.deaths=4;
  let mut b=State::for_game(Game::Ds3,temp("tab-b"));b.auto=true;b.active=vec![4000800];b.done.insert(4000830);
  let mut states=[a,b];let mut current=0;select_game(&mut current,1);assert_eq!(current,1);
  assert!(states[0].auto&&states[1].auto);assert_eq!(states[0].active,vec![1810800]);assert_eq!(states[0].deaths,4);assert_eq!(states[1].done.len(),1);
  states[0].accept_sample(sample(&[16]),vec![]);assert_eq!(states[0].done.len(),1);assert_eq!(states[1].done.len(),1);
  select_game(&mut current,0);assert_eq!(states[0].done.len(),1);
 }
}

#[cfg(test)]mod profile_audit_20261229{
 use super::*;
 const DS1A:&str=include_str!("../research/fixtures/synthetic_log_610000004_1.txt");const DS1B:&str=include_str!("../research/fixtures/synthetic_log_610000002_1.txt");
 const DS3A:&str=include_str!("../research/ds3-fixtures/620000003.txt");const DS3B:&str=include_str!("../research/ds3-fixtures/620000008.txt");
 fn temp(label:&str)->PathBuf{let d=std::env::temp_dir().join(format!("endinsy-profiles-{label}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();d}
 fn fixture(game:Game)->(&'static str,u32,&'static str,u32,u32,u32){if game==Game::Ds1{(DS1A,610000004,DS1B,610000002,1810800,1010700)}else{(DS3A,620000003,DS3B,620000008,4000800,4000830)}}
 fn write_log(d:&Path,name:&str,text:&str)->PathBuf{let p=d.join(name);fs::write(&p,text).unwrap();p}
 fn mapping(game:Game,text:&str,seed:u32)->Mapping{if game==Game::Ds1{placements::parse(text,seed).unwrap()}else{ds3_mapping(text,seed).unwrap()}}
 fn same_number(text:&str,old:u32,new:u32)->String{text.replacen(&format!("seed:{old}"),&format!("seed:{new}"),1)}
 fn sample(game:Game,ids:&[u32])->BTreeMap<u32,bool>{vanilla_for(game).arenas.iter().map(|a|(a.flag,ids.contains(&a.destination))).collect()}
 #[test]fn four_independent_profiles_restore_shared_preferences_and_persist(){
  for game in [Game::Ds1,Game::Ds3]{let d=temp(game.key());let(a,seed,_,_,one,two)=fixture(game);let log=write_log(&d,"old-spoiler.txt",a);let mut s=State::for_game(game,d.clone());
   s.mark(one,false).unwrap();s.act("death","2").unwrap();s.act("lang","en").unwrap();s.act("dlc","0").unwrap();s.act("show-deaths","0").unwrap();let vanilla=s.book.active;
   s.auto=true;s.previous=Some(sample(game,&[one]));s.act("folder",log.to_str().unwrap()).unwrap();assert_eq!(s.map.seed,seed);assert!(!s.auto&&s.previous.is_none()&&s.active.is_empty());assert_eq!(s.deaths,0);assert!(s.done.is_empty());let random=s.book.active;
   s.mark(two,false).unwrap();s.act("death","7").unwrap();s.act("mode","vanilla").unwrap();assert_eq!(s.book.active,vanilla);assert_eq!(s.done,BTreeSet::from([one]));assert_eq!(s.deaths,2);
   s.act("mode","random").unwrap();assert_eq!(s.book.active,random);assert_eq!(s.done,BTreeSet::from([two]));assert_eq!(s.deaths,7);assert!(s.lang&&!s.show_dlc&&!s.show_deaths);assert_eq!(s.folder,log);let before=fs::read(d.join(profiles::FILE)).unwrap();s.act("mode","random").unwrap();assert_eq!(fs::read(d.join(profiles::FILE)).unwrap(),before);
   let mut z=State::for_game(game,d.clone());z.load();assert_eq!(z.book.active,random);assert_eq!(z.done,BTreeSet::from([two]));assert_eq!(z.deaths,7);assert!(!z.auto);z.act("mode","vanilla").unwrap();assert_eq!(z.done,BTreeSet::from([one]));assert_eq!(z.deaths,2);assert_eq!(z.book.runs.len(),2);
  }
 }
 #[test]fn same_numeric_seed_different_layout_and_direct_log_path(){
  for game in [Game::Ds1,Game::Ds3]{let d=temp("same-seed");let(a,seed,b,other,one,two)=fixture(game);let ap=write_log(&d,"first.txt",a);let btext=same_number(b,other,seed);let bp=write_log(&d,"second.txt",&btext);let mut s=State::for_game(game,d.clone());
   s.act("folder",ap.to_str().unwrap()).unwrap();let fpa=fingerprint(game,true,&s.map);let id_a=s.book.active;s.mark(one,false).unwrap();s.act("death","9").unwrap();
   s.act("folder",bp.to_str().unwrap()).unwrap();let fpb=fingerprint(game,true,&s.map);assert_eq!(s.map.seed,seed);assert_ne!(fpa,fpb);let id_b=s.book.active;assert!(s.done.is_empty()&&s.deaths==0);s.mark(two,false).unwrap();s.act("death","4").unwrap();
   s.act("folder",ap.to_str().unwrap()).unwrap();assert_eq!(s.book.active,id_a);assert_eq!(s.done,BTreeSet::from([one]));assert_eq!(s.deaths,9);s.act("folder",bp.to_str().unwrap()).unwrap();assert_eq!(s.book.active,id_b);assert_eq!(s.done,BTreeSet::from([two]));assert_eq!(s.deaths,4);
   s.act("new","").unwrap();assert_eq!(fingerprint(game,true,&s.map),fpb);assert_ne!(s.book.active,id_b);assert_eq!(s.deaths,5);assert!(s.done.is_empty());assert_eq!(s.book.runs[&id_b].done,BTreeSet::from([two]));assert_eq!(s.book.runs[&id_b].deaths,4);
   let attempt=s.book.active;let mut z=State::for_game(game,d);z.load();assert_eq!(z.book.active,attempt);assert_eq!(z.map.seed,seed);assert_eq!(z.deaths,5);z.act("profile",&id_b.to_string()).unwrap();assert_eq!(z.done,BTreeSet::from([two]));assert_eq!(z.deaths,4);assert_eq!(fingerprint(game,true,&z.map),fpb);
  }
 }
 #[test]fn normalized_fingerprint_is_not_affected_by_order_or_labels(){
  for game in [Game::Ds1,Game::Ds3]{let(a,seed,b,other,_,_)=fixture(game);let map=mapping(game,a,seed);let fp=fingerprint(game,true,&map);let mut m=map.clone();m.arenas.reverse();for a in &mut m.arenas{a.first.name="presentation label".into();a.observed=!a.observed;a.branches.reverse();}assert_eq!(fingerprint(game,true,&m),fp);assert_ne!(fingerprint(game,true,&mapping(game,b,other)),fp);}
 }
 #[test]fn new_seed_clean_old_seed_restores_and_reconnect_checks_full_layout(){
  for game in [Game::Ds1,Game::Ds3]{let d=temp("reconnect");let(a,seed,b,other,one,two)=fixture(game);let ap=write_log(&d,"a.txt",a);let bp=write_log(&d,"b.txt",b);let same=write_log(&d,"same-seed-other-map.txt",&same_number(b,other,seed));let mut s=State::for_game(game,d.clone());s.act("folder",ap.to_str().unwrap()).unwrap();s.mark(one,false).unwrap();s.act("death","6").unwrap();let old=s.book.active;
   s.folder=same; s.auto=true;s.previous=Some(sample(game,&[one]));s.connection_lost("restart");s.accept_sample(sample(game,&[one]),vec![]);s.accept_sample(sample(game,&[one]),vec![]);assert!(s.seed_changed&&s.auto);assert_eq!(s.book.active,old);
   s.folder=bp.clone();s.act("new","").unwrap();assert_eq!(s.map.seed,other);assert_eq!(s.deaths,0);assert!(s.done.is_empty()&&s.auto&&s.await_fresh);s.accept_sample(sample(game,&[one]),vec![]);assert!(s.waiting&&s.done.is_empty());s.accept_sample(sample(game,&[]),vec![]);s.accept_sample(sample(game,&[]),vec![]);assert!(!s.waiting&&s.done.is_empty());s.accept_sample(sample(game,&[two]),vec![]);assert_eq!(s.done,BTreeSet::from([two]));
   s.act("folder",ap.to_str().unwrap()).unwrap();assert_eq!(s.book.active,old);assert_eq!(s.deaths,6);assert_eq!(s.done,BTreeSet::from([one]));assert!(!s.auto&&s.previous.is_none());s.act("auto","1").unwrap();s.accept_sample(sample(game,&[]),vec![]);assert!(s.waiting&&s.previous.is_none());
  }
 }
 #[test]fn migrate_legacy_exact_bytes_and_use_snapshot_when_log_removed(){
  for game in [Game::Ds1,Game::Ds3]{let d=temp("migrate");let(a,seed,_,_,one,_)=fixture(game);let log=write_log(&d,"exact-old.txt",a);let old=format!("1\n{seed}\n12\n0\n1\n1\n{}\n{one}\n\n{one}",log.display());fs::write(d.join("settings.txt"),&old).unwrap();let mut s=State::for_game(game,d.clone());s.load();assert!(s.load_block.is_none());assert_eq!(s.done,BTreeSet::from([one]));assert_eq!(s.deaths,12);assert!(s.lang&&!s.show_deaths);assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);assert!(d.join(profiles::FILE).is_file());
   let fp=fingerprint(game,true,&s.map);fs::remove_file(log).unwrap();let mut z=State::for_game(game,d.clone());z.load();assert!(z.load_block.is_none());assert_eq!(z.done,BTreeSet::from([one]));assert_eq!(fingerprint(game,true,&z.map),fp);z.act("mode","vanilla").unwrap();assert_eq!(z.deaths,0);z.act("mode","random").unwrap();assert_eq!(z.deaths,12);assert_eq!(z.done,BTreeSet::from([one]));assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);
  }
 }
 #[test]fn unresolved_legacy_recovered_after_a_new_seed_run(){
  let d=temp("pending");let missing=d.join("missing");let old=format!("1\n610000004\n7\n1\n1\n0\n{}\n1810800\n\n1810800",missing.display());fs::write(d.join("settings.txt"),&old).unwrap();let mut s=State::new(d.clone());s.load();assert!(s.load_block.is_some());let b=write_log(&d,"new.txt",DS1B);s.act("folder",b.to_str().unwrap()).unwrap();s.act("new","").unwrap();assert!(s.book.pending_legacy);assert_eq!(s.deaths,0);let new_id=s.book.active;s.mark(1010700,false).unwrap();
  let a=write_log(&d,"old.txt",DS1A);let mut z=State::new(d.clone());z.load();assert!(z.book.pending_legacy);z.act("folder",a.to_str().unwrap()).unwrap();assert!(!z.book.pending_legacy);assert_eq!(z.deaths,7);assert!(z.done.contains(&1810800));assert_eq!(z.book.runs[&new_id].done,BTreeSet::from([1010700]));assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);assert_eq!(fs::read_to_string(d.join("legacy-unresolved.txt")).unwrap(),old);
 }
 #[test]fn ambiguous_legacy_same_seed_needs_exact_log_and_keeps_raw_save(){
  let d=temp("ambiguity");let ap=write_log(&d,"a_log_610000004_1.txt",DS1A);write_log(&d,"b_log_610000004_2.txt",&same_number(DS1B,610000002,610000004));let old=format!("1\n610000004\n2\n1\n1\n0\n{}\n1810800\n\n1810800",d.display());fs::write(d.join("settings.txt"),&old).unwrap();let mut s=State::new(d.clone());s.load();assert_eq!(s.load_block,Some(LoadBlock::MissingLog(610000004)));assert!(!d.join(profiles::FILE).exists());s.act("folder",ap.to_str().unwrap()).unwrap();assert!(s.load_block.is_none());assert!(s.done.contains(&1810800));assert_eq!(s.deaths,2);assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),old);
 }
 #[test]fn corrupt_history_is_not_overwritten_by_passive_ui_actions(){
  let d=temp("damaged");let mut s=State::new(d.clone());s.mark(1810800,false).unwrap();let path=d.join(profiles::FILE);let mut damaged=fs::read_to_string(&path).unwrap();damaged.push('x');fs::write(&path,&damaged).unwrap();let mut z=State::new(d.clone());z.load();assert_eq!(z.load_block,Some(LoadBlock::InvalidProfiles));z.act("lang","en").unwrap();z.act("stop","").unwrap();assert_eq!(fs::read_to_string(&path).unwrap(),damaged);assert!(z.act("toggle","1810800").is_err());z.act("new","").unwrap();assert!(z.load_block.is_none());let backup=fs::read_dir(&d).unwrap().flatten().map(|e|e.path()).find(|p|p.file_name().unwrap().to_string_lossy().starts_with("profiles-recovery-")).unwrap();assert_eq!(fs::read_to_string(backup).unwrap(),damaged);
 }
 #[test]fn unmarking_ds1_completed_arena_with_final_branch_saves_valid_history(){let d=temp("branch-clear");let a=write_log(&d,"a.txt",DS1A);let mut s=State::new(d.clone());s.act("folder",a.to_str().unwrap()).unwrap();s.mark(1510801,false).unwrap();assert_eq!(s.last,1510801);s.mark(1510800,true).unwrap();assert!(s.done.is_empty()&&s.branches.is_empty());assert_eq!(s.last,0);let mut z=State::new(d);z.load();assert!(z.done.is_empty()&&z.branches.is_empty());}
 #[test]fn explicit_new_run_same_seed_changed_layout_is_a_clean_attempt(){
  for game in [Game::Ds1,Game::Ds3]{let d=temp("new-equal-seed");let(a,seed,b,other,one,_)=fixture(game);let log=write_log(&d,"current.txt",a);let mut s=State::for_game(game,d.clone());s.act("folder",log.to_str().unwrap()).unwrap();let id=s.book.active;s.mark(one,false).unwrap();s.act("death","13").unwrap();let fp=fingerprint(game,true,&s.map);
   fs::write(&log,same_number(b,other,seed)).unwrap();s.act("new","").unwrap();assert_eq!(s.map.seed,seed);assert_ne!(fingerprint(game,true,&s.map),fp);assert_eq!(s.deaths,0);assert!(s.done.is_empty());assert_eq!(s.book.runs[&id].deaths,13);assert!(s.book.runs[&id].done.contains(&one));
   fs::write(&log,a).unwrap();s.act("folder",log.to_str().unwrap()).unwrap();assert_eq!(s.book.active,id);assert_eq!(s.deaths,13);assert_eq!(s.done,BTreeSet::from([one]));
  }
 }

 #[test]fn game_scoped_history_action_rejects_stale_tab(){let d=temp("scoped");let mut s=State::new(d);s.mark(1810800,false).unwrap();let id=s.book.active;assert!(s.act("profile",&format!("ds3:{id}")).is_err());assert!(s.done.contains(&1810800));s.act("profile",&format!("ds1:{id}")).unwrap();assert_eq!(s.book.active,id);}

}

#[cfg(test)]
mod character_scope_067_tests{
 use super::*;
 fn temp()->PathBuf{let d=std::env::temp_dir().join(format!("endinsy-character-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();d}
 fn sample(s:&State,wins:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,wins.contains(&a.destination))).collect()}
 fn act(s:&mut State,cmd:&str,value:&str)->Result<(),String>{s.act(cmd,&format!("{}:{value}",s.game.key()))}
 #[test]fn same_name_two_characters_cycles_restart_and_mode(){
  for game in [Game::Ds1,Game::Ds3]{
   let d=temp();let mut s=State::for_game(game,d.clone());let id=s.map.arenas[0].destination;
   s.mark(id,false).unwrap();s.act("death","7").unwrap();let legacy=s.book.active;
   act(&mut s,"character/create","0\tKnight").unwrap();let a=s.book.scope().unwrap();let a_run=s.book.active;
   assert_eq!(s.deaths,0);assert!(s.done.is_empty());assert_eq!(s.book.runs[&legacy].deaths,7);
   act(&mut s,"character/import-legacy","").unwrap();assert_eq!(s.deaths,7);assert!(s.done.contains(&id));assert_ne!(s.book.active,legacy);assert_ne!(s.book.active,a_run);assert!(act(&mut s,"character/import-legacy","").is_err());let imported=s.book.active;
   act(&mut s,"character/create","0\tKnight").unwrap();let b=s.book.scope().unwrap();assert_ne!(a.id,b.id);assert!(s.done.is_empty());
   s.act("death","3").unwrap();act(&mut s,"character/select",&format!("{}\t1",a.id)).unwrap();assert_eq!(s.deaths,0);assert!(s.done.is_empty());assert_eq!(s.book.scope().unwrap().cycle,1);
   s.mark(id,false).unwrap();act(&mut s,"character/select",&format!("{}\t0",a.id)).unwrap();assert_eq!(s.book.active,imported);assert_eq!(s.deaths,7);
   let mut reloaded=State::for_game(game,d.clone());reloaded.load();assert_eq!(reloaded.book.scope(),Some(a));assert_eq!(reloaded.deaths,7);assert!(!reloaded.character_confirmed);assert_eq!(reloaded.book.characters.len(),2);
   reloaded.new_run().unwrap();assert_eq!(reloaded.book.scope(),Some(a));assert!(reloaded.done.is_empty());assert_eq!(reloaded.deaths,8);assert_eq!(reloaded.book.runs[&imported].deaths,7);
   act(&mut reloaded,"character/select",&format!("{}\t0",b.id)).unwrap();assert_eq!(reloaded.deaths,3);assert!(reloaded.done.is_empty());
   act(&mut reloaded,"character/legacy","").unwrap();assert_eq!(reloaded.book.active,legacy);assert_eq!(reloaded.deaths,7);assert!(reloaded.book.scope().is_none());
   fs::remove_dir_all(d).unwrap();
  }
 }
 #[test]fn manual_confirmation_is_transient_and_no_cross_character_victories(){
  for game in [Game::Ds1,Game::Ds3]{
   let d=temp();let mut s=State::for_game(game,d.clone());let arena=s.map.arenas[0].destination;let arena2=s.map.arenas[1].destination;act(&mut s,"character/create","0\tA").unwrap();s.auto=true;s.waiting=true;
   let empty=sample(&s,&[]);let one=sample(&s,&[arena]);let two=sample(&s,&[arena,arena2]);
   assert!(!s.character_gate(None,&empty));assert!(!s.character_gate(Some((123,456)),&empty));assert!(!s.character_gate(Some((123,456)),&empty));assert!(s.character_ready);
   act(&mut s,"character/confirm","").unwrap();assert!(s.character_gate(Some((123,456)),&empty));s.accept_sample(empty.clone(),vec![]);assert!(s.character_gate(Some((123,456)),&one));s.accept_sample(one.clone(),vec![]);assert_eq!(s.done,BTreeSet::from([arena]));
   // B has additional flags; a changed runtime token prevents any cross-scope count.
   assert!(!s.character_gate(Some((123,789)),&two));assert!(!s.character_confirmed);assert!(s.previous.is_none());assert_eq!(s.done,BTreeSet::from([arena]));
   assert!(!s.character_gate(Some((123,789)),&two));act(&mut s,"character/confirm","").unwrap();assert!(s.character_gate(Some((123,789)),&two));s.accept_sample(two.clone(),vec![]);assert_eq!(s.done,BTreeSet::from([arena])); // baseline never counts
   // Regressed flags invalidate the manual confirmation too.
   assert!(!s.character_gate(Some((123,789)),&empty));assert!(!s.character_confirmed);
   s.connection_lost("load");assert!(!s.character_ready);assert!(act(&mut s,"character/confirm","").is_err());assert!(s.act("character/select","other:1\t0").is_err());
   fs::remove_dir_all(d).unwrap();
  }
 }
 #[test]fn v1_history_migrates_without_assigning_character(){
  let d=temp();let mut s=State::new(d.clone());let arena=s.map.arenas[0].destination;s.mark(arena,false).unwrap();s.act("death","5").unwrap();
  // Construct the original 0.6.6 format from its precise header and identical numeric maps.
  let path=d.join(profiles::FILE);let full=fs::read_to_string(&path).unwrap();let (body,_)=full.rsplit_once("\nSHA256\t").unwrap();let mut lines=body.lines().map(str::to_owned).collect::<Vec<_>>();lines[0]="ENDINSY_DS_PROFILES_V1".into();lines[2]=lines[2].rsplit_once('\t').unwrap().0.into();let body=lines.join("\n");let v1=format!("{}\nSHA256\t{}",body,endinsy_pixel_souls::sha256::hex(body.as_bytes()));fs::write(&path,&v1).unwrap();
  let mut t=State::new(d.clone());t.load();assert_eq!(t.deaths,5);assert_eq!(t.done,BTreeSet::from([arena]));assert!(t.book.scope().is_none());assert!(t.book.characters.is_empty());assert_eq!(fs::read_to_string(&path).unwrap(),v1);
  act(&mut t,"character/create","0\tA").unwrap();assert_eq!(t.deaths,0);assert_eq!(t.book.runs[&t.book.latest_legacy().unwrap()].deaths,5);assert!(profiles::read(&d,Game::Ds1).unwrap().is_some());fs::remove_dir_all(d).unwrap();
 }
}

#[cfg(test)]
mod auto_slot_068_tests{
 use super::*;use crate::identity::Binding;
 fn temp()->PathBuf{let d=std::env::temp_dir().join(format!("endinsy-auto-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();d}
 fn observation(slot:u8,cycle:u32,generation:u32,digest:char)->Observation{Observation{binding:Binding{account:"a".repeat(64),slot,generation,digest:digest.to_string().repeat(64)},cycle,name:"Identical name".into(),entries:(0..11).map(|i|if i==usize::from(slot){digest.to_string().repeat(64)}else{"d".repeat(64)}).collect()}}
 fn flags(s:&State,wins:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,wins.contains(&a.destination))).collect()}
 fn select(s:&mut State,obs:Observation,now:&BTreeMap<u32,bool>,token:(u64,u64)){assert!(!s.automatic_scope(obs.clone(),now,token).unwrap());assert!(!s.automatic_scope(obs,now,token).unwrap());assert!(s.character_auto&&s.character_confirmed);}
 #[test]fn automatic_a_b_a_preserves_attempts_and_imports_baseline_once(){
  let d=temp();let mut s=State::new(d.clone());let a=s.map.arenas[0].destination;let b=s.map.arenas[1].destination;
  s.mark(a,false).unwrap();s.act("death","17").unwrap();let legacy=s.book.active;
  let af=flags(&s,&[a]);let bf=flags(&s,&[b]);let t1=(1,2);let t2=(1,3);
  let obs_a=observation(3,1,4,'1');let obs_b=observation(2,0,0,'2');
  select(&mut s,obs_a.clone(),&af,t1);let aid=s.book.active;let scope=s.book.scope().unwrap();assert_eq!(s.done,BTreeSet::from([a]));assert_eq!(s.deaths,0);assert_eq!(s.last,0);assert_eq!(s.book.runs[&legacy].deaths,17);
  s.act("death","4").unwrap();
  s.connection_lost("title");select(&mut s,obs_b.clone(),&bf,t2);let bid=s.book.active;assert_ne!(aid,bid);assert_eq!(s.done,BTreeSet::from([b]));assert_eq!(s.deaths,0);assert_eq!(s.last,0);s.act("death","2").unwrap();
  s.connection_lost("title");select(&mut s,obs_a.clone(),&af,t1);assert_eq!(s.book.active,aid);assert_eq!(s.book.scope(),Some(scope));assert_eq!(s.deaths,4);assert_eq!(s.done,BTreeSet::from([a]));assert_eq!(s.book.runs[&bid].deaths,2);
  let mut reloaded=State::new(d.clone());reloaded.load();assert!(!reloaded.character_confirmed);select(&mut reloaded,obs_a,&af,t1);assert_eq!(reloaded.book.active,aid);assert_eq!(reloaded.deaths,4);
  fs::remove_dir_all(d).unwrap();
 }
 #[test]fn changed_digest_only_adopted_within_continuous_verified_session(){
  let d=temp();let mut s=State::new(d.clone());let a=s.map.arenas[0].destination;let f=flags(&s,&[a]);let t=(1,2);let old=observation(3,0,0,'1');let changed=observation(3,0,0,'2');
  select(&mut s,old.clone(),&f,t);let id=s.book.active;let char_id=s.book.scope().unwrap().id;s.act("death","5").unwrap();
  assert!(s.automatic_scope(changed.clone(),&f,t).unwrap());assert_eq!(s.book.bindings[&char_id].digest,changed.binding.digest);
  s.connection_lost("title");select(&mut s,changed,&f,t);assert_eq!(s.book.active,id);assert_eq!(s.deaths,5);
  // Same slot + same name + same zero generation is NOT enough after
  // deletion/recreation or save changes while tracking was inactive.
  s.connection_lost("restart");let recreated=observation(3,0,0,'3');assert!(!s.automatic_scope(recreated.clone(),&f,t).unwrap());assert!(s.automatic_scope(recreated,&f,t).is_err());assert_eq!(s.book.active,id);assert_eq!(s.deaths,5);
  fs::remove_dir_all(d).unwrap();
 }
 #[test]fn ng_cycle_uses_separate_profile_and_regression_does_not_rebase(){
  let d=temp();let mut s=State::new(d.clone());let arena=s.map.arenas[0].destination;let f=flags(&s,&[arena]);let empty=flags(&s,&[]);let t=(1,2);
  let a0=observation(3,0,4,'1');let a1=observation(3,1,4,'1');
  select(&mut s,a0.clone(),&f,t);let ng0=s.book.active;s.act("death","9").unwrap();
  let mut a1=a1;a1.binding.digest="2".repeat(64);a1.entries[3]=a1.binding.digest.clone();select(&mut s,a1,&empty,(1,3));assert_ne!(s.book.active,ng0);assert_eq!(s.book.scope().unwrap().cycle,1);assert!(s.done.is_empty());assert_eq!(s.deaths,0);assert_eq!(s.book.runs[&ng0].deaths,9);
  s.connection_lost("restart");let mut a0=a0;a0.binding.digest="2".repeat(64);a0.entries[3]=a0.binding.digest.clone();assert!(!s.automatic_scope(a0.clone(),&empty,t).unwrap());assert!(s.automatic_scope(a0,&empty,t).is_err());assert_eq!(s.book.runs[&ng0].deaths,9);
  fs::remove_dir_all(d).unwrap();
 }
 #[test]fn final_save_accepts_only_prior_slot_and_common_entry_in_stable_window(){
  let d=temp();let mut s=State::new(d.clone());let f=flags(&s,&[]);let t=(1,2);let old=observation(3,0,0,'1');select(&mut s,old.clone(),&f,t);let char_id=s.book.scope().unwrap().id;s.act("death","6").unwrap();
  s.begin_closing();assert!(!s.character_confirmed);let mut changed=observation(3,0,0,'2');changed.entries[10]="f".repeat(64);
  assert!(!s.close_save_sample(Some(changed.clone())).unwrap());assert!(s.close_save_sample(Some(changed.clone())).unwrap());assert_eq!(s.book.bindings[&char_id].digest,changed.binding.digest);
  select(&mut s,changed.clone(),&f,t);assert_eq!(s.deaths,6);s.begin_closing();let mut unexpected=changed.clone();unexpected.binding.digest="3".repeat(64);unexpected.entries[3]=unexpected.binding.digest.clone();unexpected.entries[9]="e".repeat(64);
  assert!(!s.close_save_sample(Some(unexpected)).unwrap());assert!(s.closing_save.is_none());assert_eq!(s.book.bindings[&char_id].digest,changed.binding.digest);
  fs::remove_dir_all(d).unwrap();
 }

 fn ds3_observation(slot:u8,cycle:u32,digest:char)->Observation{let mut o=observation(slot,cycle,0,digest);o.entries.push("e".repeat(64));o}
 #[test]fn ds3_exact_slot_a_b_a_preserves_deaths_timer_legacy_and_restart(){
  let d=temp();let mut s=State::for_game(Game::Ds3,d.clone());let a=s.map.arenas[0].destination;let b=s.map.arenas[1].destination;
  s.mark(a,false).unwrap();s.act("death","17").unwrap();let legacy=s.book.active;
  let af=flags(&s,&[a]);let bf=flags(&s,&[b]);let ta=(1,2);let tb=(1,3);
  let obs_a=ds3_observation(0,0,'1');let obs_b=ds3_observation(2,0,'2');
  select(&mut s,obs_a.clone(),&af,ta);let aid=s.book.active;let scope=s.book.scope().unwrap();assert_eq!(s.deaths,0);assert_eq!(s.done,BTreeSet::from([a]));assert_eq!(s.last,0);assert_eq!(s.book.runs[&legacy].deaths,17);
  s.act("death","4").unwrap();s.act("death-mode","1").unwrap();s.death_counter.observe(Some(("old".into(),10)));s.death_counter.observe(Some(("old".into(),10)));assert!(s.death_counter.ready());
  s.timer=Some(crate::run_timer::Timer::new(s.data.join("timer"),profiles::atomic_write));let n=Instant::now();s.timer_observe(true,true,n);s.timer_observe(true,true,n+Duration::from_secs(1));
  s.connection_lost("title");assert!(!s.death_counter.ready());select(&mut s,obs_b.clone(),&bf,tb);let bid=s.book.active;assert_ne!(aid,bid);assert_eq!(s.done,BTreeSet::from([b]));assert_eq!(s.deaths,0);s.act("death","2").unwrap();s.timer_observe(false,false,n+Duration::from_secs(2));assert!(s.timer_view().contains("\"elapsed\":0"));
  s.connection_lost("title");select(&mut s,obs_a.clone(),&af,ta);assert_eq!(s.book.active,aid);assert_eq!(s.book.scope(),Some(scope));assert_eq!(s.deaths,4);assert_eq!(s.book.runs[&bid].deaths,2);s.timer_observe(false,false,n+Duration::from_secs(3));assert!(s.timer_view().contains("\"elapsed\":1000"));
  let mut reloaded=State::for_game(Game::Ds3,d.clone());reloaded.load();select(&mut reloaded,obs_a,&af,ta);assert_eq!(reloaded.book.active,aid);assert_eq!(reloaded.deaths,4);assert!(!reloaded.death_counter.ready());fs::remove_dir_all(d).unwrap();
 }
 #[test]fn ds3_title_final_save_and_recreation_fail_closed(){
  let d=temp();let mut s=State::for_game(Game::Ds3,d.clone());let f=flags(&s,&[]);let t=(1,2);let old=ds3_observation(0,0,'1');select(&mut s,old.clone(),&f,t);let id=s.book.active;let char_id=s.book.scope().unwrap().id;s.act("death","6").unwrap();
  s.begin_closing();let mut changed=ds3_observation(0,0,'2');changed.entries[10]="f".repeat(64);changed.entries[11]="7".repeat(64);
  assert!(!s.close_save_sample(Some(changed.clone())).unwrap());assert!(s.close_save_sample(Some(changed.clone())).unwrap());assert_eq!(s.book.bindings[&char_id].digest,changed.binding.digest);
  select(&mut s,changed.clone(),&f,t);assert_eq!(s.deaths,6);s.connection_lost("title");let recreated=ds3_observation(0,0,'3');assert!(!s.automatic_scope(recreated.clone(),&f,t).unwrap());assert!(s.automatic_scope(recreated,&f,t).is_err());assert_eq!(s.book.active,id);assert_eq!(s.deaths,6);
  s.connection_lost("title");let mut renamed=changed;renamed.name="Different name".into();assert!(!s.automatic_scope(renamed.clone(),&f,t).unwrap());assert!(s.automatic_scope(renamed,&f,t).is_err());assert_eq!(s.deaths,6);
  fs::remove_dir_all(d).unwrap();
 }
 #[test]fn ds3_cycle_and_other_account_are_separate_conservatively(){
  let d=temp();let mut s=State::for_game(Game::Ds3,d.clone());let a=s.map.arenas[0].destination;let f=flags(&s,&[a]);let empty=flags(&s,&[]);let t=(1,2);
  let old=ds3_observation(0,0,'1');select(&mut s,old,&f,t);let a0=s.book.active;s.act("death","9").unwrap();
  let next=ds3_observation(0,1,'2');select(&mut s,next,&empty,(1,3));assert_ne!(s.book.active,a0);assert_eq!(s.book.scope().unwrap().cycle,1);assert_eq!(s.deaths,0);assert_eq!(s.book.runs[&a0].deaths,9);
  s.connection_lost("title");let mut other=ds3_observation(0,0,'2');other.binding.account="b".repeat(64);select(&mut s,other,&empty,t);assert_eq!(s.deaths,0);assert_ne!(s.book.scope().unwrap().id,s.book.scopes[&a0].id);
  fs::remove_dir_all(d).unwrap();
 }

 #[test]fn ds3_transient_final_save_read_retries_in_bounded_title_window(){
  let d=temp();let mut s=State::for_game(Game::Ds3,d.clone());let f=flags(&s,&[]);let t=(1,2);let old=ds3_observation(0,0,'1');
  select(&mut s,old,&f,t);let char_id=s.book.scope().unwrap().id;s.act("death","5").unwrap();
  s.begin_closing();assert!(s.closing_save.is_some());
  assert!(!s.close_save_sample(None).unwrap());assert!(s.closing_save.is_some(),"transient unavailable save prematurely discarded title window");
  let mut changed=ds3_observation(0,0,'2');changed.entries[10]="f".repeat(64);changed.entries[11]="7".repeat(64);
  assert!(!s.close_save_sample(Some(changed.clone())).unwrap());assert!(!s.close_save_sample(None).unwrap());
  assert!(!s.close_save_sample(Some(changed.clone())).unwrap());assert!(s.close_save_sample(Some(changed.clone())).unwrap());
  assert_eq!(s.book.bindings[&char_id].digest,changed.binding.digest);select(&mut s,changed,&f,t);assert_eq!(s.deaths,5);
  s.begin_closing();s.closing_save.as_mut().unwrap().started=Instant::now()-Duration::from_secs(2);
  assert!(!s.close_save_sample(None).unwrap());assert!(s.closing_save.is_none());
  fs::remove_dir_all(d).unwrap();
 }
 fn random_state(game:Game)->State{
  let d=temp();let folder=d.join("logs");fs::create_dir_all(&folder).unwrap();
  let(seed,log)=if game==Game::Ds1{(610000004,include_str!("../research/fixtures/synthetic_log_610000004_1.txt"))}else{(620000005,include_str!("../research/ds3-fixtures/620000005.txt"))};
  fs::write(folder.join(format!("x_log_{seed}_1.txt")),log).unwrap();let mut s=State::for_game(game,d);s.act("folder",folder.to_str().unwrap()).unwrap();assert!(s.mode);s
 }
 #[test]fn random_title_invalid_world_cannot_count_and_reconnect_only_candidates(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=random_state(game);let a=s.map.arenas[0].destination;let b=s.map.arenas[1].destination;
   let t=(1,2);let other=(3,4);let empty=flags(&s,&[]);let first=flags(&s,&[a]);let second=flags(&s,&[a,b]);
   s.auto=true;s.waiting=false;s.previous=Some(empty);s.character_token=Some(t);s.active=vec![a];
   assert!(!s.character_gate(None,&first),"random title accepted an invalid world token");
   assert!(s.waiting&&s.active.is_empty()&&s.done.is_empty());
   assert!(s.character_gate(Some(other),&first));s.accept_sample(first.clone(),vec![]);
   assert!(s.character_gate(Some(other),&first));s.accept_sample(first,vec![]);
   assert!(s.done.is_empty()&&s.pending.contains(&a),"reconnect converted old flag into victory");
   assert!(s.character_gate(Some(other),&second));s.accept_sample(second.clone(),vec![]);
   assert_eq!(s.done,BTreeSet::from([b]));s.accept_sample(second,vec![]);assert_eq!(s.done,BTreeSet::from([b]));
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn random_changed_loaded_token_without_observed_title_must_not_auto_mark(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=random_state(game);let a=s.map.arenas[0].destination;let empty=flags(&s,&[]);let first=flags(&s,&[a]);
   s.auto=true;s.waiting=false;s.previous=Some(empty);s.character_token=Some((1,2));s.active=vec![a];
   assert!(s.character_gate(Some((1,3)),&first));s.accept_sample(first.clone(),vec![]);
   assert!(s.character_gate(Some((1,3)),&first));s.accept_sample(first,vec![]);
   assert!(s.done.is_empty()&&s.pending.contains(&a),"loaded character change counted as new boss: {:?}",s.done);
   fs::remove_dir_all(s.data).unwrap();
  }
 }

 #[test]fn random_initial_seed_and_explicit_restart_never_import_old_flag(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=random_state(game);let a=s.map.arenas[0].destination;let t=(1,2);
   let old=flags(&s,&[a]);let empty=flags(&s,&[]);
   s.auto=true;s.waiting=true;
   assert!(!s.character_gate(None,&old));
   // An initial loaded save may contain old wins; establish baseline only.
   for _ in 0..2{assert!(s.character_gate(Some(t),&old));s.accept_sample(old.clone(),vec![]);}
   assert!(s.done.is_empty()&&!s.waiting);
   let before=s.book.active;s.new_run().unwrap();assert_ne!(s.book.active,before);assert!(s.await_fresh&&s.waiting&&s.done.is_empty()&&s.pending.is_empty());
   assert!(s.character_gate(Some(t),&old));s.accept_sample(old.clone(),vec![]);
   assert!(s.await_fresh&&s.waiting&&s.done.is_empty());
   for _ in 0..2{assert!(s.character_gate(Some(t),&empty));s.accept_sample(empty.clone(),vec![]);}
   assert!(!s.await_fresh&&!s.waiting&&s.done.is_empty());
   assert!(s.character_gate(Some(t),&old));s.accept_sample(old.clone(),vec![]);s.accept_sample(old,vec![]);
   assert_eq!(s.done,BTreeSet::from([a]));assert!(s.pending.is_empty());
   fs::remove_dir_all(s.data).unwrap();
  }
 }

}

#[cfg(test)]mod release_save_regression{
 use super::*;
 #[test]fn failed_manual_save_rolls_back_and_auto_retries_after_storage_recovers(){
  let d=std::env::temp_dir().join(format!("endinsy-release-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();
  for game in [Game::Ds1,Game::Ds3]{
   let blocked=d.join(game.key());fs::write(&blocked,"file blocks data directory").unwrap();
   let mut x=State::for_game(game,blocked.clone());let a=x.map.arenas[0].clone();
   assert!(x.mark(a.destination,false).is_err());assert!(x.done.is_empty()&&x.undo.is_empty());assert_eq!(x.last,0);
   let before=x.map.arenas.iter().map(|a|(a.flag,false)).collect::<BTreeMap<_,_>>();let mut after=before.clone();after.insert(a.flag,true);
   x.previous=Some(before.clone());x.auto=true;
   x.accept_sample(after.clone(),vec![]);assert!(x.done.is_empty());assert_eq!(x.previous,Some(before));
   fs::remove_file(&blocked).unwrap();fs::create_dir(&blocked).unwrap();
   x.accept_sample(after.clone(),vec![]);assert_eq!(x.done,BTreeSet::from([a.destination]));assert_eq!(x.previous,Some(after));
   let mut y=State::for_game(game,blocked);y.load();assert_eq!(y.done,x.done);
  }
  fs::remove_dir_all(d).unwrap();
 }
}

#[cfg(test)]mod adversarial_release_tests{
 use super::*;
 fn root(tag:&str)->PathBuf{let p=std::env::temp_dir().join(format!("eps-adversarial-{tag}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&p).unwrap();p}
 fn sample(s:&State,won:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,won.contains(&a.destination))).collect()}
 #[test]fn restart_barrier_survives_auto_toggles_and_manual_profile_selection(){
  let d=root("barrier");for game in [Game::Ds1,Game::Ds3]{
   let mut x=State::for_game(game,d.join(game.key()));x.blocked_pid=Some(9876);x.act("auto","1").unwrap();assert_eq!(x.blocked_pid,Some(9876));
   x.act("auto","0").unwrap();assert_eq!(x.blocked_pid,Some(9876));x.act("new","").unwrap();assert_eq!(x.blocked_pid,Some(9876));
  }fs::remove_dir_all(d).unwrap();
 }
 #[test]fn manually_created_new_run_rejects_old_save_after_auto_toggle(){
  let d=root("fresh");for game in [Game::Ds1,Game::Ds3]{
   let mut x=State::for_game(game,d.join(game.key()));let id=x.map.arenas[0].destination;
   x.act("new","").unwrap();assert!(!x.auto&&x.await_fresh);
   x.act("auto","1").unwrap();x.act("auto","0").unwrap();x.act("auto","1").unwrap();assert!(x.await_fresh);
   let old=sample(&x,&[id]);x.accept_sample(old.clone(),vec![]);x.accept_sample(old,vec![]);assert!(x.await_fresh&&x.waiting&&x.previous.is_none()&&x.done.is_empty());
   let fresh=sample(&x,&[]);x.accept_sample(fresh.clone(),vec![]);x.accept_sample(fresh,vec![]);assert!(!x.await_fresh&&!x.waiting);
  }fs::remove_dir_all(d).unwrap();
 }
 #[test]fn import_is_atomic_on_storage_failure(){
  let d=root("import");let mut x=State::new(d.join("data"));fs::write(&x.data,"blocks directory").unwrap();x.character_confirmed=true;
  let id=x.map.arenas[0].destination;x.previous=Some(sample(&x,&[id]));x.pending.insert(id);
  assert!(x.act("import","").is_err());assert!(x.done.is_empty()&&x.undo.is_empty());assert_eq!(x.pending,BTreeSet::from([id]));
  fs::remove_file(&x.data).unwrap();x.act("import","").unwrap();assert!(x.done.contains(&id)&&x.pending.is_empty());let mut y=State::new(x.data.clone());y.load();assert_eq!(y.done,x.done);fs::remove_dir_all(d).unwrap();
 }
 fn http(states:&mut[State;2],current:&mut usize,assets:&Path,path:&str,body:&str)->String{
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();let request=format!("POST {path} HTTP/1.1\r\nHost: {HOST}\r\nOrigin: http://{HOST}\r\nX-Endinsy-Local: 1\r\nContent-Length: {}\r\n\r\n{body}",body.len());
  let client=std::thread::spawn(move||{let mut s=TcpStream::connect(addr).unwrap();s.write_all(request.as_bytes()).unwrap();let mut out=String::new();s.read_to_string(&mut out).unwrap();out});
  let(mut conn,_)=listener.accept().unwrap();handle(&mut conn,states,current,assets);drop(conn);client.join().unwrap()
 }
 #[test]fn stale_profile_request_rejected_before_mutating_current_run(){
  let d=root("profile-cas");let mut states=[State::new(d.join("data")),State::for_game(Game::Ds3,d.join("data3"))];let mut current=1;
  for i in [0,1]{
   states[i].act("death","10").unwrap();let old=states[i].book.active;states[i].act("new","").unwrap();let active=states[i].book.active;assert_ne!(old,active);
   let path=states[i].data.join(profiles::FILE);let bytes=fs::read(&path).unwrap();let key=states[i].game.key();let before=states[i].deaths;
   let response=http(&mut states,&mut current,&d.join("portraits"),&format!("/action/death-reset?game={key}&profile={old}"),"");assert!(response.starts_with("HTTP/1.1 409 Conflict"),"{response}");assert_eq!(states[i].deaths,before);assert_eq!(fs::read(&path).unwrap(),bytes);
   let response=http(&mut states,&mut current,&d.join("portraits"),&format!("/action/plus?game={key}&profile=0{active}"),"");assert!(response.starts_with("HTTP/1.1 400 Bad Request"));assert_eq!(states[i].deaths,before);
   let response=http(&mut states,&mut current,&d.join("portraits"),&format!("/action/death-reset?game={key}&profile={active}"),"");assert!(response.starts_with("HTTP/1.1 200 OK"));assert!(response.contains(&format!("\"game\":\"{key}\"")));assert_eq!(states[i].deaths,0);
  }fs::remove_dir_all(d).unwrap();
 }
 #[test]fn explicit_win_uses_callers_arena_and_duplicate_mark_is_noop(){
  let d=root("win-idempotency");for game in [Game::Ds1,Game::Ds3]{
   let mut x=State::for_game(game,d.join(game.key()));let a=x.map.arenas[0].destination;let b=x.map.arenas[1].destination;x.selected=b;
   x.act("win",&a.to_string()).unwrap();assert_eq!(x.done,BTreeSet::from([a]));assert_eq!(x.undo.len(),1);
   x.act("win",&a.to_string()).unwrap();assert_eq!(x.undo.len(),1);x.act("undo","").unwrap();assert!(x.done.is_empty());
  }fs::remove_dir_all(d).unwrap();
 }
 #[test]fn desired_toggle_is_idempotent_for_split_and_alternative_phases(){
  let d=root("desired");for game in [Game::Ds1,Game::Ds3]{
   let mut x=State::for_game(game,d.join(game.key()));x.mode=true;
   x.map=if game==Game::Ds1{placements::parse(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004).unwrap()}else{ds3_mapping(include_str!("../research/ds3-fixtures/620000005.txt"),620000005).unwrap()};
   let arena=x.map.arenas.iter().find(|a|!a.branches.is_empty()).unwrap().clone();let a=arena.branches[0].destination;
   x.act("toggle",&format!("{a}:1")).unwrap();let checkpoint=x.undo.len();x.act("toggle",&format!("{a}:1")).unwrap();assert_eq!(x.undo.len(),checkpoint);assert!(x.card_marked(a).unwrap());assert_eq!(x.done.len(),1);
   if game==Game::Ds3{assert!(x.card_marked(arena.destination).unwrap());}
   else{assert!(!x.card_marked(arena.branches[1].destination).unwrap());}
   x.act("toggle",&format!("{a}:0")).unwrap();let checkpoint=x.undo.len();x.act("toggle",&format!("{a}:0")).unwrap();assert_eq!(x.undo.len(),checkpoint);assert!(!x.card_marked(a).unwrap());
   assert!(x.act("toggle",&format!("{a}:2")).is_err());
  }fs::remove_dir_all(d).unwrap();
 }
 #[test]fn dlc_disabled_matches_arena_not_replacement_source(){
  let d=root("dlc");for game in [Game::Ds1,Game::Ds3]{
   let mut s=State::for_game(game,d.join(game.key()));s.mode=true;
   s.map=if game==Game::Ds1{placements::parse(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004).unwrap()}else{ds3_mapping(include_str!("../research/ds3-fixtures/620000005.txt"),620000005).unwrap()};
   let mismatch=s.map.arenas.iter().filter(|a|dlc_for(game,a.destination)!=dlc_for(game,a.first.source)).count();
   assert!(mismatch>0,"fixture must include shuffled DLC source");
   s.show_dlc=false;let json=s.view();assert!(!json.split("\"cards\":[").nth(1).unwrap().contains("\"dlc\":true"),"DLC card still visible with filter disabled");
  }fs::remove_dir_all(d).unwrap();
 }
}

#[cfg(test)]mod qa_legacy_strict_tests{
 use super::*;
 #[test]fn corrupt_legacy_is_not_migrated(){
  for (i,bad) in ["0\n0\noops\n1\n1\n0\n\n1810800\n\n1810800","0\n0\n7\n2\n1\n0\n\n1810800\n\n1810800","0\n0\n7\n1\n1\n0\n\n1810800,oops\n\n1810800","0\n0\n7\n1\n1\n0\n\n1810800,999999\n\n1810800"].iter().enumerate(){
   let d=std::env::temp_dir().join(format!("eps-legacy-strict-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),i));fs::create_dir_all(&d).unwrap();fs::write(d.join("settings.txt"),bad).unwrap();let mut s=State::new(d.clone());s.load();assert_eq!(s.load_block,Some(LoadBlock::InvalidSettings));assert!(!d.join(profiles::FILE).exists());assert_eq!(fs::read_to_string(d.join("settings.txt")).unwrap(),*bad);fs::remove_dir_all(d).unwrap();
  }
 }
 #[test]fn valid_missing_log_retains_ds1_final_branch(){let v=vec!["1","610000004","7","1","1","0","missing","1510800","1510811","1510811"];let (_,done,branches,last)=State::legacy_progress(Game::Ds1,&v).unwrap();assert_eq!(done,BTreeSet::from([1510800]));assert_eq!(branches,BTreeSet::from([1510811]));assert_eq!(last,1510811);}
}

#[cfg(test)]mod timer_finish_qa{
 use super::*;
 fn setup(game:Game)->State{
  let dir=std::env::temp_dir().join(format!("eps-timer-ui-{game:?}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let mut s=State::for_game(game,dir);
  s.act("character/create",&format!("{}:0\tTimer QA",game.key())).unwrap();
  s.timer=Some(crate::run_timer::Timer::new(s.data.join("timer"),profiles::atomic_write));s
 }
 fn final_id(game:Game)->u32{if game==Game::Ds1{1800800}else{4100800}}
 fn sample(s:&State,wins:&[u32])->BTreeMap<u32,bool>{s.map.arenas.iter().map(|a|(a.flag,wins.contains(&a.destination))).collect()}
 #[test]fn new_run_zeroes_clock_and_keeps_previous_attempt_on_both_games(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();
   s.timer_observe(false,true,n);s.timer_observe(false,true,n+Duration::from_secs(8));assert!(s.timer_view().contains("\"elapsed\":0"));
   s.timer_observe(true,true,n+Duration::from_secs(9));s.mark(final_id(game),false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(10));
   s.new_run().unwrap();s.timer_observe(false,false,n+Duration::from_secs(11));let v=s.timer_view();assert!(v.contains("\"elapsed\":0")&&v.contains("\"comparisonTime\":1000")&&v.contains("\"completed\":0"),"{v}");
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn ordinary_goal_final_only_and_scope_versioned(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let (scope,category,goals)=s.timer_context();
   assert_eq!(goals,BTreeSet::from([final_id(game)]));assert!(scope.unwrap().ends_with("-g2"));assert!(category.ends_with("-g2"));
   s.show_dlc=false;assert_eq!(s.timer_context().2,goals);s.mode=true;
   let (scope,category,goals)=s.timer_context();assert!(!scope.unwrap().ends_with("-g2"));assert!(!category.ends_with("-g2"));assert_eq!(goals,s.map.arenas.iter().map(|a|a.destination).collect());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn final_split_freezes_without_optional_bosses_and_manual_undo_invalidates(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();let goal=final_id(game);
   s.timer_observe(true,true,n);s.mark(goal,false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(1));
   let v=s.timer_view();assert!(v.contains("\"status\":\"finished\"")&&v.contains("\"elapsed\":1000")&&v.contains("\"goal\":1")&&v.contains("\"best\":1000"));assert!(v.contains(&format!("\"id\":{goal}")));assert!(v.contains(&format!("\"splitNames\":{{\"{goal}\":{{\"ru\":")));assert!(v.contains(if game==Game::Ds1{"Gwyn, Lord of Cinder"}else{"Soul of Cinder"}));
   s.timer_observe(true,true,n+Duration::from_secs(2));assert!(s.timer_view().contains("\"elapsed\":1000"));
   s.act("undo","").unwrap();s.timer_observe(true,false,n+Duration::from_secs(3));let v=s.timer_view();assert!(v.contains("\"partial\":true")&&v.contains("\"best\":null"));assert!(!v.contains(&format!("\"id\":{goal}")));
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn switch_profiles_and_manual_win_never_record(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();let a=s.book.scope().unwrap();let orig=s.timer_context().0.unwrap();
   s.timer_observe(true,true,n);s.timer_observe(true,true,n+Duration::from_secs(1));
   s.act("character/create",&format!("{}:0\tOther",game.key())).unwrap();s.timer_observe(false,false,n+Duration::from_secs(2));assert_ne!(orig,s.timer_context().0.unwrap());
   s.mark(final_id(game),false).unwrap();s.timer_observe(false,false,n+Duration::from_secs(3));let v=s.timer_view();assert!(v.contains("\"status\":\"finished\"")&&v.contains("\"partial\":true")&&v.contains("\"best\":null"));
   s.act("character/select",&format!("{}:{}\t0",game.key(),a.id)).unwrap();s.timer_observe(false,false,n+Duration::from_secs(4));assert_eq!(orig,s.timer_context().0.unwrap());assert!(s.timer_view().contains("\"elapsed\":1000"));assert!(s.done.is_empty());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn shuffled_phases_share_one_split_and_random_finish_requires_all_destinations(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let m=if game==Game::Ds1{placements::parse(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004).unwrap()}else{ds3_mapping(include_str!("../research/ds3-fixtures/620000005.txt"),620000005).unwrap()};
   s.select_mapping(true,m,PathBuf::new(),false).unwrap();let (_,_,goals)=s.timer_context();
   let a=s.map.arenas.iter().find(|a|!a.branches.is_empty()).unwrap();let dest=a.destination;let branch=a.branches[0].destination;
   let n=Instant::now();s.timer_observe(true,true,n);s.mark(dest,false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(1));
   s.mark(branch,false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(2));assert_eq!(s.done.len(),1);
   let v=s.timer_view();assert_eq!(v.matches("\"ms\":").count(),1);assert!(v.contains("\"status\":\"running\""));
   let mut ms=2000;for id in goals.iter().copied().filter(|id|*id!=dest){ms+=500;s.mark(id,false).unwrap();s.timer_observe(true,true,n+Duration::from_millis(ms));}
   let v=s.timer_view();assert!(v.contains("\"status\":\"finished\""));assert_eq!(v.matches("\"ms\":").count(),goals.len());assert!(v.contains(&format!("\"elapsed\":{ms}")));
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn timer_goal_options_are_canonical_and_custom_goal_freezes_record(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();let base=s.timer_context().0.unwrap();let options=s.timer_options();let id=*options.allowed.iter().find(|id|**id!=final_id(game)).unwrap();
   assert_eq!(options.default,"final");assert_eq!(options.allowed.len(),if game==Game::Ds1{26}else{25});assert!(options.presets.contains_key("final"));
   s.timer_observe(false,false,n);let defaults=s.timer_goals_view().unwrap();assert!(defaults.contains("\"kind\":\"final\"")&&defaults.contains("\"locked\":false"));
   assert!(s.timer_goals_action(&base,"custom",&BTreeSet::from([u32::MAX])).is_err());
   let configured=s.timer_goals_action(&base,"custom",&BTreeSet::from([id])).unwrap();assert!(configured.contains("\"kind\":\"custom\"")&&configured.contains(&format!("\"goals\":[{id}]")));
   assert!(s.timer_goals_action(&base,"all",&BTreeSet::new()).is_err());
   s.timer_observe(true,true,n+Duration::from_secs(1));s.mark(id,false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(2));
   let v=s.timer_view();assert!(v.contains("\"status\":\"finished\"")&&v.contains("\"goalKind\":\"custom\"")&&v.contains("\"goal\":1"));
   assert!(!s.done.contains(&final_id(game)));
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn random_goal_items_name_original_arenas_not_spoiler_replacements(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let m=if game==Game::Ds1{placements::parse(include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000004).unwrap()}else{ds3_mapping(include_str!("../research/ds3-fixtures/620000005.txt"),620000005).unwrap()};
   let different=m.arenas.iter().find(|a|names_for(game,a.destination,false).2!=names_for(game,a.first.source,true).2).unwrap();
   let id=different.destination;let (_,ru,en)=names_for(game,id,false);
   s.select_mapping(true,m,PathBuf::new(),false).unwrap();s.timer_observe(false,false,Instant::now());
   assert_eq!(s.timer_options().default,"all");assert!(!s.timer_options().presets.contains_key("final"));
   let v=s.timer_goals_view().unwrap();assert!(v.contains(&format!("{{\"id\":{id},\"ru\":{},\"en\":{}}}",json(ru),json(en))));
   let n=Instant::now();s.timer_observe(true,true,n);s.mark(id,false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(1));let v=s.timer_view();assert!(v.contains("\"arenaMode\":true")&&v.contains("\"deltaBasis\":\"pace\"")&&v.contains(&format!("Arena: {en}")),"{v}");
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 // The old Timer can remain in memory after a failed goal-plan resolution.
 // New Run must never label a different character's timer as the previous attempt.
 #[test]fn qa_new_run_does_not_link_stale_timer_from_other_character(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();
   s.timer_observe(true,true,n);s.timer_observe(true,true,n+Duration::from_secs(1));
   s.act("character/create",&format!("{}:0\tOther",game.key())).unwrap();
   let b=s.timer_context().0.unwrap();let corrupt=s.data.join("timer").join(format!("run-{b}.txt"));fs::write(&corrupt,"invalid timer").unwrap();
   s.timer_observe(false,false,n+Duration::from_secs(2));assert!(s.timer_view().contains("\"status\":\"error\""));
   s.new_run().unwrap();s.timer_observe(false,false,n+Duration::from_secs(3));let v=s.timer_view();
   assert!(v.contains("\"comparison\":\"previous\"")&&v.contains("\"comparisonTime\":null"),"stale previous: {v}");
   assert_eq!(fs::read_to_string(corrupt).unwrap(),"invalid timer");
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 fn fail_previous_write(path:&Path,data:&[u8])->std::io::Result<()>{
  if path.file_name().unwrap().to_string_lossy().starts_with("previous-"){return Err(std::io::Error::other("simulated previous file write failure"))}
  profiles::atomic_write(path,data)
 }
 #[test]fn qa_failed_previous_snapshot_never_resets_progress(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();
   s.timer=Some(crate::run_timer::Timer::new(s.data.join("timer"),fail_previous_write));
   s.timer_observe(true,true,n);s.mark(final_id(game),false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(1));assert!(s.timer_view().contains("\"best\":1000"));
   let old=s.book.active;let bytes=fs::read(s.data.join(profiles::FILE)).unwrap();let done=s.done.clone();
   assert!(s.new_run().is_err());assert_eq!(old,s.book.active);assert_eq!(done,s.done);assert_eq!(bytes,fs::read(s.data.join(profiles::FILE)).unwrap());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn qa_actual_randomizer_seeds_previous_pace_order_and_pb_separation(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let folder=s.data.join("fixture-logs");fs::create_dir_all(&folder).unwrap();
   let (seed_a,log_a,seed_b,log_b)=if game==Game::Ds1{(610000004,include_str!("../research/fixtures/synthetic_log_610000004_1.txt"),610000002,include_str!("../research/fixtures/synthetic_log_610000002_1.txt"))}else{(620000005,include_str!("../research/ds3-fixtures/620000005.txt"),620000003,include_str!("../research/ds3-fixtures/620000003.txt"))};
   let a_path=folder.join(format!("a_log_{seed_a}_1.txt"));fs::write(&a_path,log_a).unwrap();s.act("folder",folder.to_str().unwrap()).unwrap();assert_eq!(s.map.seed,seed_a);
   let goals=s.timer_context().2;let first=*goals.iter().next().unwrap();let last=*goals.iter().next_back().unwrap();let n=Instant::now();
   s.timer_observe(false,true,n);s.timer_observe(false,true,n+Duration::from_secs(10));assert!(s.timer_view().contains("\"elapsed\":0"));
   s.previous=Some(sample(&s,&[]));s.timer_observe(true,true,n+Duration::from_secs(11));
   let mut done=Vec::new();let mut ms=11000;for id in goals.iter().copied(){done.push(id);ms+=500;s.accept_sample(sample(&s,&done),vec![]);s.timer_observe(true,true,n+Duration::from_millis(ms));}
   let total=goals.len() as u64*500;let old=s.timer_view();assert!(old.contains(&format!("\"best\":{total}"))&&old.contains("\"status\":\"finished\""),"{old}");
   std::thread::sleep(Duration::from_millis(15));let b_path=folder.join(format!("b_log_{seed_b}_2.txt"));fs::write(&b_path,log_b).unwrap();
   s.new_run().unwrap();assert_eq!(s.map.seed,seed_b);assert_eq!(s.timer_context().2,goals);assert!(s.done.is_empty());
   s.timer_observe(false,false,n+Duration::from_millis(ms+500));let v=s.timer_view();assert!(v.contains("\"comparison\":\"previous\"")&&v.contains(&format!("\"comparisonTime\":{total}"))&&v.contains("\"best\":null")&&v.contains("\"elapsed\":0"),"{v}");
   s.await_fresh=false;s.previous=Some(sample(&s,&[]));s.timer_observe(true,true,n+Duration::from_millis(ms+1000));
   s.accept_sample(sample(&s,&[last]),vec![]);s.timer_observe(true,true,n+Duration::from_millis(ms+2000));
   let v=s.timer_view();assert!(v.contains("\"delta\":500,\"goalOrdinal\":1")&&v.contains(&format!("\"id\":{last}"))&&v.contains("\"best\":null"),"{v}");
   s.accept_sample(sample(&s,&[last,first]),vec![]);s.timer_observe(true,true,n+Duration::from_millis(ms+2250));let v=s.timer_view();assert!(v.contains("\"delta\":250,\"goalOrdinal\":2"),"{v}");
   s.new_run().unwrap();s.timer_observe(false,false,n+Duration::from_millis(ms+3000));let v=s.timer_view();assert!(v.contains("\"comparisonTime\":1250")&&v.contains("\"best\":null"),"{v}");
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn qa_profile_commit_failure_removes_only_staged_reference(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);let n=Instant::now();s.timer_observe(true,true,n);
   s.mark(final_id(game),false).unwrap();s.timer_observe(true,true,n+Duration::from_secs(1));
   let old=s.book.active;let expected=s.book.runs.keys().max().copied().unwrap()+1;let oldbase=s.timer_context().0.unwrap();let (_,tail)=oldbase.split_once('-').unwrap();
   let mark=s.data.join("timer").join(format!("previous-{expected}-{tail}.txt"));
   let file=s.data.join(profiles::FILE);let backup=s.data.join("qa-profile-backup");fs::rename(&file,&backup).unwrap();fs::create_dir(&file).unwrap();
   assert!(s.new_run().is_err());assert_eq!(s.book.active,old);assert!(s.done.contains(&final_id(game)));assert!(!mark.exists(),"uncommitted previous reference leaked");
   fs::remove_dir(&file).unwrap();fs::rename(&backup,&file).unwrap();
   s.new_run().unwrap();assert_ne!(s.book.active,old);assert!(mark.is_file());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn no_clock_without_world_and_unimported_flags_disqualify(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);s.auto=true;s.character_confirmed=true;s.waiting=false;s.previous=Some(sample(&s,&[]));
   assert!(!s.timer_live());s.timer_world=Some((1,2));assert!(s.timer_live());
   let id=s.map.arenas[0].destination;s.previous=Some(sample(&s,&[id]));assert!(s.timer_live());s.timer_sync(true);assert!(s.timer_view().contains("\"partial\":true"));
   s.mark(id,false).unwrap();assert!(s.timer_live());s.connection_lost("title");assert!(!s.timer_live());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
}

#[cfg(test)]mod auto_death_integration_tests{
 use super::*;
 fn setup(game:Game)->State{
  let dir=std::env::temp_dir().join(format!("eps-deaths-{game:?}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let mut s=State::for_game(game,dir);
  s.act("character/create",&format!("{}:0\tQA",game.key())).unwrap();s
 }
 fn ready(s:&mut State){s.auto=true;s.waiting=false;s.character_confirmed=true;s.timer_world=Some((11,22));s.previous=Some(s.map.arenas.iter().map(|a|(a.flag,false)).collect());}
 fn native(s:&mut State,token:(u64,u64),count:u32){let sample=s.death_sample_key(token,count);s.observe_deaths(sample);}
 #[test]fn no_historic_deaths_or_menu_profile_jump_and_manual_corrections(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);s.act("death","7").unwrap();s.act("death-mode","1").unwrap();assert!(s.view().contains("\"deathAuto\":true"));
   native(&mut s,(11,22),50);native(&mut s,(11,22),50);assert!(!s.death_counter.ready()&&s.deaths==7);
   ready(&mut s);native(&mut s,(11,22),50);native(&mut s,(11,22),50);assert!(s.death_counter.ready()&&s.deaths==7);
   native(&mut s,(11,22),51);assert_eq!(s.deaths,7);native(&mut s,(11,22),51);native(&mut s,(11,22),51);assert_eq!(s.deaths,8);
   s.connection_lost("title");native(&mut s,(11,22),60);assert!(!s.death_counter.ready());ready(&mut s);native(&mut s,(11,22),60);native(&mut s,(11,22),60);assert_eq!(s.deaths,8);
   native(&mut s,(33,44),61);native(&mut s,(33,44),61);assert_eq!(s.deaths,8);
   s.act("plus","").unwrap();assert_eq!(s.deaths,9);native(&mut s,(33,44),62);native(&mut s,(33,44),62);assert_eq!(s.deaths,9);
   native(&mut s,(33,44),63);native(&mut s,(33,44),63);assert_eq!(s.deaths,10);
   let a=s.book.scope().unwrap();s.act("character/create",&format!("{}:0\tOther",game.key())).unwrap();assert_eq!(s.deaths,0);assert!(!s.death_counter.ready());
   ready(&mut s);native(&mut s,(11,22),200);native(&mut s,(11,22),200);assert_eq!(s.deaths,0);
   s.act("character/select",&format!("{}:{}\t0",game.key(),a.id)).unwrap();assert_eq!(s.deaths,10);assert!(!s.death_counter.ready());
   let mut loaded=State::for_game(game,s.data.clone());loaded.load();assert!(loaded.death_counter.enabled()&&!loaded.death_counter.ready());assert_eq!(loaded.deaths,10);
   s.act("death-mode","0").unwrap();assert!(!s.death_counter.enabled());ready(&mut s);native(&mut s,(11,22),300);native(&mut s,(11,22),301);assert_eq!(s.deaths,10);
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn automatic_new_run_keeps_deaths_without_synthetic_increment(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);s.act("death","12").unwrap();s.act("death-mode","1").unwrap();ready(&mut s);native(&mut s,(11,22),50);native(&mut s,(11,22),50);
   s.new_run().unwrap();assert_eq!(s.deaths,12);assert!(!s.death_counter.ready());assert!(s.await_fresh);
   s.act("death-mode","0").unwrap();s.new_run().unwrap();assert_eq!(s.deaths,13);
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn failed_death_save_rolls_back_classifier_and_retries_once(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);s.act("death-mode","1").unwrap();ready(&mut s);native(&mut s,(11,22),10);native(&mut s,(11,22),10);native(&mut s,(11,22),11);
   let file=s.data.join(profiles::FILE);let backup=s.data.join("qa-deaths-backup");let bytes=fs::read(&file).unwrap();fs::rename(&file,&backup).unwrap();fs::create_dir(&file).unwrap();
   native(&mut s,(11,22),11);assert_eq!(s.deaths,0);assert_eq!(fs::read(&backup).unwrap(),bytes);
   fs::remove_dir(&file).unwrap();fs::rename(&backup,&file).unwrap();
   // A storage gap deliberately invalidates timer_world; a real next good
   // native poll reestablishes it before feeding its death sample.
   s.timer_world=Some((11,22));
   native(&mut s,(11,22),11);native(&mut s,(11,22),11);assert_eq!(s.deaths,1);
   fs::remove_dir_all(s.data).unwrap();
  }
 }
 #[test]fn disabled_and_fresh_unconfirmed_profiles_reject_native_sample(){
  for game in [Game::Ds1,Game::Ds3]{
   let mut s=setup(game);s.act("death-mode","1").unwrap();ready(&mut s);s.character_confirmed=false;
   assert!(s.death_sample_key((11,22),2).is_none());
   s.character_confirmed=true;s.await_fresh=true;assert!(s.death_sample_key((11,22),2).is_none());
   s.await_fresh=false;s.seed_changed=true;assert!(s.death_sample_key((11,22),2).is_none());
   s.seed_changed=false;s.act("death-mode","0").unwrap();assert!(s.death_sample_key((11,22),2).is_none());
   fs::remove_dir_all(s.data).unwrap();
  }
 }
}

#[cfg(test)]mod socket_mode_regression_0622{
 use super::*;
 #[test]fn inherited_nonblocking_socket_accepts_delayed_http_headers(){
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap();
  let mut client=TcpStream::connect(address).unwrap();let(mut stream,_)=listener.accept().unwrap();
  // Emulate Windows accept() inheritance on platforms that do not inherit it.
  stream.set_nonblocking(true).unwrap();
  let sender=std::thread::spawn(move||{std::thread::sleep(Duration::from_millis(100));write!(client,"GET /state/ds1 HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\n\r\n").unwrap();});
  let req=prepare_request(&mut stream).expect("valid delayed headers must not be dropped");
  assert_eq!(req.path,"/state/ds1");assert_eq!(req.method,"GET");sender.join().unwrap();
 }
}

#[cfg(test)]#[path="deep_release_audit.rs"]mod deep_release_audit;

#[cfg(test)]mod security_bounded_file_regression{
 use super::*;
 fn root(label:&str)->PathBuf{let p=std::env::temp_dir().join(format!("eps-security-bounds-{label}-{}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
 fn log(name:&str)->String{
  let mut s=String::from("Options and seed: seed:1\n-- Boss placements\n");
  for (n,id) in placements::ARENAS.iter().map(|a|a.0).chain([1510801,1510811]).enumerate(){let boss=if n==0{name}else{"Boss"};s.push_str(&format!("Replacing Boss (#{id}) in Place: {boss} (#{id}) from Place\n"))}s
 }
 #[test]fn overlong_log_name_rejected_without_poisoning_existing_book(){let p=root("long-name");let q=p.join("synthetic.txt");let mut s=State::new(p.clone());s.save().unwrap();let before=fs::read(p.join(profiles::FILE)).unwrap();let old=s.book.active;
  for name in ["X".repeat(32769),"é".repeat(16385)]{fs::write(&q,log(&name)).unwrap();assert!(s.act("folder",q.to_str().unwrap()).is_err());assert_eq!(s.book.active,old);assert_eq!(fs::read(p.join(profiles::FILE)).unwrap(),before);}
  let mut t=State::new(p.clone());t.load();assert!(t.load_block.is_none());assert_eq!(t.book.active,old);fs::remove_dir_all(p).unwrap();}
 #[test]fn maximum_persistable_name_roundtrips_and_encoder_rechecks(){let p=root("name-boundary");let q=p.join("synthetic.txt");fs::write(&q,log(&"X".repeat(32768))).unwrap();let mut s=State::new(p.clone());s.save().unwrap();s.act("folder",q.to_str().unwrap()).unwrap();let mut t=State::new(p.clone());t.load();assert!(t.load_block.is_none());assert_eq!(t.map.arenas[0].first.name.len(),32768);
  let mut book=t.book.clone();let active=book.active;book.runs.get_mut(&active).unwrap().map.arenas[0].first.name.push('X');assert!(profiles::encode(t.game,&book,&t.prefs(t.folder.clone())).is_err());assert!(profiles::encode(t.game,&t.book,&t.prefs(PathBuf::from("x".repeat(32769)))).is_err());fs::remove_dir_all(p).unwrap();}
 #[test]fn oversized_legacy_protected_without_unbounded_recovery_copy(){let p=root("legacy");let q=p.join("settings.txt");fs::File::create(&q).unwrap().set_len(64*1024*1024).unwrap();let mut s=State::new(p.clone());s.load();assert_eq!(s.load_block,Some(LoadBlock::InvalidSettings));assert!(s.backup_blocked_settings().is_err());assert!(s.new_run().is_err());assert_eq!(fs::metadata(&q).unwrap().len(),64*1024*1024);assert_eq!(fs::read_dir(&p).unwrap().count(),1);fs::remove_dir_all(p).unwrap();}
 #[test]fn oversized_history_cannot_be_archived_or_reset_invisibly(){let p=root("history");let q=p.join(profiles::FILE);fs::File::create(&q).unwrap().set_len(profiles::CAP as u64+1).unwrap();let mut s=State::new(p.clone());s.load();assert_eq!(s.load_block,Some(LoadBlock::InvalidProfiles));assert!(s.backup_blocked_settings().is_err());assert!(s.new_run().is_err());assert_eq!(fs::metadata(&q).unwrap().len(),profiles::CAP as u64+1);assert_eq!(fs::read_dir(&p).unwrap().count(),1);fs::remove_dir_all(p).unwrap();}
 #[test]fn local_reader_caps_exact_boundary_and_utf8(){let p=root("reader");let q=p.join("test");fs::write(&q,b"1234").unwrap();assert_eq!(endinsy_pixel_souls::read_bounded(&q,4).unwrap(),b"1234");assert!(endinsy_pixel_souls::read_bounded(&q,3).is_err());assert!(endinsy_pixel_souls::read_bounded(&p,32).is_err());fs::write(&q,[0xff]).unwrap();assert!(endinsy_pixel_souls::read_bounded_text(&q,4).is_err());fs::remove_dir_all(p).unwrap();}
 #[test]fn malformed_pending_legacy_is_rejected_without_mutation(){let p=root("pending");let q=p.join("legacy-unresolved.txt");fs::File::create(&q).unwrap().set_len(profiles::LEGACY_CAP as u64+1).unwrap();let s=State::new(p.clone());assert!(s.legacy_pending_run(&vanilla_for(Game::Ds1),&p).is_err());assert_eq!(fs::metadata(&q).unwrap().len(),profiles::LEGACY_CAP as u64+1);fs::remove_dir_all(p).unwrap();}
}

#[cfg(test)]#[path="post_release_audit.rs"]mod post_release_audit;

#[cfg(test)]mod global_shutdown_tests{
 use super::*;
 fn root()->PathBuf{std::env::temp_dir().join(format!("eps-global-stop-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))}
 fn states(root:&Path)->[State;2]{[State::new(root.join("data")),State::for_game(Game::Ds3,root.join("data-ds3"))]}
 #[test]fn both_profiles_saved_before_peer_and_stop(){
  let r=root();let mut st=states(&r);st[0].deaths=3;st[1].deaths=8;
  assert_eq!(global_stop(&mut st,||{
   assert_eq!(profiles::read(&r.join("data"),Game::Ds1).unwrap().unwrap().0.runs.values().next().unwrap().deaths,3);
   assert_eq!(profiles::read(&r.join("data-ds3"),Game::Ds3).unwrap().unwrap().0.runs.values().next().unwrap().deaths,8);
   Ok("accepted")
  }).unwrap(),"accepted");
  assert!(st.iter().all(|s|s.stop));fs::remove_dir_all(r).unwrap();
 }
 #[test]fn failed_disk_never_contacts_peer_or_stops(){
  let r=root();let mut st=states(&r);fs::create_dir_all(&r).unwrap();fs::write(&st[1].data,b"blocked").unwrap();
  assert!(global_stop(&mut st,||panic!("must not send shutdown")).is_err());assert!(st.iter().all(|s|!s.stop));fs::remove_dir_all(r).unwrap();
 }
 #[test]fn failed_peer_never_stops_either_ds_state(){
  let r=root();let mut st=states(&r);assert!(global_stop(&mut st,||Err("peer failed".into())).is_err());assert!(st.iter().all(|s|!s.stop));fs::remove_dir_all(r).unwrap();
 }
 fn read_request(s:&mut TcpStream)->String{let mut buf=Vec::new();let mut b=[0];s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();while !buf.ends_with(b"\r\n\r\n"){s.read_exact(&mut b).unwrap();buf.push(b[0]);}String::from_utf8(buf).unwrap()}
 fn reply(s:&mut TcpStream,code:&str,b:&str){write!(s,"HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",b.len()).unwrap();}
 #[test]fn peer_handshake_only_stops_identified_service(){
  let l=TcpListener::bind("127.0.0.1:0").unwrap();let a=l.local_addr().unwrap();
  let worker=std::thread::spawn(move||{let(mut s,_)=l.accept().unwrap();assert!(read_request(&mut s).starts_with("GET /live/shutdown-capability"));reply(&mut s,"200 OK","EPS-ER-SHUTDOWN-V1");drop(s);let(mut s,_)=l.accept().unwrap();let q=read_request(&mut s);assert!(q.starts_with("POST /live/shutdown-all"));assert!(q.contains("Origin: http://127.0.0.1:17848"));assert!(q.contains("X-Endinsy-Local: 1"));reply(&mut s,"200 OK","EPS-ER-SHUTDOWN-ACCEPTED");});
  assert_eq!(stop_er(a).unwrap(),"accepted");worker.join().unwrap();
 }
 #[test]fn peer_foreign_service_only_receives_probe(){
  let l=TcpListener::bind("127.0.0.1:0").unwrap();let a=l.local_addr().unwrap();
  let worker=std::thread::spawn(move||{let(mut s,_)=l.accept().unwrap();assert!(read_request(&mut s).starts_with("GET "));reply(&mut s,"200 OK","Other service");drop(s);l.set_nonblocking(true).unwrap();std::thread::sleep(Duration::from_millis(50));assert!(l.accept().is_err());});
  assert!(stop_er(a).is_err());worker.join().unwrap();
 }
 #[test]fn global_stop_origin_checks_do_not_touch_live_server(){
  for (origin,expected) in [("",403),("Origin: https://example.test\r\n",403),("Origin: http://127.0.0.1:17848\r\n",403),("Origin: http://127.0.0.1:17847\r\n",400)]{
   let r=root();let mut st=states(&r);let l=TcpListener::bind("127.0.0.1:0").unwrap();let mut client=TcpStream::connect(l.local_addr().unwrap()).unwrap();
   write!(client,"POST /action/shutdown-all?bad HTTP/1.1\r\nHost: {HOST}\r\nX-Endinsy-Local: 1\r\n{origin}Content-Length: 0\r\n\r\n").unwrap();
   let(mut socket,_)=l.accept().unwrap();handle(&mut socket,&mut st,&mut 0,&r);drop(socket);let mut output=String::new();client.read_to_string(&mut output).unwrap();assert!(output.starts_with(&format!("HTTP/1.1 {expected}")));assert!(st.iter().all(|s|!s.stop));
  }
 }
}
