//! Independently observed Elden Ring event flag layout (Steam build 25827938).
//! Read-only. Unknown storage types and builds are deliberately rejected.
pub const EXE_HASH:&str="f9118fea2cfd8fa3901e8060bfadb1552cb2471771ded8a5b662c4e298ffb328";
pub const MANAGER_RVA:u64=0x3d6f4d8;
pub trait ReadMemory {
 fn bytes(&self,address:u64,n:usize)->Option<Vec<u8>>;
 fn u8(&self,a:u64)->Option<u8>{self.bytes(a,1)?.first().copied()}
 fn u32(&self,a:u64)->Option<u32>{Some(u32::from_le_bytes(self.bytes(a,4)?.try_into().ok()?))}
 fn u64(&self,a:u64)->Option<u64>{Some(u64::from_le_bytes(self.bytes(a,8)?.try_into().ok()?))}
}
fn ptr(p:u64)->Option<u64>{(0x10000..0x800000000000).contains(&p).then_some(p)}
pub struct Flags{base:u64,manager:u64,storage:u64,head:u64,capacity:u32}
impl Flags{
 pub fn open(m:&impl ReadMemory,base:u64)->Option<Self>{
  let manager=ptr(m.u64(base.checked_add(MANAGER_RVA)?)?)?;
  if m.u32(manager+0x1c)?!=1000||m.u32(manager+0x20)?!=125{return None}
  let capacity=m.u32(manager+0x24)?;if capacity==0||capacity>1_000_000{return None}
  let storage=ptr(m.u64(manager+0x28)?)?;let head=ptr(m.u64(manager+0x38)?)?;
  if m.u8(head+25)?!=1{return None}
  Some(Self{base,manager,storage,head,capacity})
 }
 pub fn coherent(&self,m:&impl ReadMemory)->bool{
  m.u64(self.base+MANAGER_RVA)==Some(self.manager)&&m.u32(self.manager+0x1c)==Some(1000)&&m.u32(self.manager+0x20)==Some(125)
    &&m.u32(self.manager+0x24)==Some(self.capacity)&&m.u64(self.manager+0x28)==Some(self.storage)&&m.u64(self.manager+0x38)==Some(self.head)
 }
 pub fn read(&self,m:&impl ReadMemory,flag:u32)->Option<bool>{
  if !self.coherent(m){return None}
  let key=flag/1000;let bit=flag%1000;
  let mut node=ptr(m.u64(self.head+8)?)?;
  for _ in 0..64{
   if node==self.head{return None}
   let bytes=m.bytes(node,56)?;
   let q=|i:usize|->Option<u64>{Some(u64::from_le_bytes(bytes.get(i..i+8)?.try_into().ok()?))};
   let d=|i:usize|->Option<u32>{Some(u32::from_le_bytes(bytes.get(i..i+4)?.try_into().ok()?))};
   if *bytes.get(25)?!=0{return None}
   let k=d(32)?;
   if key==k{
    if d(40)?!=1{return None}
    let idx=q(48)?;if idx>=u64::from(self.capacity){return None}
    let address=self.storage.checked_add(idx.checked_mul(125)?)?.checked_add(u64::from(bit/8))?;
    let value=m.u8(address)?;
    return self.coherent(m).then_some(value & (0x80>>(bit%8))!=0)
   }
   let next=ptr(q(if key<k{0}else{16})?)?;
   if next==node{return None}node=next;
  }None
 }
}
/// Actual boss HUD table, independently located in CSFeManImp.
/// Each 0x20-byte slot uses a 32-bit name and a 64-bit entity handle.
pub fn gauges(m:&impl ReadMemory,base:u64)->Option<Vec<(u32,u64)>>{
 let manager=ptr(m.u64(base.checked_add(0x3d72910)?)?)?;
 if m.u64(manager)?!=base.checked_add(0x2aa2af8)?{return None}
 let mut out=Vec::new();
 for i in 0..3{
  let a=manager+0x5bf0+i*0x20;
  let b=m.bytes(a,16)?;
  let name=u32::from_le_bytes(b[0..4].try_into().ok()?);
  let handle=u64::from_le_bytes(b[8..16].try_into().ok()?);
  if name==u32::MAX&&handle==u64::MAX{continue}
  if name==u32::MAX||name==0||handle==u64::MAX||handle==0{return None}
  out.push((name,handle));
 }
 if m.u64(base+0x3d72910)!=Some(manager){return None}
 Some(out)
}

