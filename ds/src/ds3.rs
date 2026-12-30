//! DS3 research adapter, independently derived from local game events and executable.
//! Experimental: all runtime readings remain UNVERIFIED until a live offline test.
use std::collections::{BTreeMap,BTreeSet};

pub const EXPECTED_HASH: &str = "ef5e07c55222f14ffddecf2c724a0c2a95cef0d4da0e075b0de0bb108b69498c";
pub const FLAG_MANAGER_RVA:u64=0x4752f68;
pub const REGION_MANAGER_RVA:u64=0x475abd0;
pub const GAUGE_MANAGER_RVA:u64=0x4763258;
pub const GAUGE_OFFSET:u64=0x1af8;
pub const GAUGE_STRIDE:u64=0x98;
pub const GAUGE_COUNT:u64=3;
/// Final arena entity, victory flag, additional destination phase if present.
/// Events in both Vanilla and current randomizer confirmed these 25 flags statically.
pub const ARENAS:&[(u32,u32,Option<u32>)]=&[
 (3000800,13000800,None),(3000830,13000830,None),(3000899,13000890,None),
 (3010800,13010800,None),(3100800,13100800,None),(3200800,13200800,None),
 (3200851,13200850,Some(3200850)),(3300801,13300800,None),(3300850,13300850,None),
 (3410830,13410830,Some(3410832)),(3500800,13500800,None),(3700800,13700800,None),
 (3700850,13700850,None),(3800800,13800800,None),(3800830,13800830,None),
 (3900800,13900800,None),(4000800,14000800,None),(4000830,14000830,None),
 (4100800,14100800,None),(4500800,14500800,Some(4500801)),(4500860,14500860,None),
 (5000801,15000800,None),(5100800,15100800,None),(5100850,15100850,None),
 (5110800,15110800,Some(5110801)),
];
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Arena {pub destination:u32,pub flag:u32,pub portraits:Vec<u32>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Mapping {pub seed:u32,pub arenas:Vec<Arena>}
fn entity(line:&str)->Result<(u32,&str),String>{
 let (_,tail)=line.split_once(" (#").ok_or("missing entity")?;
 let (id,rest)=tail.split_once(')').ok_or("missing terminator")?;
 Ok((id.parse().map_err(|_|"invalid entity")?,rest))
}
pub fn parse(input:&str,seed:u32)->Result<Mapping,String>{
 if input.len()>16*1024*1024{return Err("log exceeds 16 MiB".into())}
 let legal:BTreeSet<_>=ARENAS.iter().flat_map(|&(id,_,extra)|[Some(id),extra].into_iter().flatten()).collect();
 let mut seeds=Vec::new();let mut rows=BTreeMap::new();let mut sources=BTreeSet::new();
 let mut active=false;let mut found=false;
 for raw in input.lines(){
  let l=raw.trim().trim_start_matches('\u{feff}');
  if let Some(h)=l.strip_prefix("Options and seed:"){
   for s in h.split_whitespace().filter_map(|s|s.strip_prefix("seed:")){
    seeds.push(s.parse::<u32>().map_err(|_|"invalid seed")?);
   }
  }
  if l=="-- Boss placements"{if found{return Err("duplicate boss section".into())}found=true;active=true;continue}
  if l.starts_with("--"){active=false}
  if !active||l.is_empty(){continue}
  let l=l.strip_prefix("Replacing ").ok_or("unexpected boss row")?;
  let (dest,tail)=entity(l)?;
  let (_,rhs)=tail.strip_prefix(" in ").ok_or("missing location")?.split_once(": ").ok_or("missing replacement")?;
  let (source,tail)=entity(rhs)?;
  if !tail.starts_with(" from ")||!legal.contains(&source)||!legal.contains(&dest){return Err("unknown or invalid boss placement".into())}
  if rows.insert(dest,source).is_some()||!sources.insert(source){return Err("duplicate boss entity".into())}
 }
 if seeds!=[seed]||!found||rows.len()!=29||sources!=legal{return Err("wrong seed or incomplete/unsupported layout".into())}
 let mut arenas=Vec::new();
 for &(dest,flag,extra) in ARENAS{
  let mut portraits=vec![];
  if let Some(phase)=extra{portraits.push(rows.remove(&phase).ok_or("missing first phase")?)}
  portraits.push(rows.remove(&dest).ok_or("missing final phase")?);
  arenas.push(Arena{destination:dest,flag,portraits});
 }
 Ok(Mapping{seed,arenas})
}
/// Count final flags only; unknown stays unknown. Never count the four extra icons as arenas.
pub fn progress(map:&Mapping,mut flag:impl FnMut(u32)->Option<bool>)->(usize,usize,usize){
 let(mut wins,mut icons,mut unknown)=(0,0,0);
 for a in &map.arenas{match flag(a.flag){Some(true)=>{wins+=1;icons+=a.portraits.len()},Some(false)=>{},None=>unknown+=1}}
 (wins,icons,unknown)
}
pub trait ReadMemory{
 fn bytes(&self,address:u64,size:usize)->Option<Vec<u8>>;
 fn u8(&self,a:u64)->Option<u8>{self.bytes(a,1)?.first().copied()}
 fn u32(&self,a:u64)->Option<u32>{Some(u32::from_le_bytes(self.bytes(a,4)?.try_into().ok()?))}
 fn u64(&self,a:u64)->Option<u64>{Some(u64::from_le_bytes(self.bytes(a,8)?.try_into().ok()?))}
}
fn ptr(m:&impl ReadMemory,a:u64)->Option<u64>{let p=m.u64(a)?;(0x10000..0x0000_8000_0000_0000).contains(&p).then_some(p)}
pub struct FlagLayout{base:u64,manager:u64,groups:u64,regions:BTreeMap<(u32,u32),u32>}
impl FlagLayout{
 pub fn from_memory(m:&impl ReadMemory,base:u64)->Option<Self>{
  let manager=ptr(m,base.checked_add(FLAG_MANAGER_RVA)?)?;
  if m.u8(manager+0x228)?!=1{return None}
  let groups=ptr(m,manager+0x218)?;
  let region_manager=ptr(m,base.checked_add(REGION_MANAGER_RVA)?)?;
  let table=ptr(m,region_manager+0x10)?;
  let count=m.u32(table+8)?;
  if count==0||count>90{return None}
  let records=ptr(m,table+0x10)?;
  let mut regions=BTreeMap::new();
  for i in 0..count{
   let record=records+u64::from(i)*0x38;
   let area=m.u8(record+0xb)? as u32;
   let sub_count=m.u32(record+0x20)?;
   if sub_count>100{return None}
   if sub_count==0{continue}
   let sub=ptr(m,record+0x28)?;
   for j in 0..sub_count{
    let r=sub+u64::from(j)*0x70;
    let code=m.u32(r+8)?;
    let a=code>>24;let block=(code>>16)&255;
    let index=m.u32(r+0x20)?.checked_add(1)?;
    if a!=area||index>512{return None} // DS3 contains special block 90 entries; skip them for decimal boss flags.
    if block>9{continue}
    if regions.insert((a,block),index).is_some(){return None}
   }
  }
  Some(Self{base,manager,groups,regions})
 }
 pub fn coherent(&self,m:&impl ReadMemory)->bool{
  ptr(m,self.base+FLAG_MANAGER_RVA)==Some(self.manager)&&m.u8(self.manager+0x228)==Some(1)&&ptr(m,self.manager+0x218)==Some(self.groups)
 }
 pub fn read(&self,m:&impl ReadMemory,id:u32)->Option<bool>{
  if id>99_999_999||!self.coherent(m){return None}
  let category=id/10_000_000;let area=(id/100_000)%100;let block=(id/10_000)%10;let group=(id/1000)%10;let bit=id%1000;
  let index=if area==0&&block==0{0}else{*self.regions.get(&(area,block))?};
  let category=ptr(m,self.groups+u64::from(category)*24)?;
  let bits=ptr(m,category+u64::from(index)*0xa8+u64::from(group)*16)?;
  Some(m.u32(bits+u64::from(bit/32)*4)?&(1u32<<(31-bit%32))!=0)
 }
}
/// Raw boss gauge records. Handle-to-entity mapping still requires live verification.
/// None means unreadable, not "not fighting".
pub fn gauges(m:&impl ReadMemory,base:u64)->Option<Vec<(u32,u32)>>{
 let manager=ptr(m,base.checked_add(GAUGE_MANAGER_RVA)?)?;
 let mut out=Vec::new();
 for i in 0..GAUGE_COUNT{
  let a=manager+GAUGE_OFFSET+i*GAUGE_STRIDE;
  let name=m.u32(a)?;let handle=m.u32(a+4)?;
  if name==u32::MAX&&handle==u32::MAX{continue}
  if name==u32::MAX||handle==u32::MAX{return None}
  out.push((name,handle))
 }
 Some(out)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn all_seven_logs(){
  for (input,seed) in [
   (include_str!("../research/ds3-fixtures/620000003.txt"),620000003),
   (include_str!("../research/ds3-fixtures/620000008.txt"),620000008),
   (include_str!("../research/ds3-fixtures/620000004.txt"),620000004),
   (include_str!("../research/ds3-fixtures/620000007.txt"),620000007),
   (include_str!("../research/ds3-fixtures/620000006.txt"),620000006),
   (include_str!("../research/ds3-fixtures/620000002.txt"),620000002),
   (include_str!("../research/ds3-fixtures/620000005.txt"),620000005),
  ]{
   let map=parse(input,seed).unwrap();assert_eq!(map.arenas.len(),25);
   assert_eq!(progress(&map,|_|Some(true)),(25,29,0));
   assert_eq!(progress(&map,|id|Some(id==13200850)),(1,2,0));
   assert_eq!(progress(&map,|_|None),(0,0,25));
   assert!(parse(input,seed.wrapping_add(1)).is_err());
  }
 }
 #[derive(Default)]struct Fake(BTreeMap<u64,u8>);
 impl Fake{fn put(&mut self,a:u64,b:&[u8]){for(i,v)in b.iter().enumerate(){self.0.insert(a+i as u64,*v);}}fn q(&mut self,a:u64,v:u64){self.put(a,&v.to_le_bytes())}fn d(&mut self,a:u64,v:u32){self.put(a,&v.to_le_bytes())}}
 impl ReadMemory for Fake{fn bytes(&self,a:u64,n:usize)->Option<Vec<u8>>{(0..n).map(|i|self.0.get(&(a+i as u64)).copied()).collect()}}
 #[test]fn fake_flag_and_gauge(){
  let mut m=Fake::default();let b=0x140000000;
  m.q(b+FLAG_MANAGER_RVA,0x100000);m.put(0x100228,&[1]);m.q(0x100218,0x200000);
  m.q(b+REGION_MANAGER_RVA,0x300000);m.q(0x300010,0x310000);m.d(0x310008,1);m.q(0x310010,0x320000);m.put(0x32000b,&[40]);m.d(0x320020,1);m.q(0x320028,0x330000);m.d(0x330008,0x28000000);m.d(0x330020,16);
  m.q(0x200018,0x400000);m.q(0x400000+17*0xa8,0x410000);m.d(0x410000+25*4,1<<31);
  let layout=FlagLayout::from_memory(&m,b).unwrap();assert_eq!(layout.read(&m,14000800),Some(true));assert_eq!(layout.read(&m,14000801),Some(false));
  m.q(b+GAUGE_MANAGER_RVA,0x500000);for i in 0..3{m.q(0x500000+GAUGE_OFFSET+i*GAUGE_STRIDE,u64::MAX)}
  assert_eq!(gauges(&m,b),Some(vec![]));m.d(0x500000+GAUGE_OFFSET,150000);m.d(0x500000+GAUGE_OFFSET+4,123);
  assert_eq!(gauges(&m,b),Some(vec![(150000,123)]));m.put(0x100228,&[0]);assert_eq!(layout.read(&m,14000800),None);
 }
}

