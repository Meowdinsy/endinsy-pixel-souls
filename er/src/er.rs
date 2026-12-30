//! Elden Ring encounter state. No foreign tracker tables, game offsets or injected code.
use std::collections::{BTreeMap,BTreeSet};
use crate::sha256;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Binding {pub character:String,pub cycle:u32,pub overall:String,pub enemy:String,pub preset:String,pub layout:String}
impl Binding {
 pub fn key(&self)->String {
  let mut b=Vec::new();
  for s in [&self.character,&self.cycle.to_string(),&self.overall,&self.enemy,&self.preset,&self.layout]{
   b.extend_from_slice(&(s.len() as u64).to_le_bytes());b.extend_from_slice(s.as_bytes());
  }
  sha256::hex(&b)
 }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Portrait {pub code:String,pub name:String}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Arena {pub id:String,pub location:String,pub phases:Vec<Portrait>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Event {Enter(String),Leave,Death,Completion(String,bool),Disconnect}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Change {Ignored,Changed,Revealed,Victory,Death}
#[derive(Clone,Debug)]
pub struct Run {
 pub binding:Binding, pub run_id:String, pub arenas:BTreeMap<String,Arena>,
 pub seen:Vec<String>,pub wins:BTreeSet<String>,pub deaths:u32,pub active:Option<String>,
 baseline:BTreeMap<String,bool>
}
fn valid_id(id:&str)->bool {!id.is_empty()&&id.len()<=96&&id.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_')}
pub fn valid_portrait(code:&str)->bool{let b=code.as_bytes();b.len()==3&&matches!(b[0],b'A'..=b'I'|b'O')&&b[1].is_ascii_digit()&&b[2].is_ascii_digit()&&code[1..].parse::<u8>().is_ok_and(|n|(1..=16).contains(&n))}
impl Run{
 pub fn new(binding:Binding,run_id:String,arenas:Vec<Arena>)->Result<Self,String>{
  if !valid_id(&run_id)||binding.character.trim().is_empty()||binding.layout.is_empty(){return Err("invalid run binding".into())}
  let mut map=BTreeMap::new();
  for a in arenas {
   if !valid_id(&a.id)||a.phases.is_empty()||a.phases.iter().any(|p|!valid_portrait(&p.code)||p.name.is_empty()){return Err("invalid encounter".into())}
   if map.insert(a.id.clone(),a).is_some(){return Err("duplicate destination encounter".into())}
  }
  if map.is_empty(){return Err("empty layout".into())}
  Ok(Self{binding,run_id,arenas:map,seen:Vec::new(),wins:BTreeSet::new(),deaths:0,active:None,baseline:BTreeMap::new()})
 }
 pub fn observe(&mut self,scope:&Binding,event:Event)->Change{
  if scope!=&self.binding{return Change::Ignored}
  match event {
   Event::Enter(id) if self.arenas.contains_key(&id)&&!self.wins.contains(&id)=>{
    let changed=self.active.as_ref()!=Some(&id);
    self.active=Some(id.clone());
    if !self.seen.contains(&id){self.seen.push(id);Change::Revealed}
    else if changed {Change::Changed}else{Change::Ignored}
   },
   // The adapter must supply a death edge, not every frame of a death screen.
   Event::Death=>{self.active=None;self.deaths=self.deaths.saturating_add(1);Change::Death},
   Event::Leave=>if self.active.take().is_some(){Change::Changed}else{Change::Ignored},
   Event::Disconnect=>{self.active=None;self.baseline.clear();Change::Changed},
   Event::Completion(id,set) if self.arenas.contains_key(&id)=>{
    let previous=self.baseline.insert(id.clone(),set);
    if previous==Some(false)&&set{self.confirm(id)}else{Change::Ignored}
   },
   _=>Change::Ignored
  }
 }
 // Manual/authoritative explicit import is separate from the live flag observer.
 pub fn confirm(&mut self,id:String)->Change{
  if !self.arenas.contains_key(&id)||!self.wins.insert(id.clone()){return Change::Ignored}
  if !self.seen.contains(&id){self.seen.push(id.clone())}
  if self.active.as_ref()==Some(&id){self.active=None}
  Change::Victory
 }
 pub fn serialize(&self)->String{
  format!("ER1\n{}\n{}\n{}\n{}\n{}\n",self.binding.key(),self.run_id,self.deaths,self.seen.join(","),self.wins.iter().cloned().collect::<Vec<_>>().join(","))
 }
 pub fn restore(&mut self,text:&str)->Result<(),String>{
  // Validate fully before changing any in-memory state.
  let parts:Vec<_>=text.split_terminator('\n').collect();
  if parts.len()!=6||parts[0]!="ER1"||parts[1]!=self.binding.key()||!valid_id(parts[2]){return Err("different or invalid save binding".into())}
  let deaths=parts[3].parse::<u32>().map_err(|_|"invalid deaths")?;
  let parse=|s:&str|->Result<Vec<String>,String>{
   let mut seen=BTreeSet::new();let mut result=Vec::new();
   for x in s.split(',').filter(|x|!x.is_empty()){
    if !self.arenas.contains_key(x)||!seen.insert(x){return Err("invalid saved arena".into())}
    result.push(x.to_owned());
   }
   Ok(result)
  };
  let seen=parse(parts[4])?;let wins=parse(parts[5])?.into_iter().collect::<BTreeSet<_>>();
  if wins.iter().any(|id|!seen.contains(id)){return Err("win without reveal".into())}
  self.run_id=parts[2].into();self.deaths=deaths;self.seen=seen;self.wins=wins;self.active=None;self.baseline.clear();Ok(())
 }
 pub fn snapshot(&self)->String{
  let slots=self.seen.iter().enumerate().map(|(i,id)|{
    let a=&self.arenas[id];
    let phases=a.phases.iter().map(|p|format!("{{\"code\":{},\"name\":{}}}",json(&p.code),json(&p.name))).collect::<Vec<_>>().join(",");
    format!("{{\"reveal\":{},\"id\":{},\"phases\":[{}],\"active\":{},\"won\":{}}}",i+1,json(id),phases,self.active.as_ref()==Some(id),self.wins.contains(id))
  }).collect::<Vec<_>>().join(",");
  format!("{{\"run\":{},\"wins\":{},\"total\":{},\"deaths\":{},\"slots\":[{}],\"demo\":true}}",json(&self.run_id),self.wins.len(),self.arenas.len(),self.deaths,slots)
 }
}
pub fn json(s:&str)->String{
 let mut out=String::from("\"");
 for c in s.chars(){match c{'"'=>out.push_str("\\\""),'\\'=>out.push_str("\\\\"),'\n'=>out.push_str("\\n"),'\r'=>out.push_str("\\r"),'\t'=>out.push_str("\\t"),c if c.is_control()=>out.push_str(&format!("\\u{:04x}",c as u32)),c=>out.push(c)}}
 out.push('"');out
}
// Candidate placements are NOT final arena IDs, flags or verified mapping.
// Keep the full raw log fingerprint and never silently choose newest.
#[derive(Debug,PartialEq,Eq)]
pub struct Candidate{pub destination:u64,pub source:u64,pub source_name:String}
pub fn layout_digest(raw:&[u8])->String{sha256::hex(raw)}
pub fn candidates(text:&str)->Result<Vec<Candidate>,String>{
 let mut out=Vec::new();let mut ids=BTreeSet::new();let mut relevant=false;
 fn part(s:&str)->Option<(&str,u64)>{
  let i=s.find("(#")?;let after=&s[i+2..];let j=after.find(')')?;
  let name=s[..i].trim();let token=&after[..j];
  if name.is_empty()||token.is_empty()||!token.bytes().all(|c|c.is_ascii_digit()){return None}
  let n=token.parse::<u64>().ok()?;if n==0{return None}Some((name,n))
 }
 for line in text.lines(){
  let l=line.trim().trim_start_matches('\u{feff}'); let section=l.strip_prefix("-- ").unwrap_or(l);
  if section.starts_with("Boss placements")||section.starts_with("Miniboss placements"){relevant=true;continue}
  if l.starts_with("--")||section.starts_with("Basic placements"){relevant=false;continue}
  if !relevant||!l.starts_with("Replacing"){continue}
  let Some(rest)=l.strip_prefix("Replacing ")else{return Err("unrecognized placement candidate".into())};
  let Some((a,b))=rest.split_once(": ") else{return Err("unrecognized placement candidate".into())};
  let (_,destination)=part(a).ok_or("invalid destination")?;
  let (name,source)=part(b).ok_or("invalid source")?;
  if !ids.insert(destination){return Err("duplicate destination; encounter grouping requires validation".into())}
  out.push(Candidate{destination,source,source_name:name.into()});
 }
 if out.is_empty(){return Err("no supported boss candidates".into())}
 Ok(out)
}

#[cfg(test)]mod tests{
 use super::*;
 fn binding(enemy:&str)->Binding{Binding{character:"test-character".into(),cycle:0,overall:"42".into(),enemy:enemy.into(),preset:"p1".into(),layout:"demo-hash".into()}}
 fn run()->Run{let p=Portrait{code:"G07".into(),name:"Rellana".into()};let hidden=Portrait{code:"H10".into(),name:"Bayle".into()};Run::new(binding("7"),"test-run".into(),vec![Arena{id:"a".into(),location:"arena A".into(),phases:vec![p.clone(),p.clone()]},Arena{id:"b".into(),location:"arena B".into(),phases:vec![p]},Arena{id:"c".into(),location:"arena C".into(),phases:vec![hidden]}]).unwrap()}
 fn e(r:&mut Run,event:Event)->Change{r.observe(&r.binding.clone(),event)}
 #[test]fn hidden_no_names_or_art(){let r=run();let s=r.snapshot();assert!(!s.contains("G07")&&!s.contains("Rellana")&&!s.contains("Bayle"));}
 #[test]fn retry_death_keeps_portrait(){let mut r=run();assert_eq!(e(&mut r,Event::Enter("a".into())),Change::Revealed);e(&mut r,Event::Death);assert_eq!(r.deaths,1);assert!(r.snapshot().contains("Rellana"));assert!(r.active.is_none());assert_eq!(r.wins.len(),0);assert_eq!(e(&mut r,Event::Enter("a".into())),Change::Changed);assert_eq!(r.seen.len(),1);}
 #[test]fn reload_no_new_reveal(){let mut r=run();e(&mut r,Event::Enter("a".into()));let saved=r.serialize();let mut v=run();v.restore(&saved).unwrap();assert_eq!(v.seen,vec!["a"]);assert!(v.active.is_none());assert_eq!(e(&mut v,Event::Enter("a".into())),Change::Changed);assert!(!v.snapshot().contains("Bayle"));}
 #[test]fn multiple_phases_and_duplicate_flag(){let mut r=run();e(&mut r,Event::Enter("a".into()));e(&mut r,Event::Completion("a".into(),false));assert_eq!(e(&mut r,Event::Completion("a".into(),true)),Change::Victory);e(&mut r,Event::Completion("a".into(),true));assert_eq!(r.wins.len(),1);assert!(r.active.is_none());}
 #[test]fn repeated_boss_independent(){let mut r=run();e(&mut r,Event::Enter("a".into()));r.confirm("a".into());assert_eq!(e(&mut r,Event::Enter("b".into())),Change::Revealed);r.confirm("b".into());assert_eq!(r.seen.len(),2);assert_eq!(r.wins.len(),2);}
 #[test]fn mismatched_scope(){let mut r=run();assert_eq!(r.observe(&binding("8"),Event::Enter("a".into())),Change::Ignored);let mut b=r.binding.clone();b.preset="p2".into();assert_eq!(r.observe(&b,Event::Enter("a".into())),Change::Ignored);assert!(r.seen.is_empty());}
 #[test]fn no_gap_victory(){let mut r=run();e(&mut r,Event::Completion("a".into(),false));e(&mut r,Event::Disconnect);e(&mut r,Event::Completion("a".into(),true));assert!(r.wins.is_empty());}
 #[test]fn bad_save_does_not_mutate(){let mut r=run();let mut x=run();x.binding.enemy="99".into();assert!(r.restore(&x.serialize()).is_err());assert!(r.seen.is_empty());let invalid=format!("ER1\n{}\nrun\n0\na\nb\n",r.binding.key());assert!(r.restore(&invalid).is_err());}
 #[test]fn candidates_parse_and_no_guess(){let l="Boss placements\nReplacing Margit (#31040800) in Limgrave: Rellana (#1048400800) from DLC (scaling X->Y)\nBasic placements\nReplacing x (#1) in X: Y (#2) from Y";
 let c=candidates(l).unwrap();assert_eq!(c.len(),1);assert_eq!(c[0].source,1048400800);assert_ne!(layout_digest(l.as_bytes()),layout_digest(b"other"));assert!(candidates("no placements").is_err());}
 #[test]fn release_rejects_malformed_placement_and_art_ids(){
  for line in ["Replacing A (#1) in X: (#2)","Replacing (#1) in X: B (#2)","ReplacingOther A (#1) in X: B (#2)","Replacing A (#1) in X: B (#+2)"]{
   let text=format!("Boss placements\nReplacing Q (#3) in X: Rellana (#4)\n{line}\nBasic placements\n");
   assert!(candidates(&text).is_err(),"accepted malformed line {line}");
  }
  for c in ["A+1","A-1","AA1","A00","A17","/01"]{assert!(!valid_portrait(c),"invalid art key {c}");}
 }
 #[test]fn release_log_sections_repeated_source_and_bom_are_preserved(){
  let t="\u{feff}Options and seed: allmaps enemy seed:4294967295\r\n-- Boss placements\r\nReplacing A (#1) in X: Rellana (#2) from Y\r\n-- Miniboss placements\r\nReplacing B (#3) in X: Rellana (#2) from Y\r\n-- Basic placements\r\nReplacing C (#4) in X: Hidden (#9)\r\n";
  let c=candidates(t).unwrap();assert_eq!(c.len(),2);assert_eq!((c[0].destination,c[1].destination),(1,3));assert_eq!(c[0].source,c[1].source);
 }
 #[test]fn candidate_duplicate_rejected(){let l="Boss placements\nReplacing A (#1) in X: B (#2) from Y\nReplacing A (#1) in X: C (#3) from Y";assert!(candidates(l).is_err());}
}