/// The local character's map is independent of the requested boss gauge.
/// Stale gauges may survive loading a different map (observed after Chapel death).
pub fn player_map(m:&impl ReadMemory,base:u64)->Option<u32>{
 let world=ptr(m.u64(base.checked_add(0x3d6d018)?)?)?;
 if m.u64(world)?!=base.checked_add(0x2a509d0)?{return None}
 let player=ptr(m.u64(world+0x1e508)?)?;
 if m.u64(player)?!=base.checked_add(0x2a81cb0)?{return None}
 let a=m.u32(player+0x30)?;let b=m.u32(player+0x38)?;
 let area=a>>24;
 if !(10..=61).contains(&area)||b>>24!=area{return None}
 if area<60&&a>>16!=b>>16{return None}
 if m.u64(base+0x3d6d018)!=Some(world)||m.u64(world+0x1e508)!=Some(player){return None}
 Some(a)
}
/// A validated player object is an ephemeral session guard only, never a
/// persistent character or NG+ identity. Pointer changes revoke confirmation.
pub fn player_instance(m:&impl ReadMemory,base:u64)->Option<u64>{
 let map=player_map(m,base)?;
 let world=ptr(m.u64(base.checked_add(0x3d6d018)?)?)?;
 let player=ptr(m.u64(world+0x1e508)?)?;
 if m.u64(world)?!=base.checked_add(0x2a509d0)?||m.u64(player)?!=base.checked_add(0x2a81cb0)?{return None}
 if player_map(m,base)?!=map||m.u64(base+0x3d6d018)!=Some(world)||m.u64(world+0x1e508)!=Some(player){return None}
 Some(player)
}
/// Open-world grid tiles can cross boundaries during a legitimate fight. Do not
/// require an exact tile there; for separate dungeons compare area and block.
pub fn same_map(map:u32,handle:u64)->bool{
 let boss=(handle>>32) as u32;let area=map>>24;let other=boss>>24;
 if area!=other{return false}
 if area==60||area==61{return true}
 map>>16==boss>>16
}
pub fn active_gauges(m:&impl ReadMemory,base:u64)->Option<Vec<(u32,u64)>>{
 let map=player_map(m,base)?;
 let mut g=gauges(m,base)?;
 if player_map(m,base)?!=map{return None}
 g.retain(|&(_,handle)|same_map(map,handle));
 Some(g)
}
#[cfg(windows)]
pub fn diagnostic(pid:u32,base:u64,ids:&[u32])->Result<(),String>{
 if ids.is_empty()||ids.len()>512{return Err("Provide 1 to 512 flag IDs".into())}
 // Do not bypass the normal offline/anti-cheat and exact-build gates for diagnostics.
 let p=crate::live_windows::Game::connect()?.ok_or("Offline Elden Ring process unavailable")?;
 if p.pid!=pid||p.base!=base||!p.allowed(){return Err("Diagnostic PID/base differs from verified offline Elden Ring process".into())}
 let flags=Flags::open(&p,base).ok_or("Flag manager unavailable")?;
 if let Some(map)=player_map(&p,base){println!("player map {map:08x}")}
 if let Some(g)=gauges(&p,base){for (name,handle) in g{println!("raw gauge {name} handle {handle:016x}")}}else{println!("raw gauge unavailable")}
 if let Some(g)=active_gauges(&p,base){for (name,handle) in g{println!("active gauge {name} handle {handle:016x}")}}else{println!("active gauge unavailable")}
 for id in ids{if !p.allowed(){return Err("Offline process validation changed".into())}println!("{id}: {}",match flags.read(&p,*id){Some(true)=>"1",Some(false)=>"0",None=>"unknown"})}
 Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;use std::collections::BTreeMap;
 #[derive(Default)]struct Fake(BTreeMap<u64,u8>);
 impl Fake{
  fn put(&mut self,a:u64,b:&[u8]){for(i,x)in b.iter().enumerate(){self.0.insert(a+i as u64,*x);}}
  fn q(&mut self,a:u64,v:u64){self.put(a,&v.to_le_bytes())}fn d(&mut self,a:u64,v:u32){self.put(a,&v.to_le_bytes())}
 }
 impl ReadMemory for Fake{fn bytes(&self,a:u64,n:usize)->Option<Vec<u8>>{(0..n).map(|i|self.0.get(&(a+i as u64)).copied()).collect()}}
 const BASE:u64=0x140000000;const M:u64=0x120000;const H:u64=0x130000;const ROOT:u64=0x140000;const LEFT:u64=0x150000;const DATA:u64=0x160000;
 fn fixture()->Fake{
  let mut m=Fake::default();m.q(BASE+MANAGER_RVA,M);m.d(M+0x1c,1000);m.d(M+0x20,125);m.d(M+0x24,10000);m.q(M+0x28,DATA);m.q(M+0x38,H);m.put(H,&[0;56]);m.put(H+25,&[1]);m.q(H+8,ROOT);
  m.put(ROOT,&[0;56]);m.q(ROOT,LEFT);m.q(ROOT+16,H);m.d(ROOT+32,1042360);m.d(ROOT+40,1);m.q(ROOT+48,5257);
  m.put(LEFT,&[0;56]);m.q(LEFT,H);m.q(LEFT+16,H);m.d(LEFT+32,9);m.d(LEFT+40,1);m.q(LEFT+48,9);
  m.put(DATA+5257*125+100,&[0]);m.put(DATA+9*125+36,&[0]);m
 }
 #[test]fn live_sequence(){let mut m=fixture();let f=Flags::open(&m,BASE).unwrap();assert_eq!(f.read(&m,1042360800),Some(false));m.put(DATA+9*125+36,&[0x20]);assert_eq!(f.read(&m,9290),Some(true));assert_eq!(f.read(&m,1042360800),Some(false));m.put(DATA+9*125+36,&[0]);assert_eq!(f.read(&m,9290),Some(false));m.put(DATA+5257*125+100,&[0x80]);assert_eq!(f.read(&m,1042360800),Some(true));}
 #[test]fn gauge_active_and_idle(){
  let mut m=fixture();let ui=0x200000;m.q(BASE+0x3d72910,ui);m.q(ui,BASE+0x2aa2af8);
  for i in 0..3 {let a=ui+0x5bf0+i*0x20;m.put(a,&[0;16]);m.d(a,u32::MAX);m.q(a+8,u64::MAX);}
  assert_eq!(gauges(&m,BASE),Some(vec![]));
  m.d(ui+0x5bf0,907770500);m.q(ui+0x5bf8,0x1200000011600029);
  assert_eq!(gauges(&m,BASE),Some(vec![(907770500,0x1200000011600029)]));
  m.d(ui+0x5bf0,u32::MAX);assert_eq!(gauges(&m,BASE),None);m.q(ui+0x5bf8,u64::MAX);assert_eq!(gauges(&m,BASE),Some(vec![]));
 }
 #[test]fn different_map_stale_gauge_is_ignored(){
  let mut m=fixture();let ui=0x200000;let world=0x300000;let player=0x330000;
  m.q(BASE+0x3d72910,ui);m.q(ui,BASE+0x2aa2af8);
  m.q(BASE+0x3d6d018,world);m.q(world,BASE+0x2a509d0);m.q(world+0x1e508,player);m.q(player,BASE+0x2a81cb0);
  for i in 0..3{let a=ui+0x5bf0+i*0x20;m.put(a,&[0;16]);m.d(a,u32::MAX);m.q(a+8,u64::MAX);}
  m.d(ui+0x5bf0,907770060);m.q(ui+0x5bf8,0x0a01000010100001);
  m.d(player+0x30,0x3c2a2400);m.d(player+0x38,0x3c2a2400);
  assert_eq!(gauges(&m,BASE).unwrap().len(),1);assert_eq!(active_gauges(&m,BASE),Some(vec![]));
  m.d(player+0x30,0x0a010000);m.d(player+0x38,0x0a010000);assert_eq!(active_gauges(&m,BASE).unwrap().len(),1);
  m.d(player+0x30,0x0a000000);m.d(player+0x38,0x0a000000);assert_eq!(active_gauges(&m,BASE),Some(vec![]));
  assert!(same_map(0x3c2a2400,0x3c2b240012340001));
  assert!(!same_map(0x3c2a2400,0x3d2b240012340001));
 }
 #[test]fn release_flag_cycle_and_short_buffer_do_not_panic_or_guess(){
  let mut m=fixture();let f=Flags::open(&m,BASE).unwrap();
  m.q(ROOT,LEFT);m.q(LEFT,ROOT);assert_eq!(f.read(&m,1000),None);
  m.q(ROOT,LEFT);m.q(LEFT,H);m.0.remove(&(ROOT+55));assert_eq!(f.read(&m,1042360800),None);
 }
 #[test]fn release_open_world_tile_crossing_vs_dungeon_block(){
  for area in [60u64,61]{let a=((area<<24)|0x2a2400) as u32;let h=((area<<24|0x2b2500)<<32)|1;assert!(same_map(a,h));}
  assert!(!same_map(0x0a010000,0x0a02000000000001));assert!(same_map(0x0a010000,0x0a01010000000001));
  assert!(!same_map(0x3c2a2400,0x3d2a240000000001));
 }
 #[test]fn unknown_and_invalid(){let mut m=fixture();let f=Flags::open(&m,BASE).unwrap();assert_eq!(f.read(&m,10000000),None);m.d(ROOT+40,2);assert_eq!(f.read(&m,1042360800),None);m.d(ROOT+40,1);m.q(ROOT+48,10000);assert_eq!(f.read(&m,1042360800),None);m.q(M+0x38,0);assert_eq!(f.read(&m,9290),None);}
}

