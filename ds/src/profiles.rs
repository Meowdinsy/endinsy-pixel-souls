//! Versioned, per-game run history. The legacy settings file stays untouched.
//! Each record stores the actual numeric mapping, not a path or just a seed.
use super::{Game, Mapping, Arena, Placement, vanilla_for, ds3};
use crate::identity::Binding;
use std::{collections::{BTreeMap,BTreeSet}, fs, io::Write, path::{Path,PathBuf}};
use endinsy_pixel_souls::sha256;

pub(super) const FILE:&str="profiles-v1.txt";
const MAGIC:&str="ENDINSY_DS_PROFILES_V3";
// V4 adds pending fresh-run IDs only while a barrier exists. Empty pending
// sets retain V3 wire format, so ordinary history is not migrated needlessly.
const FRESH_MAGIC:&str="ENDINSY_DS_PROFILES_V4";
const V2_MAGIC:&str="ENDINSY_DS_PROFILES_V2";
const OLD_MAGIC:&str="ENDINSY_DS_PROFILES_V1";
pub(super) const CAP:usize=32*1024*1024;
pub(super) const LEGACY_CAP:usize=256*1024;

#[derive(Clone,Debug)]
pub(super) struct Run{pub mode:bool,pub map:Mapping,pub done:BTreeSet<u32>,pub branches:BTreeSet<u32>,pub last:u32,pub deaths:u32}
impl Run{
 pub fn blank(mode:bool,map:Mapping,deaths:u32)->Self{Self{mode,map,done:BTreeSet::new(),branches:BTreeSet::new(),last:0,deaths}}
 pub fn fingerprint(&self,game:Game)->String{fingerprint(game,self.mode,&self.map)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(super) struct CharacterScope{pub id:u64,pub cycle:u32}
#[derive(Clone,Debug,Default)]
pub(super) struct Book{pub active:u64,pub last_random:u64,pub last_vanilla:u64,pub pending_legacy:bool,pub runs:BTreeMap<u64,Run>,pub characters:BTreeMap<u64,String>,pub scopes:BTreeMap<u64,CharacterScope>,pub imports:BTreeSet<CharacterScope>,pub bindings:BTreeMap<u64,Binding>,pub fresh:BTreeSet<u64>}
pub(super) fn valid_name(name:&str)->bool{!name.trim().is_empty()&&name.chars().count()<=64&&!name.chars().any(char::is_control)}

impl Book{
 pub fn append(&mut self,run:Run)->Result<u64,String>{let id=self.runs.keys().next_back().copied().unwrap_or(0).checked_add(1).ok_or("Too many history entries")?;self.runs.insert(id,run);Ok(id)}
 pub fn select(&mut self,id:u64)->Result<(),String>{let r=self.runs.get(&id).ok_or("Unknown history entry")?;self.active=id;if r.mode{self.last_random=id}else{self.last_vanilla=id}Ok(())}
 pub fn latest_fingerprint(&self,game:Game,fp:&str)->Option<u64>{self.runs.iter().rev().find(|(_,r)|r.fingerprint(game)==fp).map(|(&id,_)|id)}
 pub fn new_character(&mut self,name:String)->Result<u64,String>{if !valid_name(&name){return Err("Invalid character name".into());}let id=self.characters.keys().next_back().copied().unwrap_or(0).checked_add(1).ok_or("Too many characters")?;self.characters.insert(id,name);Ok(id)}
 pub fn latest_scope(&self,scope:CharacterScope)->Option<u64>{self.scopes.iter().rev().find(|(_,s)|**s==scope).map(|(&n,_)|n)}
 pub fn latest_legacy(&self)->Option<u64>{self.runs.iter().rev().find(|(id,r)|!r.mode&&!self.scopes.contains_key(id)).map(|(&n,_)|n)}
 pub fn scope(&self)->Option<CharacterScope>{self.scopes.get(&self.active).copied()}
 pub fn assign(&mut self,run:u64,scope:CharacterScope)->Result<(),String>{if !self.characters.contains_key(&scope.id)||scope.cycle>999||!self.runs.get(&run).is_some_and(|r|!r.mode){return Err("Invalid character scope".into())}self.scopes.insert(run,scope);Ok(())}
}
#[derive(Clone,Debug)]
pub(super) struct Prefs{pub folder:PathBuf,pub show_deaths:bool,pub show_dlc:bool,pub lang:bool}

/// Canonical factual layout identity. Ignore log filename/timestamp, row order,
/// presentation names and the historical `observed` metadata. The seed, mode,
/// game, arena completion flag and each destination/source identity are bound.
pub(super) fn fingerprint(game:Game,mode:bool,map:&Mapping)->String{
 let mut rows:Vec<_>=map.arenas.iter().flat_map(|a|std::iter::once((a.destination,a.flag,a.first.destination,a.first.source)).chain(a.branches.iter().map(|b|(a.destination,a.flag,b.destination,b.source)))).collect();rows.sort_unstable();
 let mut s=format!("endinsy-ds-layout-v1\n{}\n{}\n{}\n",game.key(),mode as u8,map.seed);
 for (g,f,d,src) in rows{s.push_str(&format!("{g}\t{f}\t{d}\t{src}\n"));}
 sha256::hex(s.as_bytes())
}
fn hex_text(s:&str)->String{s.as_bytes().iter().map(|b|format!("{b:02x}")).collect()}
fn unhex_text(s:&str)->Result<String,String>{if s.len()%2!=0||s.len()>65536||!s.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid text field".into())}let mut b=Vec::with_capacity(s.len()/2);for i in (0..s.len()).step_by(2){b.push(u8::from_str_radix(&s[i..i+2],16).map_err(|_|"Invalid hex")?)}String::from_utf8(b).map_err(|_|"Invalid UTF-8".into())}
fn number<T:std::str::FromStr>(s:&str)->Result<T,String>{s.parse().map_err(|_|"Invalid number".into())}
fn boolean(s:&str)->Result<bool,String>{match s{"0"=>Ok(false),"1"=>Ok(true),_=>Err("Invalid boolean".into())}}
fn csv(set:&BTreeSet<u32>)->String{set.iter().map(u32::to_string).collect::<Vec<_>>().join(",")}
fn read_csv(s:&str)->Result<BTreeSet<u32>,String>{let mut out=BTreeSet::new();if !s.is_empty(){for n in s.split(','){if !out.insert(number(n)?){return Err("Duplicate progress ID".into())}}}Ok(out)}
fn valid_run(game:Game,r:&Run)->bool{
 let vanilla=vanilla_for(game);if (!r.mode&&r.map.seed!=0)||r.deaths>999999||r.map.arenas.len()!=vanilla.arenas.len(){return false;}
 let mut allowed:BTreeSet<u32>=vanilla.arenas.iter().map(|a|a.destination).collect();
 if r.mode{if game==Game::Ds1{allowed.extend([1510801,1510811]);}else{allowed.extend(ds3::ARENAS.iter().filter_map(|a|a.2));}}
 let mut dests=BTreeSet::new();let mut srcs=BTreeSet::new();
 for a in &r.map.arenas{
  let Some(v)=vanilla.arenas.iter().find(|v|v.destination==a.destination)else{return false;};
  if !dests.insert(a.destination)||a.flag!=v.flag||a.first.destination!=a.destination||!allowed.contains(&a.first.source)||a.first.name.is_empty()||a.first.name.len()>endinsy_pixel_souls::placements::MAX_NAME_BYTES||(!r.mode&&a.first.source!=a.destination){return false;}
  if !srcs.insert(a.first.source)&&game==Game::Ds3{return false;}
  let expected:BTreeSet<u32>=if !r.mode{BTreeSet::new()}else if game==Game::Ds1{if a.destination==1510800{BTreeSet::from([1510801,1510811])}else{BTreeSet::new()}}else{ds3::ARENAS.iter().find(|d|d.0==a.destination).and_then(|d|d.2).into_iter().collect()};
  let actual:BTreeSet<_>=a.branches.iter().map(|b|b.destination).collect();if actual!=expected||actual.len()!=a.branches.len(){return false;}
  for b in &a.branches{if !allowed.contains(&b.source)||b.name.is_empty()||b.name.len()>endinsy_pixel_souls::placements::MAX_NAME_BYTES||(!srcs.insert(b.source)&&game==Game::Ds3){return false;}}
 }
 if !r.done.is_subset(&dests){return false;}
 if game==Game::Ds1{if r.branches.len()>1||!r.branches.iter().all(|b|r.done.contains(&1510800)&&r.mode&&matches!(*b,1510801|1510811)){return false;}}else if !r.branches.is_empty(){return false;}
 r.last==0||r.done.contains(&r.last)||r.branches.contains(&r.last)
}
fn valid_book(game:Game,b:&Book)->bool{!b.runs.is_empty()&&b.active>0&&b.runs.contains_key(&b.active)&&((b.last_random==0&&!b.runs.values().any(|r|r.mode))||b.runs.get(&b.last_random).is_some_and(|r|r.mode))&&((b.last_vanilla==0&&!b.runs.values().any(|r|!r.mode))||b.runs.get(&b.last_vanilla).is_some_and(|r|!r.mode))&&b.runs.iter().all(|(id,r)|*id>0&&valid_run(game,r))&&b.characters.iter().all(|(id,n)|*id>0&&valid_name(n))&&b.scopes.iter().all(|(run,scope)|scope.cycle<=999&&b.characters.contains_key(&scope.id)&&b.runs.get(run).is_some_and(|r|!r.mode))&&b.imports.iter().all(|s|b.latest_scope(*s).is_some())&&b.fresh.iter().all(|id|b.runs.contains_key(id))&&b.bindings.iter().all(|(id,v)|b.characters.contains_key(id)&&v.valid())&&b.bindings.iter().all(|(id,v)|b.bindings.iter().all(|(other,w)|id==other||!v.same_slot(w)))}

pub(super) fn encode(game:Game,b:&Book,p:&Prefs)->Result<String,String>{
 if !valid_book(game,b)||p.folder.to_string_lossy().len()>endinsy_pixel_souls::placements::MAX_NAME_BYTES{return Err("Invalid history state; original save protected".into());}
 let mut lines=vec![(if b.fresh.is_empty(){MAGIC}else{FRESH_MAGIC}).into(),format!("GAME\t{}",game.key()),format!("ACTIVE\t{}\t{}\t{}\t{}",b.active,b.last_random,b.pending_legacy as u8,b.last_vanilla),format!("PREFS\t{}\t{}\t{}\t{}",p.show_deaths as u8,p.show_dlc as u8,p.lang as u8,hex_text(&p.folder.to_string_lossy()))];
 for id in &b.fresh{lines.push(format!("FRESH\t{id}"));}
 for (id,name) in &b.characters{lines.push(format!("CHAR\t{id}\t{}",hex_text(name)));}
 for (id,scope) in &b.scopes{lines.push(format!("SCOPE\t{id}\t{}\t{}",scope.id,scope.cycle));}
 for (id,bind) in &b.bindings{lines.push(format!("BIND\t{id}\t{}\t{}\t{}\t{}",bind.account,bind.slot,bind.generation,bind.digest));}
 for scope in &b.imports{lines.push(format!("IMPORT\t{}\t{}",scope.id,scope.cycle));}
 for (id,r) in &b.runs{
  lines.push(format!("RUN\t{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",r.mode as u8,r.map.seed,r.fingerprint(game),r.deaths,csv(&r.done),csv(&r.branches),r.last));
  for a in &r.map.arenas{
   lines.push(format!("A\t{}\t{}\t{}\t{}\t{}",a.destination,a.flag,a.observed as u8,a.first.source,hex_text(&a.first.name)));
   for b in &a.branches{lines.push(format!("B\t{}\t{}\t{}\t{}",a.destination,b.destination,b.source,hex_text(&b.name)));}
  }
  lines.push("END".into());
 }
 let body=lines.join("\n");let full=format!("{body}\nSHA256\t{}",sha256::hex(body.as_bytes()));if full.len()>CAP{return Err("History size limit reached; original save protected".into())}Ok(full)
}
pub(super) fn decode(game:Game,text:&str)->Result<(Book,Prefs),String>{
 if text.len()>CAP{return Err("History exceeds size limit".into())}
 let(body,hash)=text.rsplit_once("\nSHA256\t").ok_or("Missing history checksum")?;if hash!=sha256::hex(body.as_bytes()){return Err("History checksum mismatch".into());}
 let mut lines=body.lines();let magic=lines.next();let old=magic==Some(OLD_MAGIC);if (!old&&magic!=Some(MAGIC)&&magic!=Some(FRESH_MAGIC)&&magic!=Some(V2_MAGIC))||lines.next()!=Some(&format!("GAME\t{}",game.key())){return Err("Wrong history version or game".into());}
 let a:Vec<_>=lines.next().ok_or("Missing active profile")?.split('\t').collect();if a.len()!=if old{4}else{5}||a[0]!="ACTIVE"{return Err("Invalid active profile".into());}
 let mut book=Book{active:number(a[1])?,last_random:number(a[2])?,pending_legacy:boolean(a[3])?,last_vanilla:if old{0}else{number(a[4])?},..Book::default()};
 let p:Vec<_>=lines.next().ok_or("Missing preferences")?.split('\t').collect();if p.len()!=5||p[0]!="PREFS"{return Err("Invalid preferences".into());}
 let prefs=Prefs{show_deaths:boolean(p[1])?,show_dlc:boolean(p[2])?,lang:boolean(p[3])?,folder:PathBuf::from(unhex_text(p[4])?)};
 while let Some(line)=lines.next(){
  let r:Vec<_>=line.split('\t').collect();
  if !old{match (r[0],r.len()){
   ("CHAR",3)=>{if book.characters.insert(number(r[1])?,unhex_text(r[2])?).is_some(){return Err("Duplicate character".into())}continue;},
   ("SCOPE",4)=>{if book.scopes.insert(number(r[1])?,CharacterScope{id:number(r[2])?,cycle:number(r[3])?}).is_some(){return Err("Duplicate scope".into())}continue;},
   ("FRESH",2) if magic==Some(FRESH_MAGIC)=>{if !book.fresh.insert(number(r[1])?){return Err("Duplicate fresh-run barrier".into())}continue;},
   ("BIND",6) if matches!(magic,Some(MAGIC)|Some(FRESH_MAGIC))=>{if book.bindings.insert(number(r[1])?,Binding{account:r[2].into(),slot:number(r[3])?,generation:number(r[4])?,digest:r[5].into()}).is_some(){return Err("Duplicate identity binding".into())}continue;},
   ("IMPORT",3)=>{if !book.imports.insert(CharacterScope{id:number(r[1])?,cycle:number(r[2])?}){return Err("Duplicate legacy import".into())}continue;},
   _=>{}
  }}
  if r.len()!=9||r[0]!="RUN"{return Err("Invalid run header".into());}
  let id=number(r[1])?;let mode=boolean(r[2])?;let mut map=Mapping{seed:number(r[3])?,arenas:vec![]};let fp=r[4];let deaths=number(r[5])?;let done=read_csv(r[6])?;let branches=read_csv(r[7])?;let last=number(r[8])?;
  loop{let line=lines.next().ok_or("Truncated profile")?;if line=="END"{break;}let q:Vec<_>=line.split('\t').collect();match (q.first().copied(),q.len()){
   (Some("A"),6)=>{let destination=number(q[1])?;map.arenas.push(Arena{destination,flag:number(q[2])?,observed:boolean(q[3])?,first:Placement{destination,source:number(q[4])?,name:unhex_text(q[5])?},branches:vec![]});},
   (Some("B"),5)=>{let g:u32=number(q[1])?;let a=map.arenas.last_mut().filter(|a|a.destination==g).ok_or("Orphan branch")?;a.branches.push(Placement{destination:number(q[2])?,source:number(q[3])?,name:unhex_text(q[4])?});},
   _=>return Err("Invalid layout row".into())
  }}
  let run=Run{mode,map,done,branches,last,deaths};if fp!=run.fingerprint(game)||!valid_run(game,&run)||book.runs.insert(id,run).is_some(){return Err("Invalid or duplicated profile".into());}
 }
 if old{book.last_vanilla=if book.runs.get(&book.active).is_some_and(|r|!r.mode){book.active}else{book.latest_legacy().unwrap_or(0)};}
 if !valid_book(game,&book){return Err("Invalid history index".into());}Ok((book,prefs))
}
pub(super) fn read(data:&Path,game:Game)->Result<Option<(Book,Prefs)>,String>{
 let path=data.join(FILE);let bytes=match endinsy_pixel_souls::read_bounded_text(&path,CAP){Ok(s)=>s,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
 decode(game,&bytes).map(Some)
}
pub(super) fn atomic_write(path:&Path,data:&[u8])->std::io::Result<()>{
 let parent=path.parent().ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidInput,"missing parent"))?;fs::create_dir_all(parent)?;
 let temp=path.with_extension("tmp");
 // Never follow a pre-existing link or hard link when creating a write target.
 // A stale regular file can be safely unlinked; interrupted writes recover next time.
 match fs::symlink_metadata(&temp){Ok(m) if m.is_file()&&!m.file_type().is_symlink()=>fs::remove_file(&temp)?,Ok(_)=>return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists,"Unsafe temporary file")),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
 {let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;f.write_all(data)?;f.sync_all()?;}fs::rename(temp,path)
}
pub(super) fn write(data:&Path,game:Game,book:&Book,prefs:&Prefs)->Result<(),String>{
 let text=encode(game,book,prefs)?;atomic_write(&data.join(FILE),text.as_bytes()).map_err(|e|e.to_string())
}