/// DS3 world entity table, derived from local game entity lookup.
/// The tutorial arena/handle was verified live with Crystal Sage replacing Gundyr.
pub const WORLD_MANAGER_RVA:u64=0x477fdb8;
/// Resolve only exact handle matches in the installed map's sorted entity table.
/// An ambiguous or unavailable mapping yields None, never a guessed active boss.
pub fn gauge_entity(m:&impl ReadMemory,base:u64,handle:u32)->Option<u32>{gauge_entity_with_aliases(m,base,handle,&BTreeMap::new())}
pub fn gauge_entity_with_aliases(m:&impl ReadMemory,base:u64,handle:u32,aliases:&BTreeMap<u32,u32>)->Option<u32>{
 if handle==u32::MAX{return None}
 let world=ptr(m,base.checked_add(WORLD_MANAGER_RVA)?)?;
 let maps=m.u32(world+0xc0)?;if maps==0||maps>128{return None}
 let mut candidates:BTreeSet<_>=ARENAS.iter().flat_map(|&(id,_,extra)|[Some(id),extra].into_iter().flatten()).collect();
 // Named additional combatants in multi-entity encounters; arena grouping is separate.
 candidates.extend([5000802,4500861]);
 candidates.extend(aliases.keys().copied());
 let mut found=None;
 for i in 0..maps{
  let map=ptr(m,world+0xc8+u64::from(i)*8)?;
  let n=m.u32(map+0xa8)?;if n==0{continue} if n>50000{return None}
  let table=ptr(m,map+0xb0)?;
  for &id in &candidates{
   let(mut lo,mut hi)=(0,n);
   while lo<hi{let mid=lo+(hi-lo)/2;let entity=m.u32(table+u64::from(mid)*8)?;if entity<id{lo=mid+1}else{hi=mid}}
   if lo<n&&m.u32(table+u64::from(lo)*8)?==id&&m.u32(table+u64::from(lo)*8+4)?==handle{
    if found.is_some_and(|x|x!=id){return None}found=Some(id);
   }
  }
 }
 found.map(|id|aliases.get(&id).copied().unwrap_or(id))
}