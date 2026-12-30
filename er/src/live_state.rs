use crate::{er::json,live_map::Layout};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{Main,All}
impl Mode{fn text(self)->&'static str{match self{Self::Main=>"main",Self::All=>"all"}}}
#[derive(Clone)]
pub struct Tracker {
 pub layout:Layout,pub run:String,pub mode:Mode,pub seen:Vec<(u32,Vec<u32>)>,pub wins:BTreeSet<u32>,
 pub deaths:u32,pub show_deaths:bool,pub active:Vec<(u32,u32)>,pub connected:bool,pub status:String,
 pending:BTreeMap<u32,u16>,
 // A previously discovered arena confirmed defeated after later discoveries.
 // Presentation only; never used as evidence for a victory.
 held_focus:Option<u32>,
 variants:BTreeMap<u32,BTreeMap<String,(usize,&'static str,&'static str)>>,
}
impl Tracker {
 pub fn new(layout:Layout,id:String)->Self{
  // The placement mapping is immutable for a run. Compute art metadata once,
  // not by scanning every placement for each portrait on every browser poll.
  let variants=layout.places.values().map(|p|(p.id,p.codes.iter().map(|c|(c.clone(),layout.portrait_variant(p,c))).collect())).collect();
  Self{layout,run:id,mode:Mode::All,seen:vec![],wins:BTreeSet::new(),deaths:0,show_deaths:true,active:vec![],connected:false,status:"Ожидание игры".into(),pending:BTreeMap::new(),held_focus:None,variants}}
 // Manual changes are committed only after the new snapshot is durable.
 // The cloned proposal keeps pending readings and history untouched on I/O failure.
 pub fn manual_transaction<E>(&mut self,edit:impl FnOnce(&mut Self)->bool,store:impl FnOnce(&Self)->Result<(),E>)->Result<bool,E>{
  let mut next=self.clone();if !edit(&mut next){return Ok(false)}
  store(&next)?;*self=next;Ok(true)
 }
 fn variant(&self,p:&crate::live_map::Place,c:&str)->(usize,&'static str,&'static str){self.variants.get(&p.id).and_then(|v|v.get(c)).copied().unwrap_or_else(||self.layout.portrait_variant(p,c))}
 /// Browser actions from an older tab must never mutate a new profile/run.
 /// Absent token remains supported for legacy local clients only.
 pub fn accepts_action_run(&self,observed_run:Option<&str>)->bool{observed_run.is_none_or(|run|run==self.run)}
 pub fn needed_readings(&self,gauges:&[(u32,u64)])->BTreeMap<u32,u32>{
  self.pending.keys().copied().chain(gauges.iter().filter_map(|&(n,h)|self.layout.group_for_reading(n,h).map(|p|p.0))).filter_map(|g|self.layout.groups.get(&g).and_then(|a|a.flag.map(|f|(g,f)))).collect()
 }
 fn reveal(&mut self,g:u32,d:u32)->bool{
  if let Some((_,ds))=self.seen.iter_mut().find(|(id,_)|*id==g){if ds.contains(&d){return false}ds.push(d);true}
  else{self.seen.push((g,vec![d]));self.held_focus=None;true}
 }
 fn record_win(&mut self,g:u32)->bool{
  if !self.wins.insert(g){return false}
  self.held_focus=if self.seen.last().is_some_and(|(id,_)|*id!=g)&&self.seen.iter().any(|(id,_)|*id==g){Some(g)}else{None};
  true
 }
 #[cfg(test)]pub fn observe(&mut self,names:&[u32],flags:&BTreeMap<u32,Option<bool>>)->bool{self.observe_readings(&names.iter().map(|&n|(n,0)).collect::<Vec<_>>(),flags)}
 pub fn observe_readings(&mut self,gauges:&[(u32,u64)],flags:&BTreeMap<u32,Option<bool>>)->bool{
  self.connected=true;
  let mut changed=false;self.active.clear();
  let active=gauges.iter().filter_map(|&(n,h)|self.layout.group_for_reading(n,h)).collect::<BTreeSet<_>>();
  let groups=active.iter().map(|x|x.0).collect::<BTreeSet<_>>();
  for (g,d)in active{
   changed|=self.reveal(g,d);
   if !self.wins.contains(&g){self.active.push((g,d));
    if flags.get(&g)==Some(&Some(false)){self.pending.insert(g,48);}
   }
  }
  self.status=if !gauges.is_empty()&&self.active.is_empty()&&groups.is_empty(){"Неизвестная полоска босса".into()}else{"Подключено".into()};
  let pending=self.pending.keys().copied().collect::<Vec<_>>();
  for g in pending{
   // An unidentified new HUD bar is not proof of an idle world. Only a
   // truly empty gauge sample may retain evidence for a departed arena.
   if !gauges.is_empty()&&!groups.contains(&g){self.pending.remove(&g);continue}
   match flags.get(&g).copied().flatten(){
    Some(true)=>{self.pending.remove(&g);changed|=self.record_win(g);self.active.retain(|p|p.0!=g);},
    Some(false)=>{if !groups.contains(&g){if let Some(n)=self.pending.get_mut(&g){*n=n.saturating_sub(1);if *n==0{self.pending.remove(&g);}}}},
    None=>{
     // One incoherent/missing flag reading is not a negative result. Preserve
     // a previously observed false->true candidate for the original bounded
     // window; disconnect/other-arena handling above still cancels it.
     if let Some(n)=self.pending.get_mut(&g){*n=n.saturating_sub(1);if *n==0{self.pending.remove(&g);}}
    }
   }
  }changed
 }
 pub fn disconnect(&mut self,status:&str){self.active.clear();self.pending.clear();self.connected=false;self.status=status.into();}
 pub fn mark_last(&mut self,expected:Option<u32>)->bool{
  let Some(g)=self.active.last().map(|p|p.0).or_else(||self.seen.last().map(|p|p.0))else{return false};
  // This is the "mark victory" button, not the explicit undo/toggle action.
  // Never apply it to a different arena or remove a newly auto-detected win.
  if expected.is_some_and(|id|id!=g)||self.wins.contains(&g){return false}
  self.pending.remove(&g);self.active.retain(|p|p.0!=g);self.record_win(g)
 }
 pub fn mark_group(&mut self,g:u32)->bool{
  if self.wins.remove(&g){if self.held_focus==Some(g){self.held_focus=None;}return true}
  if !self.seen.iter().any(|(id,_)|*id==g){
   let Some(a)=self.layout.groups.get(&g)else{return false};let d=*a.members.last().unwrap();
   self.reveal(g,d);
  }
  self.pending.remove(&g);self.active.retain(|p|p.0!=g);self.record_win(g)
 }
 /// A new UI sends the user's intended final value, not a toggle. Safe to
 /// repeat when another tab or the automatic detector already set that value.
 pub fn mark_group_to(&mut self,g:u32,won:bool)->bool{
  if !self.layout.groups.contains_key(&g){return false}
  if self.wins.contains(&g)==won{return true}
  self.mark_group(g)
 }
 pub fn import_confirmed(&mut self,d:u32,flag_set:bool)->bool{
  let Some(p)=self.layout.places.get(&d)else{return false};let g=p.group;
  if !flag_set||self.layout.groups[&g].flag.is_none(){return false}
  let found=self.reveal(g,d);self.record_win(g)||found
 }
 /// Import only proven completion flags; do not synthesize encounter order.
 pub fn import_baseline(&mut self,flags:&BTreeMap<u32,Option<bool>>)->bool{
  if !self.layout.vanilla{return false}
  let mut changed=false;
  for(&g,&value)in flags{if value==Some(true)&&self.layout.groups.get(&g).is_some_and(|x|x.flag.is_some()){changed|=self.wins.insert(g);}}
  changed
 }
 pub fn clear(&mut self,id:String){self.run=id;self.seen.clear();self.wins.clear();self.active.clear();self.pending.clear();self.held_focus=None;self.deaths=0;}
 pub fn serialize(&self)->String{
  let rows=self.seen.iter().map(|(g,ds)|format!("{g}:{}",ds.iter().map(u32::to_string).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(";");
  let mut out=format!("ERLIVE1\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",self.layout.digest,self.run,self.mode.text(),u8::from(self.show_deaths),self.deaths,rows,self.wins.iter().map(u32::to_string).collect::<Vec<_>>().join(","));
  // Older saves remain readable. Write optional metadata only when necessary.
  if let Some(id)=self.held_focus.filter(|id|self.wins.contains(id)&&self.seen.iter().any(|(g,_)|g==id)){out.push_str(&format!("focus:{id}\n"));}
  out
 }
 pub fn restore(&mut self,s:&str)->Result<(),String>{
  let p=s.lines().collect::<Vec<_>>();
  if !matches!(p.len(),8|9)||p[0]!="ERLIVE1"||p[1]!=self.layout.digest||p[2].is_empty()||p[2].len()>96||!p[2].chars().all(|c|c.is_ascii_alphanumeric()||c=='-'){return Err("different or invalid run state".into())}
  let mode=match p[3]{"main"=>Mode::Main,"all"=>Mode::All,_=>return Err("invalid mode".into())};
  let show=match p[4]{"0"=>false,"1"=>true,_=>return Err("invalid death visibility".into())};
  let deaths=p[5].parse::<u32>().map_err(|_|"invalid deaths")?;
  let mut seen=Vec::new();let mut unique=BTreeSet::new();
  for row in p[6].split(';').filter(|x|!x.is_empty()){
   let(g,ds)=row.split_once(':').ok_or("bad saved row")?;let g=g.parse::<u32>().map_err(|_|"bad saved group")?;
   if !unique.insert(g)||!self.layout.groups.contains_key(&g){return Err("unknown/duplicate saved group".into())}
   let mut uniq=BTreeSet::new();let mut phases=Vec::new();
   for x in ds.split(','){let d=x.parse::<u32>().map_err(|_|"bad saved phase")?;if !uniq.insert(d)||self.layout.places.get(&d).map(|p|p.group)!=Some(g){return Err("invalid saved phase".into())}phases.push(d)}
   if phases.is_empty(){return Err("empty revealed group".into())}seen.push((g,phases));
  }
  let mut wins=BTreeSet::new();
  for x in p[7].split(',').filter(|x|!x.is_empty()){let id=x.parse::<u32>().map_err(|_|"bad saved win")?;if (!unique.contains(&id)&&!(self.layout.vanilla&&self.layout.groups.get(&id).is_some_and(|x|x.flag.is_some())))||!wins.insert(id){return Err("win without revealed arena".into())}}
  let held_focus=match p.get(8){
   None=>None,
   Some(row)=>{let id=row.strip_prefix("focus:").ok_or("invalid focus metadata")?.parse::<u32>().map_err(|_|"invalid focus id")?;
    // Ignore stale references rather than lose valid victory progress.
    if unique.contains(&id)&&wins.contains(&id)&&seen.last().is_some_and(|(g,_)|*g!=id){Some(id)}else{None}}
  };
  self.run=p[2].into();self.mode=mode;self.show_deaths=show;self.deaths=deaths;self.seen=seen;self.wins=wins;self.held_focus=held_focus;self.active.clear();self.pending.clear();Ok(())
 }
 fn visible(&self,g:u32)->bool{self.mode==Mode::All||self.layout.groups[&g].main}
 fn portraits(&self,d:u32)->String{
  let p=&self.layout.places[&d];let active=self.active.contains(&(p.group,d));
  if p.codes.is_empty(){return format!("{{\"code\":null,\"name\":{},\"entity\":{},\"active\":{}}}",json(&p.name),d,active)}
  p.codes.iter().map(|c|{let (variant,region,arena)=self.variant(p,c);format!("{{\"code\":{},\"name\":{},\"entity\":{},\"active\":{},\"variant\":{},\"region\":{},\"arena\":{},\"sourceId\":{}}}",json(c),json(&p.name),d,active,variant,json(region),json(arena),p.source)}).collect::<Vec<_>>().join(",")
 }
 fn slot(&self,g:u32,ds:&[u32],i:usize)->String{
  let last=self.active.iter().rev().find(|p|p.0==g).map(|x|x.1).unwrap_or(*ds.last().unwrap());
  let p=&self.layout.places[&last];let code=p.codes.first().map(|s|json(s)).unwrap_or("null".into());
  let phases=ds.iter().map(|d|self.portraits(*d)).collect::<Vec<_>>().join(",");
  let (variant,region,arena)=p.codes.first().map(|c|self.variant(p,c)).unwrap_or((0,"other",""));
  format!("{{\"reveal\":{},\"id\":{},\"phases\":[{}],\"display\":{},\"displayName\":{},\"active\":{},\"won\":{},\"main\":{},\"verifiedFlag\":{},\"variant\":{},\"region\":{},\"arena\":{},\"sourceId\":{},\"entity\":{}}}",i+1,g,phases,code,json(&p.name),self.active.iter().any(|a|a.0==g),self.wins.contains(&g),self.layout.groups[&g].main,self.layout.groups[&g].flag.is_some(),variant,json(region),json(arena),p.source,p.id)
 }
 pub fn dashboard(&self)->String{
  let mut snap=self.snapshot();snap.pop();
  let cards=self.layout.groups.values().map(|g|{
   let (arena,loc,region)=crate::live_map::arena_meta(g.id);
   let seen=self.seen.iter().find(|(id,_)|*id==g.id).map(|(_,ds)|ds.as_slice());
   let ds=if self.layout.vanilla{Some(g.members.as_slice())}else{seen};
   let p=self.active.iter().rev().find(|x|x.0==g.id).and_then(|x|self.layout.places.get(&x.1))
    .or_else(||ds.and_then(|ds|ds.last()).and_then(|d|self.layout.places.get(d)));
   let code=p.and_then(|p|p.codes.first()).map(|x|json(x)).unwrap_or("null".into());
   let name=p.map(|p|json(&p.name)).unwrap_or("null".into());
   let phases=seen.unwrap_or_default().iter().map(|d|self.portraits(*d)).collect::<Vec<_>>().join(",");
   let (variant,variant_region,source_location)=p.and_then(|p|p.codes.first().map(|c|self.variant(p,c))).unwrap_or((0,"other",""));
   let entity=p.map(|p|p.id).unwrap_or(0);let source_id=p.map(|p|p.source).unwrap_or(0);
   format!("{{\"id\":{},\"arena\":{},\"location\":{},\"region\":{},\"display\":{},\"displayName\":{},\"won\":{},\"active\":{},\"main\":{},\"revealed\":{},\"verifiedFlag\":{},\"phaseCount\":{},\"phases\":[{}],\"variant\":{},\"variantRegion\":{},\"sourceLocation\":{},\"entity\":{},\"sourceId\":{}}}",g.id,json(arena),json(loc),json(region),code,name,self.wins.contains(&g.id),self.active.iter().any(|x|x.0==g.id),g.main,seen.is_some(),g.flag.is_some(),g.members.len(),phases,variant,json(variant_region),json(source_location),entity,source_id)
  }).collect::<Vec<_>>().join(",");
  format!("{snap},\"catalog\":[{cards}]}}")
 }
 pub fn snapshot(&self)->String{
  let total=self.layout.groups.values().filter(|g|self.visible(g.id)).count();let wins=self.wins.iter().filter(|&&g|self.visible(g)).count();
  let main_total=self.layout.main_count();let main_wins=self.wins.iter().filter(|&&id|self.layout.groups.get(&id).is_some_and(|g|g.main)).count();
  let all_total=self.layout.groups.len();let all_wins=self.wins.len();
  let seen=self.seen.iter().filter(|(g,_)|self.visible(*g)).collect::<Vec<_>>();
  let window=if self.mode==Mode::Main{total}else{12.min(total)};
  // Leave one future slot visible (unless exhausted), so the reel can reveal it.
  let offset=if self.mode==Mode::Main{0}else{seen.len().saturating_sub(if seen.len()<total{window.saturating_sub(1)}else{window})};
  let phase_offset=seen.iter().take(offset).flat_map(|(_,ds)|ds.iter()).map(|d|self.layout.places[d].codes.len().max(1)).sum::<usize>();
  let slots=seen.iter().enumerate().skip(offset).take(window).map(|(i,(g,ds))|self.slot(*g,ds,i)).collect::<Vec<_>>().join(",");
  // Compact authoritative status of revealed groups for OBS history reconciliation.
  // Never send unseen group/phase identities in this supplemental data.
  let seen_status=seen.iter().map(|(g,_)|format!("[{g},{},{}]",self.wins.contains(g),self.active.iter().any(|a|a.0==*g))).collect::<Vec<_>>().join(",");
  // Old groups with multiple observed portraits can acquire another phase outside
  // the recent window, including between polls. Send exact observed phases only.
  let past_phases=seen.iter().take(offset).filter(|(_,ds)|ds.iter().map(|d|self.layout.places[d].codes.len().max(1)).sum::<usize>()>1).map(|(g,ds)|self.slot(*g,ds,0)).collect::<Vec<_>>().join(",");
  let current=self.active.last().and_then(|(g,_)|self.seen.iter().find(|x|x.0==*g)).or_else(||self.seen.last()).map(|(g,ds)|self.slot(*g,ds,0)).unwrap_or("null".into());
  let trail_focus=self.held_focus.filter(|g|self.visible(*g)&&self.wins.contains(g)).and_then(|g|self.seen.iter().find(|x|x.0==g)).map(|(g,ds)|self.slot(*g,ds,0)).unwrap_or("null".into());
  format!("{{\"run\":{},\"mode\":{},\"source\":{},\"seed\":{},\"total\":{},\"visible_total\":{},\"offset\":{},\"phaseOffset\":{},\"wins\":{},\"mainTotal\":{},\"mainWins\":{},\"allTotal\":{},\"allWins\":{},\"deaths\":{},\"showDeaths\":{},\"slots\":[{}],\"current\":{},\"trailFocus\":{trail_focus},\"demo\":false,\"connected\":{},\"trackerStatus\":{},\"seenStatus\":[{seen_status}],\"pastPhases\":[{past_phases}]}}",json(&self.run),json(self.mode.text()),json(if self.layout.vanilla{"vanilla"}else{"random"}),self.layout.seed,total,window,offset,phase_offset,wins,main_total,main_wins,all_total,all_wins,self.deaths,self.show_deaths,slots,current,self.connected,json(&self.status))
 }
}
#[cfg(test)]mod tests{
 use super::*;use crate::live_map::{Place,Group};
 fn t()->Tracker{
  let places=[(1,Place{id:1,source:1,name:"first".into(),codes:vec!["O01".into()],group:2}),(2,Place{id:2,source:2,name:"secret".into(),codes:vec!["O02".into()],group:2}),(3,Place{id:3,source:3,name:"third".into(),codes:vec!["O03".into()],group:3})].into_iter().collect();
  let groups=[(2,Group{id:2,main:true,flag:Some(22),members:vec![1,2]}),(3,Group{id:3,main:false,flag:Some(33),members:vec![3]})].into_iter().collect();
  Tracker::new(Layout{seed:1,digest:"hash".into(),places,groups,gauge:BTreeMap::from([(101,1),(102,2),(103,3)]),events:1,map_gauge:BTreeMap::new(),vanilla:false},"run".into())
 }
 #[test]fn return_victory_hold_is_presentation_only_and_persists(){
  let mut x=t();
  x.observe(&[101],&BTreeMap::from([(2,Some(false))]));x.observe(&[],&BTreeMap::from([(2,Some(false))]));
  x.observe(&[103],&BTreeMap::from([(3,Some(false))]));x.observe(&[],&BTreeMap::from([(3,Some(true))]));
  assert_eq!(x.seen.iter().map(|(g,_)|*g).collect::<Vec<_>>(),vec![2,3]);assert_eq!(x.wins,BTreeSet::from([3]));assert_eq!(x.held_focus,None);
  x.observe(&[101],&BTreeMap::from([(2,Some(false))]));assert_eq!(x.held_focus,None);
  x.observe(&[],&BTreeMap::from([(2,Some(false))]));assert_eq!(x.wins.len(),1);assert_eq!(x.held_focus,None);
  x.observe(&[102],&BTreeMap::from([(2,Some(false))]));x.observe(&[],&BTreeMap::from([(2,Some(true))]));
  assert_eq!(x.wins,BTreeSet::from([2,3]));assert_eq!(x.held_focus,Some(2));assert_eq!(x.seen,vec![(2,vec![1,2]),(3,vec![3])]);
  assert!(x.snapshot().contains("\"trailFocus\":{\"reveal\":1,\"id\":2"));
  let saved=x.serialize();assert!(saved.ends_with("focus:2\n"));let mut y=t();y.restore(&saved).unwrap();assert_eq!(y.held_focus,Some(2));assert_eq!(y.seen,x.seen);assert_eq!(y.wins,x.wins);
  let legacy=saved.strip_suffix("focus:2\n").unwrap();let mut z=t();z.restore(legacy).unwrap();assert_eq!(z.held_focus,None);assert_eq!(z.wins,x.wins);
  assert!(y.mark_group_to(2,true));assert_eq!(y.held_focus,Some(2));assert!(y.mark_group_to(2,false));assert_eq!(y.held_focus,None);assert_eq!(y.wins,BTreeSet::from([3]));
 }
 #[test]fn repeat_returned_old_victory_keeps_history_and_focus_separate_from_manual_target(){
  let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(false))]));x.observe(&[],&BTreeMap::from([(2,Some(false))]));
  x.observe(&[103],&BTreeMap::from([(3,Some(false))]));x.observe(&[],&BTreeMap::from([(3,Some(true))]));
  x.observe(&[102],&BTreeMap::from([(2,Some(false))]));x.observe(&[],&BTreeMap::from([(2,Some(true))]));
  assert_eq!(x.seen,vec![(2,vec![1,2]),(3,vec![3])]);assert_eq!(x.wins.len(),2);
  assert!(x.dashboard().contains("\"trailFocus\":{\"reveal\":1,\"id\":2"));assert!(!x.mark_last(Some(2)));assert!(!x.mark_last(Some(3)));
  let text=x.serialize();let mut y=t();y.restore(&text).unwrap();assert_eq!(y.held_focus,Some(2));
  // A subsequent real encounter must become active instead of the held win.
  y.layout.places.insert(4,Place{id:4,source:4,name:"next".into(),codes:vec!["O04".into()],group:4});y.layout.groups.insert(4,Group{id:4,main:true,flag:Some(44),members:vec![4]});y.layout.gauge.insert(104,4);
  y.observe(&[104],&BTreeMap::from([(4,Some(false))]));assert_eq!(y.active,vec![(4,4)]);assert_eq!(y.held_focus,None);assert!(!y.mark_last(Some(2)));assert!(y.mark_last(Some(4)));assert_eq!(y.wins.len(),3);
 }
 #[test]fn repeat_flagless_encounter_has_no_automatic_read_and_can_be_returned_to_manually(){
  let mut x=t();x.layout.groups.get_mut(&2).unwrap().flag=None;
  x.observe(&[101],&BTreeMap::new());assert!(!x.needed_readings(&[ (101,0) ]).contains_key(&2));x.observe(&[],&BTreeMap::new());
  x.observe(&[103],&BTreeMap::from([(3,Some(false))]));x.observe(&[],&BTreeMap::from([(3,Some(true))]));
  x.observe(&[102],&BTreeMap::new());assert!(!x.needed_readings(&[(102,0)]).contains_key(&2));x.disconnect("death or teleport");assert!(!x.needed_readings(&[]).contains_key(&2));assert_eq!(x.wins,BTreeSet::from([3]));
  assert!(x.mark_group_to(2,true));assert!(x.mark_group_to(2,true));assert_eq!(x.wins,BTreeSet::from([2,3]));assert_eq!(x.seen,vec![(2,vec![1,2]),(3,vec![3])]);assert_eq!(x.held_focus,Some(2));
  let mut restored=t();restored.layout.groups.get_mut(&2).unwrap().flag=None;restored.restore(&x.serialize()).unwrap();assert_eq!(restored.wins,x.wins);assert_eq!(restored.held_focus,Some(2));
 }
 #[test]fn new_encounter_releases_old_focus_but_retry_does_not(){
  let mut x=t();let p=Place{id:4,source:4,name:"new".into(),codes:vec!["O04".into()],group:4};
  x.layout.places.insert(4,p);x.layout.groups.insert(4,Group{id:4,main:true,flag:Some(44),members:vec![4]});x.layout.gauge.insert(104,4);
  x.mark_group(2);x.mark_group(3);x.mark_group(2);x.mark_group(2);assert_eq!(x.held_focus,Some(2));
  x.observe(&[103],&BTreeMap::new());x.observe(&[],&BTreeMap::new());assert_eq!(x.held_focus,Some(2));
  x.observe(&[104],&BTreeMap::from([(4,Some(false))]));assert_eq!(x.held_focus,None);assert_eq!(x.seen.iter().map(|(g,_)|*g).collect::<Vec<_>>(),vec![2,3,4]);assert_eq!(x.wins.len(),2);
 }
 #[test]fn held_focus_respects_main_filter_and_does_not_invent_save_data(){
  let mut x=t();
  x.mark_group(3);x.mark_group(2);x.mark_group(3);x.mark_group(3);
  assert_eq!(x.held_focus,Some(3));assert!(x.snapshot().contains("\"trailFocus\":{\"reveal\":1,\"id\":3"));
  x.mode=Mode::Main;assert!(x.snapshot().contains("\"trailFocus\":null"));assert_eq!(x.wins.len(),2);
  x.mode=Mode::All;let saved=x.serialize();let corrupt=saved.replace("focus:3","focus:999");let mut y=t();y.restore(&corrupt).unwrap();
  assert_eq!(y.held_focus,None);assert_eq!(y.seen,x.seen);assert_eq!(y.wins,x.wins);
  x.clear("next-run".into());assert_eq!(x.held_focus,None);assert!(x.wins.is_empty());assert!(x.seen.is_empty());
 }
 #[test]fn explicit_win_value_is_idempotent_across_tabs(){
  let mut x=t();
  assert!(x.mark_group_to(2,true));assert!(x.mark_group_to(2,true));assert_eq!(x.wins,BTreeSet::from([2]));
  assert!(x.mark_group_to(2,false));assert!(x.mark_group_to(2,false));assert!(x.wins.is_empty());
  assert!(!x.mark_group_to(999,false));assert!(!x.mark_group_to(999,true));
 }
 #[test]fn mark_victory_cannot_toggle_or_apply_to_new_arena(){
  let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  x.observe(&[103],&BTreeMap::from([(3,Some(false))]));
  assert!(!x.mark_last(Some(2)));assert!(x.wins.is_empty());assert!(x.mark_last(Some(3)));assert!(!x.mark_last(Some(3)));assert!(!x.mark_last(None));
  assert_eq!(x.wins,BTreeSet::from([3]));assert!(x.mark_group(3));assert!(x.wins.is_empty());
 }
 #[test]fn stale_action_token_is_rejected_after_new_run(){
  let mut x=t();let old=x.run.clone();
  assert!(x.accepts_action_run(Some(&old)));
  x.clear("replacement".into());assert!(!x.accepts_action_run(Some(&old)));
  assert!(x.accepts_action_run(Some("replacement")));assert!(x.accepts_action_run(None));
 }
 #[test]fn failed_manual_save_does_not_change_live_state_or_retry_twice(){
  let mut x=t();x.deaths=4;x.observe(&[1],&BTreeMap::from([(2,Some(false))]));
  let before=x.snapshot();
  let failed=x.manual_transaction(|next|{next.deaths+=1;next.mark_group_to(2,true)},|_|Err::<(),_>("disk full"));
  assert_eq!(failed,Err("disk full"));assert_eq!(x.snapshot(),before);
  let mut disk=String::new();
  assert_eq!(x.manual_transaction(|next|{next.deaths+=1;next.mark_group_to(2,true)},|next|{disk=next.serialize();Ok::<(),()>(())}),Ok(true));
  assert_eq!(x.deaths,5);assert!(x.wins.contains(&2));let mut restored=t();restored.restore(&disk).unwrap();assert_eq!(restored.deaths,5);assert!(restored.wins.contains(&2));
 }
 #[test]fn dashboard_hides_unseen_replacements(){let mut x=t();let d=x.dashboard();assert!(!d.contains("secret"));assert!(!d.contains("first"));x.layout.vanilla=true;assert!(x.dashboard().contains("secret"));}
 #[test]fn phase_history_json_keeps_each_revealed_phase(){
  let mut x=t();
  x.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  let d=x.dashboard();assert!(d.contains("\"entity\":1,\"active\":true"));assert!(!d.contains("secret"));assert!(d.contains("\"wins\":0"));
  x.observe(&[102],&BTreeMap::from([(2,Some(false))]));
  let d=x.dashboard();assert!(d.contains("\"entity\":1,\"active\":false"));assert!(d.contains("\"entity\":2,\"active\":true"));assert!(d.contains("\"wins\":0"));
  x.observe(&[],&BTreeMap::from([(2,Some(true))]));assert_eq!(x.wins.len(),1);let d=x.dashboard();assert!(d.contains("\"entity\":1,\"active\":false"));assert!(d.contains("\"entity\":2,\"active\":false"));
  let v=x.serialize();let mut y=t();y.restore(&v).unwrap();let d=y.dashboard();assert!(d.contains("\"phases\":[{\"code\":\"O01\",\"name\":\"first\",\"entity\":1,\"active\":false"));assert!(d.contains("{\"code\":\"O02\",\"name\":\"secret\",\"entity\":2,\"active\":false"));assert!(d.contains("\"wins\":1"));
 }
 #[test]fn offset_counts_all_portraits_of_prior_groups(){
  let mut x=t();x.reveal(2,1);x.reveal(2,2);
  for id in 4..20{ x.layout.places.insert(id,Place{id,source:id,name:format!("boss{id}"),codes:vec!["O03".into()],group:id});x.layout.groups.insert(id,Group{id,main:false,flag:None,members:vec![id]});x.reveal(id,id);}
  let d=x.snapshot();assert!(d.contains("\"offset\":6"));assert!(d.contains("\"phaseOffset\":7"));
 }
 #[test]fn snapshot_reports_old_observed_phases_and_undo_without_spoilers(){
  let mut x=t();x.reveal(2,1);
  for id in 4..20{x.layout.places.insert(id,Place{id,source:id,name:format!("boss{id}"),codes:vec!["O03".into()],group:id});x.layout.groups.insert(id,Group{id,main:false,flag:None,members:vec![id]});x.reveal(id,id);}
  let d=x.snapshot();assert!(d.contains("\"seenStatus\":[[2,false,false]"));assert!(d.contains("\"pastPhases\":[]"));assert!(!d.contains("secret"));
  x.reveal(2,2);x.mark_group(2);
  let d=x.snapshot();assert!(d.contains("\"seenStatus\":[[2,true,false]"));let tail=d.split("\"pastPhases\":").nth(1).unwrap();assert!(tail.contains("secret"));assert!(tail.contains("first"));assert!(!d.contains("third"));assert!(d.contains("\"wins\":1"));
  x.mark_group(2);let d=x.snapshot();assert!(d.contains("\"seenStatus\":[[2,false,false]"));assert!(d.contains("\"wins\":0"));
 }
 #[test]fn release_unknown_new_gauge_cannot_complete_previous_arena(){
  let mut t=t();t.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  t.observe(&[9999999],&BTreeMap::from([(2,Some(true))]));assert!(t.wins.is_empty(),"unknown new boss wrongly completed prior arena");
  assert!(t.active.is_empty());
 }
 #[test]fn release_simultaneous_two_arena_gauges_count_independently(){
  let mut t=t();t.observe(&[101,103],&BTreeMap::from([(2,Some(false)),(3,Some(false))]));assert_eq!(t.active.len(),2);
  t.observe(&[101,103],&BTreeMap::from([(2,Some(true)),(3,Some(false))]));assert_eq!(t.wins,BTreeSet::from([2]));assert_eq!(t.active,vec![(3,3)]);
  t.observe(&[103],&BTreeMap::from([(3,Some(true))]));assert_eq!(t.wins,BTreeSet::from([2,3]));
  t.observe(&[101,103],&BTreeMap::from([(2,Some(true)),(3,Some(true))]));assert_eq!(t.wins.len(),2);assert!(t.active.is_empty());
 }
 #[test]fn release_corrupt_restore_preserves_existing_progress_and_deaths(){
  let mut t=t();t.observe(&[101],&BTreeMap::from([(2,Some(false))]));t.deaths=7;let before=t.serialize();let active=t.active.clone();
  for s in [before.replace("2:1","2:1,1"),before.replace("2:1","2:3"),before.replace("2:1","999:1"),before.replace("\n7\n","\n4294967296\n"),before.replace("\nrun\n","\n../bad\n")]{assert!(t.restore(&s).is_err(),"bad restore accepted {s}");assert_eq!(t.serialize(),before);assert_eq!(t.active,active);}
 }
 #[test]fn release_randomized_full_roster_deterministic_retries_and_flags(){
  let mut l=crate::live_map::test_vanilla_layout();l.vanilla=false;l.seed=42;l.digest="full-audit".into();l.map_gauge.clear();l.gauge=l.places.keys().map(|&id|(id,id)).collect();
  let main=include_str!("../research/er-major44-static.tsv").lines().filter_map(|x|x.trim().parse::<u32>().ok()).collect::<BTreeSet<_>>();
  for g in l.groups.values_mut(){g.main=main.contains(&g.id);if g.id!=2051450720{g.flag=Some(g.id)}}
  let mut ids=l.groups.keys().copied().collect::<Vec<_>>();let mut rnd=1234567u64;for i in (1..ids.len()).rev(){rnd=rnd.wrapping_mul(6364136223846793005).wrapping_add(1);ids.swap(i,(rnd as usize)%(i+1));}
  let mut t=Tracker::new(l,"audit-run".into());for (index,g) in ids.iter().enumerate(){let phases=t.layout.groups[g].members.clone();
   for &d in &phases {t.observe(&[d],&BTreeMap::from([(*g,Some(false))]));t.observe(&[],&BTreeMap::from([(*g,Some(false))]));t.observe(&[d],&BTreeMap::from([(*g,Some(false))]));assert!(!t.wins.contains(g));}
   if *g==2051450720{assert!(t.mark_group_to(*g,true));}else{t.observe(&[],&BTreeMap::from([(*g,Some(true))]));}
   assert_eq!(t.wins.len(),index+1);t.observe(&phases,&BTreeMap::from([(*g,Some(true))]));assert_eq!(t.wins.len(),index+1);
  }
  assert_eq!(t.seen.len(),208);assert_eq!(t.wins.len(),208);let json=t.snapshot();assert!(json.contains("\"mainTotal\":44,\"mainWins\":44,\"allTotal\":208,\"allWins\":208"));
  let serialized=t.serialize();let mut restored=Tracker::new(t.layout.clone(),"new".into());restored.restore(&serialized).unwrap();assert_eq!(restored.serialize(),serialized);restored.mode=Mode::Main;assert!(restored.snapshot().contains("\"total\":44"));assert_eq!(restored.wins.len(),208);
 }
 #[test]fn phase_reveal_and_win_once(){let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(false))]));assert!(!x.snapshot().contains("secret"));x.observe(&[],&BTreeMap::from([(2,Some(false))]));assert!(x.snapshot().contains("first"));assert!(x.wins.is_empty());x.observe(&[102],&BTreeMap::from([(2,Some(false))]));assert!(x.snapshot().contains("secret"));x.observe(&[],&BTreeMap::from([(2,Some(true))]));assert_eq!(x.wins.len(),1);x.observe(&[102],&BTreeMap::from([(2,Some(true))]));assert_eq!(x.wins.len(),1);}
 #[test]fn other_arena_side_effect_and_disconnect(){let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(false))]));x.observe(&[103],&BTreeMap::from([(2,Some(true)),(3,Some(false))]));assert!(!x.wins.contains(&2));x.disconnect("closed");x.observe(&[],&BTreeMap::from([(3,Some(true))]));assert!(x.wins.is_empty());}
 #[test]fn initial_true_not_win_and_save_restore(){let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(true))]));assert!(x.wins.is_empty());x.deaths=3;let text=x.serialize();let mut y=t();y.restore(&text).unwrap();assert_eq!(y.deaths,3);assert!(y.snapshot().contains("first"));assert!(!y.snapshot().contains("secret"));assert!(y.active.is_empty());}
 #[test]fn vanilla_baseline_is_real_flags_without_fabricated_order(){
  let mut x=t();x.layout.vanilla=true;
  assert!(x.import_baseline(&BTreeMap::from([(2,Some(true)),(3,Some(false)),(999,Some(true))])));
  assert_eq!(x.wins.len(),1);assert!(x.seen.is_empty());assert_eq!(x.deaths,0);
  let mut y=t();y.layout.vanilla=true;y.restore(&x.serialize()).unwrap();assert_eq!(y.wins,x.wins);assert!(y.seen.is_empty());
  let mut z=t();assert!(z.restore(&x.serialize()).is_err());assert!(!z.import_baseline(&BTreeMap::from([(2,Some(true))])));
 }
 #[test]fn both_counters_independent_of_view(){
  let mut x=t();x.mark_group(2);x.mark_group(3);assert_eq!(x.wins.len(),2);let saved=x.serialize();let mut y=t();y.restore(&saved).unwrap();
  for mode in [Mode::Main,Mode::All]{y.mode=mode;let d=y.snapshot();assert!(d.contains("\"mainTotal\":1,\"mainWins\":1,\"allTotal\":2,\"allWins\":2"));}
 }
 #[test]fn transient_unknown_flag_after_defeat_is_retried(){
  let mut x=t();
  x.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  x.observe(&[],&BTreeMap::from([(2,None)]));
  assert!(x.wins.is_empty());assert!(x.needed_readings(&[]).contains_key(&2));
  x.observe(&[],&BTreeMap::from([(2,Some(true))]));
  assert_eq!(x.wins,BTreeSet::from([2]));
  x.observe(&[],&BTreeMap::from([(2,Some(true))]));assert_eq!(x.wins.len(),1);
 }
 #[test]fn unknown_flag_is_bounded_and_disconnect_still_cancels(){
  let mut x=t();x.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  for _ in 0..48{x.observe(&[],&BTreeMap::from([(2,None)]));}
  assert!(!x.needed_readings(&[]).contains_key(&2));
  x.observe(&[],&BTreeMap::from([(2,Some(true))]));assert!(x.wins.is_empty());
  x.observe(&[101],&BTreeMap::from([(2,Some(false))]));
  x.observe(&[],&BTreeMap::from([(2,None)]));
  x.disconnect("closed");x.observe(&[],&BTreeMap::from([(2,Some(true))]));assert!(x.wins.is_empty());
 }
 #[test]fn modes_share_state(){let mut x=t();x.observe(&[103],&BTreeMap::from([(3,Some(false))]));x.observe(&[],&BTreeMap::from([(3,Some(true))]));assert_eq!(x.wins.len(),1);x.mode=Mode::Main;assert!(x.snapshot().contains("\"wins\":0"));x.mode=Mode::All;assert!(x.snapshot().contains("\"wins\":1"));}
}


#[cfg(test)]mod perf_test{
 use super::*;
 #[test]fn cached_variants_equal_original(){
  let l=crate::live_map::test_vanilla_layout();
  let t=Tracker::new(l,"perf".into());
  for p in t.layout.places.values(){for c in &p.codes{assert_eq!(t.variant(p,c),t.layout.portrait_variant(p,c));}}
 }
 #[test]fn snapshot_compact_history_size(){
  let l=crate::live_map::test_vanilla_layout();
  let mut t=Tracker::new(l,"perf".into());t.seen=t.layout.groups.values().map(|g|(g.id,g.members.clone())).collect();t.wins=t.layout.groups.keys().copied().collect();
  let text=t.snapshot();let base=text.find(",\"seenStatus\":").unwrap()+1;
  let overhead=text.len()-base;
  println!("full revealed {} encounters, snapshot {base} -> {} bytes, additional history {overhead} bytes",t.seen.len(),text.len());
  assert!(overhead<25000);
 }
 #[test]#[ignore]fn perf_dashboard(){
  let l=crate::live_map::test_vanilla_layout();
  let mut t=Tracker::new(l,"perf".into());
  let all=t.layout.groups.values().map(|g|(g.id,g.members.clone())).collect::<Vec<_>>();
  t.seen=all;t.wins=t.layout.groups.keys().copied().collect();
  let text=t.dashboard();let digest=crate::sha256::hex(text.as_bytes());let start=std::time::Instant::now();
  for _ in 0..500{std::hint::black_box(t.dashboard());}
  println!("dashboard bytes={} sha256={} 500x_ms={:.2}",text.len(),digest,start.elapsed().as_secs_f64()*1000.);
 }
}
