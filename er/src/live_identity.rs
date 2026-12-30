//! Independently traced, executable-hash-gated identity fields.
//! A slot is not an immutable creation UUID. Save digests are continuity
//! evidence only. A conflict never silently attaches the old profile.
use crate::{live_flags::{ReadMemory,player_instance},live_profiles::{Scope,atomic_write,read_progress}};
use std::{collections::BTreeMap,fs,io::{Read,Seek,SeekFrom},path::{Path,PathBuf}};
pub type Digest=[u8;16];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Identity{pub slot:u8,pub cycle:u32,pub player:u64}
pub fn identity(m:&impl ReadMemory,base:u64)->Option<Identity>{
 let player=player_instance(m,base)?;
 let gm=m.u64(base+0x3d64fb8)?;
 let pd=m.u64(gm+8)?;
 if m.u64(pd)?!=base+0x29eafa8{return None}
 let clear=m.u32(gm+0x120)?;if clear>9999{return None}
 let sm=m.u64(base+0x3d709a8)?;
 let slot=m.u32(sm+0xac0)?;if slot>9{return None}
 let summary=m.u64(gm+0x78)?;
 if m.u8(summary+8+u64::from(slot))?!=1{return None}
 if m.u64(base+0x3d64fb8)!=Some(gm)||m.u64(gm+8)!=Some(pd)||m.u32(gm+0x120)!=Some(clear)
 ||m.u64(base+0x3d709a8)!=Some(sm)||m.u32(sm+0xac0)!=Some(slot)||m.u64(gm+0x78)!=Some(summary)||player_instance(m,base)!=Some(player){return None}
 Some(Identity{slot:slot as u8,cycle:clear+1,player})
}
/// Native cumulative death count. Only the executable-hash-gated Game
/// adapter calls this. Revalidate the identity and manager across both reads;
/// a menu, partial read or character change never provides a baseline.
// Exact F911… image getter RVA 0x256020: RIP loads GameDataMan
// (0x03d64fb8), checks null and returns the u32 field at +0x94.
// Its increment/reset/serialization references were independently audited.
const DEATH_GETTER_RVA:u64=0x256020;
const DEATH_GETTER:[u8;20]=[0x48,0x8b,0x05,0x91,0xef,0xb0,0x03,0x48,0x85,0xc0,0x74,0x07,0x8b,0x80,0x94,0x00,0x00,0x00,0xc3,0xc3];
pub fn native_deaths(m:&impl ReadMemory,base:u64)->Option<(Identity,u32)>{
 if m.bytes(base.checked_add(DEATH_GETTER_RVA)?,DEATH_GETTER.len())?.as_slice()!=DEATH_GETTER{return None}
 let who=identity(m,base)?;
 let gm=m.u64(base.checked_add(0x3d64fb8)?)?;
 let count=m.u32(gm.checked_add(0x94)?)?;
 if count>100_000_000||m.u32(gm.checked_add(0x94)?)!=Some(count)
   ||m.u64(base.checked_add(0x3d64fb8)?)!=Some(gm)||identity(m,base)!=Some(who){return None}
 Some((who,count))
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SaveView{pub account:String,pub slots:[Digest;10]}
fn digest_hex(d:&Digest)->String{d.iter().map(|x|format!("{x:02x}")).collect()}
fn parse_digest(s:&str)->Option<Digest>{
 if s.len()!=32||!s.bytes().all(|x|x.is_ascii_hexdigit()){return None}
 let mut d=[0;16];for(i,v)in d.iter_mut().enumerate(){*v=u8::from_str_radix(&s[i*2..i*2+2],16).ok()?;}Some(d)
}
const EMPTY:Digest=[0;16]; // overwritten below for actual empty checksum
fn empty(d:Digest)->bool{d==EMPTY || digest_hex(&d)==EMPTY_MD5}
const EMPTY_MD5:&str="8354dcaa18a1ecb52d0895bf00888c44";
fn u32_at(b:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(i..i+4)?.try_into().ok()?))}
fn u64_at(b:&[u8],i:usize)->Option<u64>{Some(u64::from_le_bytes(b.get(i..i+8)?.try_into().ok()?))}
pub fn parse_header(b:&[u8],len:u64)->Option<[u64;10]>{
 if b.get(..4)?!=b"BND4"||u32_at(b,0xc)?!=12||u32_at(b,0x14)?!=0{return None}
 let mut out=[0;10];
 for(i,o)in out.iter_mut().enumerate(){
  let at=0x40+i*0x20;let size=u64_at(b,at+8)?;let off=u64::from(u32_at(b,at+16)?);let name=u32_at(b,at+20)? as usize;
  if size!=0x280010||off.checked_add(size)?>len||off<0x300{return None}
  if off!=0x300+i as u64*0x280010{return None}
  let expected=format!("USER_DATA{i:03}").encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
  if b.get(name..name+expected.len())?!=expected.as_slice(){return None}*o=off;
 }
 Some(out)
}
pub fn read_save(path:&Path,account:String)->Result<SaveView,String>{
 let mut f=fs::File::open(path).map_err(|e|e.to_string())?;
 let pre=f.metadata().map_err(|e|e.to_string())?;
 let mut h=[0u8;0x300];f.read_exact(&mut h).map_err(|e|e.to_string())?;
 let offsets=parse_header(&h,pre.len()).ok_or("Неизвестный формат ER0000.sl2")?;
 let mut slots=[[0;16];10];
 for(i,&off)in offsets.iter().enumerate(){f.seek(SeekFrom::Start(off)).map_err(|e|e.to_string())?;f.read_exact(&mut slots[i]).map_err(|e|e.to_string())?;}
 // Two observations of exactly the same header/checksums and metadata.
 f.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;let mut h2=[0u8;0x300];f.read_exact(&mut h2).map_err(|e|e.to_string())?;
 if h!=h2{return Err("Файл сохранения обновляется".into())}
 for(i,&off)in offsets.iter().enumerate(){let mut x=[0;16];f.seek(SeekFrom::Start(off)).map_err(|e|e.to_string())?;f.read_exact(&mut x).map_err(|e|e.to_string())?;if x!=slots[i]{return Err("Файл сохранения обновляется".into())}}
 let post=f.metadata().map_err(|e|e.to_string())?;
 if pre.len()!=post.len()||pre.modified().ok()!=post.modified().ok(){return Err("Файл сохранения обновляется".into())}
 Ok(SaveView{account,slots})
}
#[cfg(windows)]
fn current_path()->Result<(PathBuf,String),String>{
 let base=PathBuf::from(std::env::var_os("APPDATA").ok_or("Нет APPDATA")?).join("EldenRing");
 let mut candidates=vec![];
 for e in fs::read_dir(base).map_err(|e|e.to_string())?{
  let e=e.map_err(|e|e.to_string())?;let name=e.file_name();let Some(n)=name.to_str()else{continue};
  if n.len()!=17||!n.bytes().all(|c|c.is_ascii_digit()){continue}
  let path=e.path().join("ER0000.sl2");if path.is_file(){candidates.push((path,crate::sha256::hex(n.as_bytes())))}
 }
 if candidates.len()!=1{return Err("Нельзя однозначно определить аккаунт сохранения ER".into())}
 Ok(candidates.pop().unwrap())
}
#[cfg(windows)]
pub fn read_current_save()->Result<SaveView,String>{let(path,account)=current_path()?;read_save(&path,account)}
/// MD5 is the game's existing BND4 integrity checksum, not an identity hash.
fn md5(data:&[u8])->Digest{
 const SHIFT:[u32;64]=[7,12,17,22,7,12,17,22,7,12,17,22,7,12,17,22,5,9,14,20,5,9,14,20,5,9,14,20,5,9,14,20,4,11,16,23,4,11,16,23,4,11,16,23,4,11,16,23,6,10,15,21,6,10,15,21,6,10,15,21,6,10,15,21];
 const K:[u32;64]=[0xd76aa478,0xe8c7b756,0x242070db,0xc1bdceee,0xf57c0faf,0x4787c62a,0xa8304613,0xfd469501,0x698098d8,0x8b44f7af,0xffff5bb1,0x895cd7be,0x6b901122,0xfd987193,0xa679438e,0x49b40821,0xf61e2562,0xc040b340,0x265e5a51,0xe9b6c7aa,0xd62f105d,0x02441453,0xd8a1e681,0xe7d3fbc8,0x21e1cde6,0xc33707d6,0xf4d50d87,0x455a14ed,0xa9e3e905,0xfcefa3f8,0x676f02d9,0x8d2a4c8a,0xfffa3942,0x8771f681,0x6d9d6122,0xfde5380c,0xa4beea44,0x4bdecfa9,0xf6bb4b60,0xbebfbc70,0x289b7ec6,0xeaa127fa,0xd4ef3085,0x04881d05,0xd9d4d039,0xe6db99e5,0x1fa27cf8,0xc4ac5665,0xf4292244,0x432aff97,0xab9423a7,0xfc93a039,0x655b59c3,0x8f0ccc92,0xffeff47d,0x85845dd1,0x6fa87e4f,0xfe2ce6e0,0xa3014314,0x4e0811a1,0xf7537e82,0xbd3af235,0x2ad7d2bb,0xeb86d391];
 let mut h=[0x67452301u32,0xefcdab89,0x98badcfe,0x10325476];
 let mut bytes=data.to_vec();bytes.push(0x80);while bytes.len()%64!=56{bytes.push(0)}bytes.extend_from_slice(&(data.len() as u64*8).to_le_bytes());
 for block in bytes.chunks_exact(64){
  let mut words=[0u32;16];for(i,x)in block.chunks_exact(4).enumerate(){words[i]=u32::from_le_bytes(x.try_into().unwrap())}
  let [mut a,mut b,mut c,mut d]=h;
  for i in 0..64{let(f,g)=match i{0..=15=>((b&c)|(!b&d),i),16..=31=>((d&b)|(!d&c),(5*i+1)%16),32..=47=>(b^c^d,(3*i+5)%16),_=>(c^(b|!d),(7*i)%16)};
   let next=b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(words[g]).rotate_left(SHIFT[i]));a=d;d=c;c=b;b=next;
  }for(i,x)in[a,b,c,d].into_iter().enumerate(){h[i]=h[i].wrapping_add(x);}
 }let mut out=[0;16];for(i,x)in h.into_iter().enumerate(){out[i*4..i*4+4].copy_from_slice(&x.to_le_bytes());}out
}
#[cfg(windows)]
pub fn verify_slot(v:&SaveView,slot:u8)->Result<(),String>{
 let(path,account)=current_path()?;if v.account!=account||slot>9{return Err("Аккаунт сохранения сменился".into())}
 let mut f=fs::File::open(&path).map_err(|e|e.to_string())?;let pre=f.metadata().map_err(|e|e.to_string())?;
 let mut h=[0u8;0x300];f.read_exact(&mut h).map_err(|e|e.to_string())?;
 let offsets=parse_header(&h,pre.len()).ok_or("Неизвестный формат сохранения")?;
 f.seek(SeekFrom::Start(offsets[slot as usize])).map_err(|e|e.to_string())?;
 let mut b=vec![0;0x280010];f.read_exact(&mut b).map_err(|e|e.to_string())?;
 let expected=v.slots[slot as usize];if b[..16]!=expected||md5(&b[16..])!=expected{return Err("Контрольная сумма сохранения ещё не подтверждена".into())}
 let post=f.metadata().map_err(|e|e.to_string())?;if pre.len()!=post.len()||pre.modified().ok()!=post.modified().ok(){return Err("Сохранение обновляется".into())}Ok(())
}
#[derive(Clone,Debug)]
struct Binding{id:String,digest:Digest,cycle:u32}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Key(String,u8);
#[derive(Clone,Debug)]
pub enum Plan{Existing(Scope),New}
pub struct AutoProfiles{
 path:PathBuf, bindings:BTreeMap<Key,Binding>,last:Option<(Key,u32,u32)>,previous:Option<SaveView>,
 fatal:Option<String>,pub error:Option<String>,pub current:Option<(Identity,SaveView,u32)>,pub automatic:bool,
 // A temporary save checksum gap pauses automatic tracking without discarding
 // the previously committed same-world identity. Never available to commit().
 suspended:Option<(Identity,SaveView,u32)>,
}
impl AutoProfiles{
 pub fn load(root:&Path,base:&str)->Self{
  let path=root.join("er-data").join(format!("character-auto-{base}.txt"));
  let mut s=Self{path,bindings:BTreeMap::new(),last:None,previous:None,fatal:None,error:None,current:None,automatic:false,suspended:None};
  match read_progress(&s.path){
   Ok(t)=>{if let Err(e)=s.restore(&t){s.fatal=Some(e.clone());s.error=Some(e)}},
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
   Err(e)=>{s.fatal=Some(e.to_string());s.error=Some(e.to_string())},
  }s
 }
 fn restore(&mut self,t:&str)->Result<(),String>{
  let mut lines=t.lines();if lines.next()!=Some("ERAUTO1"){return Err("Повреждён каталог автоматических профилей".into())}
  for l in lines {
   let v=l.split('\t').collect::<Vec<_>>();
   if v.len()!=5||v[0].len()!=64||!v[0].bytes().all(|x|x.is_ascii_hexdigit())||v[2].is_empty()||v[2].len()>96||!v[2].bytes().all(|x|x.is_ascii_alphanumeric()||x==b'-'){return Err("Повреждён каталог автоматических профилей".into())}
   let slot:u8=v[1].parse().map_err(|_|"Некорректный слот")?;let cycle:u32=v[4].parse().map_err(|_|"Некорректный цикл")?;
   if slot>9||!(1..=10000).contains(&cycle){return Err("Некорректный слот или цикл".into())}
   let digest=parse_digest(v[3]).ok_or("Некорректная контрольная сумма")?;
   if self.bindings.values().any(|b|b.id==v[2]){return Err("Один профиль привязан к нескольким слотам; автоматическая привязка остановлена".into())}
   if self.bindings.insert(Key(v[0].into(),slot),Binding{id:v[2].into(),digest,cycle}).is_some(){return Err("Повтор привязки".into())}
  }Ok(())
 }
 fn persist(&self)->Result<(),String>{
  let mut t="ERAUTO1\n".to_owned();
  for(k,v)in &self.bindings{t.push_str(&format!("{}\t{}\t{}\t{}\t{}\n",k.0,k.1,v.id,digest_hex(&v.digest),v.cycle));}
  atomic_write(&self.path,&t).map_err(|e|e.to_string())
 }
 // Capture a final digest once, on leaving a coherent world, then stop
 // accepting arbitrary modifications to that slot while it is not active.
 pub fn leave(&mut self,v:Option<SaveView>){
  if self.suspended.take().is_some(){self.last=None;} // no verified new digest during the gap
  if let Some((k,cycle,_))=self.last.take(){
   if let Some(v)=v.as_ref().filter(|v|v.account==k.0){
    if let Some(b)=self.bindings.get_mut(&k){
     let digest=v.slots[k.1 as usize];
     if !empty(digest)&&b.cycle==cycle&&b.digest!=digest{
      let old=b.digest;b.digest=digest;
      if let Err(e)=self.persist(){self.bindings.get_mut(&k).unwrap().digest=old;self.error=Some(format!("Не удалось сохранить привязку персонажа: {e}"));}
     }
    }
   }
  }
  self.observe_idle(v);self.current=None;self.automatic=false;
 }
 pub fn plan(&mut self,identity:Identity,save:SaveView,pid:u32)->Result<Plan,String>{
  // The memory adapter already validates these fields; do not rely on every
  // future caller to preserve index/range invariants at this state boundary.
  if identity.slot>=10||!(1..=10000).contains(&identity.cycle)||identity.player==0||pid==0||save.account.len()!=64||!save.account.bytes().all(|c|c.is_ascii_hexdigit()){
   self.invalidate();let e="Недопустимый идентификатор игрового слота".to_owned();self.error=Some(e.clone());return Err(e)
  }
  // A verified sample of a different world after a save gap cannot rely
  // on the suspended continuity (even for apparent next-Journey changes).
  if self.suspended.as_ref().is_some_and(|(old,v,p)|*old!=identity||v.account!=save.account||*p!=pid){self.invalidate();}
  let k=Key(save.account.clone(),identity.slot);let d=save.slots[identity.slot as usize];
  if let Some(e)=&self.fatal{return Err(e.clone())}
  if empty(d){self.current=None;self.suspended=None;self.automatic=false;self.last=None;self.previous=Some(save);return Err("Активный слот ещё не сохранён".into())}
  // A reused slot and PID alone do not prove continuity. The last confirmed
  // in-world player token must match, or the same active slot must advance
  // exactly one journey. A changed token with changed digest at the same
  // journey fails closed unless there was an independent idle/other-slot
  // observation with the old trusted digest immediately before loading.
  let prior=self.current.as_ref().or(self.suspended.as_ref());
  let continuous=prior.is_some_and(|(old,v,old_pid)|old.slot==identity.slot&&v.account==save.account&&*old_pid==pid
   &&(old.player==identity.player||old.cycle.checked_add(1)==Some(identity.cycle)));
  let previous_other_or_idle=prior.is_none_or(|(old,v,_)|old.slot!=identity.slot||v.account!=save.account);
  let result:Result<Plan,String>=if let Some(b)=self.bindings.get(&k){
   let same=continuous&&self.last.as_ref().is_some_and(|(last,cycle,last_pid)|last==&k&&*last_pid==pid&&identity.cycle>=*cycle);
   let before=previous_other_or_idle&&self.previous.as_ref().is_some_and(|v|v.account==k.0&&v.slots[k.1 as usize]==b.digest);
   if identity.cycle<b.cycle||(!same&&d!=b.digest&&!before){Err("Сохранение этого слота изменилось вне наблюдаемой сессии; выбери существующий или новый профиль и подтверди привязку".into())}
   else{Ok(Plan::Existing(Scope::new(&b.id,identity.cycle)?))}
  }else{Ok(Plan::New)};
  self.current=Some((identity,save.clone(),pid));self.suspended=None;self.previous=Some(save);self.automatic=false;
  match &result{Err(e)=>{self.last=None;self.error=Some(e.clone())},Ok(_)=>self.error=None}result
 }
 pub fn commit(&mut self,scope:&Scope,automatic:bool)->Result<(),String>{
  if let Some(e)=&self.fatal{return Err(e.clone())}
  let (i,v,pid)=self.current.as_ref().ok_or("Нет подтверждённого игрового слота")?.clone();
  if i.cycle!=scope.cycle{return Err("Цикл выбранного профиля не совпадает с игрой".into())}
  let key=Key(v.account.clone(),i.slot);let digest=v.slots[i.slot as usize];
  if self.bindings.iter().any(|(other,b)|other!=&key&&b.id==scope.id){return Err("Этот профиль уже привязан к другому слоту сохранения; выбери отдельный профиль".into())}
  let old=self.bindings.get(&key).cloned();
  if old.as_ref().is_none_or(|b|b.id!=scope.id||b.digest!=digest||b.cycle!=i.cycle){
   self.bindings.insert(key.clone(),Binding{id:scope.id.clone(),digest,cycle:i.cycle});
   if let Err(e)=self.persist(){match old{Some(b)=>{self.bindings.insert(key,b);},None=>{self.bindings.remove(&key);}}return Err(e)}
  }
  self.last=Some((key,i.cycle,pid));self.automatic=automatic;self.error=None;Ok(())
 }
 pub fn observe_idle(&mut self,v:Option<SaveView>){
  // A real idle observation supersedes older evidence, even when the new
  // digest is nonempty. Keeping the old digest would silently merge an
  // externally replaced or recreated character into its old profile.
  self.previous=v;
 }
 pub fn suspend_save_read(&mut self,identity:Identity,pid:u32,account:Option<&str>){
  // Retain only the *committed* exact native world from before the error.
  // A changed slot, player, account, process or cycle is not continuity.
  let prior=self.current.take().or_else(||self.suspended.take());
  let same=prior.as_ref().is_some_and(|(old,v,old_pid)|*old==identity&&*old_pid==pid&&account.is_none_or(|a|a==v.account)
   &&self.last.as_ref().is_some_and(|(k,cycle,last_pid)|k.0==v.account&&k.1==identity.slot&&*cycle==identity.cycle&&*last_pid==pid));
  if same{self.suspended=prior;self.automatic=false;}else{self.invalidate();}
 }
 pub fn invalidate(&mut self){self.current=None;self.suspended=None;self.automatic=false;self.last=None;self.previous=None}
}
#[cfg(test)]
mod tests{
 use super::*;
 fn view(a:u8,b:u8)->SaveView{let mut slots=[[0;16];10];slots[6]=[a;16];slots[1]=[b;16];SaveView{account:"a".repeat(64),slots}}
 fn id(slot:u8,cycle:u32,player:u64)->Identity{Identity{slot,cycle,player}}
 #[test]fn auto_scopes_a_b_a_and_journeys(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");
  let a=Scope::new("a",1).unwrap();let b=Scope::new("b",3).unwrap();
  assert!(matches!(p.plan(id(6,1,100),view(1,2),44),Ok(Plan::New)));p.commit(&a,true).unwrap();
  assert!(matches!(p.plan(id(6,1,100),view(3,2),44),Ok(Plan::Existing(s)) if s==a));p.commit(&a,true).unwrap();
  p.leave(Some(view(4,2)));
  assert!(matches!(p.plan(id(1,3,101),view(4,5),44),Ok(Plan::New)));p.commit(&b,true).unwrap();
  p.leave(Some(view(4,6)));
  assert!(matches!(p.plan(id(6,1,102),view(7,6),44),Ok(Plan::Existing(s)) if s==a));p.commit(&a,true).unwrap();
  let a2=Scope::new("a",2).unwrap();
  assert!(matches!(p.plan(id(6,2,103),view(8,6),44),Ok(Plan::Existing(s)) if s==a2));p.commit(&a2,true).unwrap();
  p.leave(Some(view(9,6)));
  let mut p=AutoProfiles::load(&root,"default");
  assert!(matches!(p.plan(id(6,2,104),view(9,6),45),Ok(Plan::Existing(s)) if s==a2));
  assert!(p.plan(id(6,1,105),view(10,6),46).is_err());
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn repeat_autosave_checksum_gap_same_confirmed_world_reconnects(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();let who=id(6,1,100);
  p.plan(who,view(1,2),1).unwrap();p.commit(&a,true).unwrap();let before=fs::read(&p.path).unwrap();
  // No progress or binding may be committed while the slot is caught mid-write.
  p.suspend_save_read(who,1,Some(&view(3,2).account));p.suspend_save_read(who,1,None);assert!(p.commit(&a,true).is_err());assert!(!p.automatic);assert!(p.current.is_none());assert_eq!(fs::read(&p.path).unwrap(),before);
  assert!(matches!(p.plan(who,view(3,2),1),Ok(Plan::Existing(sc)) if sc==a),"same verified world lost its automatic profile after transient save failure");
  p.commit(&a,true).unwrap();assert!(p.automatic);assert!(p.suspended.is_none());
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn repeat_autosave_gap_cannot_resume_changed_player_pid_slot_or_account(){
  for (changed,pid,account) in [(id(6,1,200),1,"a"),(id(6,1,100),2,"a"),(id(1,1,100),1,"a"),(id(6,2,100),1,"a"),(id(6,1,100),1,"b")]{
   let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();let who=id(6,1,100);
   p.plan(who,view(1,2),1).unwrap();p.commit(&a,true).unwrap();let before=fs::read(&p.path).unwrap();
   p.suspend_save_read(who,1,None);p.suspend_save_read(changed,pid,Some(&account.repeat(64)));assert!(p.suspended.is_none());assert!(!p.automatic);assert!(p.current.is_none());
   assert!(p.commit(&a,true).is_err());assert!(p.plan(who,view(3,2),1).is_err());assert_eq!(fs::read(&p.path).unwrap(),before);fs::remove_dir_all(root).unwrap();
  }
 }
 #[test]fn repeat_autosave_gap_then_new_world_cannot_claim_old_journey_continuity(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();let who=id(6,1,100);
  p.plan(who,view(1,2),1).unwrap();p.commit(&a,true).unwrap();let before=fs::read(&p.path).unwrap();p.suspend_save_read(who,1,None);
  assert!(p.plan(id(6,2,200),view(9,2),1).is_err());assert!(p.suspended.is_none());assert_eq!(fs::read(&p.path).unwrap(),before);fs::remove_dir_all(root).unwrap();
 }
 #[test]fn repeat_autosave_gap_then_exit_does_not_update_unverified_slot_digest(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();let who=id(6,1,100);
  p.plan(who,view(1,2),1).unwrap();p.commit(&a,true).unwrap();let before=fs::read(&p.path).unwrap();p.suspend_save_read(who,1,None);p.leave(Some(view(9,2)));
  assert_eq!(fs::read(&p.path).unwrap(),before);assert!(p.plan(id(6,1,200),view(9,2),1).is_err());fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_invalid_native_identity_cannot_panic_or_bind(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();
  p.plan(id(6,1,100),view(1,2),1).unwrap();p.commit(&a,true).unwrap();let before=fs::read(&p.path).unwrap();
  assert!(p.plan(id(10,1,100),view(1,2),1).is_err());assert!(p.current.is_none());assert!(!p.automatic);assert_eq!(fs::read(&p.path).unwrap(),before);
  assert!(p.plan(id(6,0,100),view(1,2),1).is_err());assert!(p.plan(id(6,1,0),view(1,2),1).is_err());assert!(p.plan(id(6,1,100),view(1,2),0).is_err());
  let mut bad=view(1,2);bad.account="bad".into();assert!(p.plan(id(6,1,100),bad,1).is_err());assert_eq!(fs::read(&p.path).unwrap(),before);
  assert!(matches!(p.plan(id(6,1,100),view(1,2),1),Ok(Plan::Existing(s)) if s==a));fs::remove_dir_all(root).unwrap();
 }
 #[test]fn unseen_conflict_and_same_slot_recreation_never_merge(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();
  p.plan(id(6,1,100),view(1,1),1).unwrap();p.commit(&a,true).unwrap();p.leave(Some(view(2,1)));
  let mut p=AutoProfiles::load(&root,"default");
  assert!(p.plan(id(6,1,100),view(9,1),2).is_err());assert!(p.plan(id(6,1,100),view(9,1),2).is_err());
  let fresh=Scope::new("new",1).unwrap();p.commit(&fresh,false).unwrap();
  assert!(matches!(p.plan(id(6,1,100),view(9,1),2),Ok(Plan::Existing(s)) if s==fresh));
  p.leave(Some(view(9,1)));p.observe_idle(Some(view(0,1)));
  assert!(p.plan(id(6,1,100),view(8,1),2).is_err());
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn observed_nonempty_idle_replacement_is_not_previous_character(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();
  p.plan(id(6,1,100),view(1,2),1).unwrap();p.commit(&a,true).unwrap();p.leave(Some(view(2,2)));
  // A different character file is installed while tracker is idle. No empty-slot sample.
  p.observe_idle(Some(view(9,2)));assert!(p.plan(id(6,1,101),view(9,2),1).is_err(),"replaced slot accepted");
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn missed_title_same_pid_changed_player_and_digest_fails_closed(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();
  p.plan(id(6,1,100),view(1,2),1).unwrap();p.commit(&a,true).unwrap();
  // User deleted/recreated between polls; PID remains, slot is reused, player identity changes.
  assert!(p.plan(id(6,1,200),view(9,2),1).is_err(),"changed player and digest accepted");
  assert!(p.plan(id(6,1,200),view(9,2),1).is_err(),"second poll bypassed refusal");
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn exit_digest_write_failure_keeps_durable_binding(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");let a=Scope::new("a",1).unwrap();
  p.plan(id(6,1,100),view(1,2),1).unwrap();p.commit(&a,true).unwrap();
  let original=fs::read(&p.path).unwrap();fs::create_dir(p.path.with_extension("tmp")).unwrap();
  p.leave(Some(view(2,2)));
  assert_eq!(fs::read(&p.path).unwrap(),original);
  assert_eq!(p.bindings[&Key("a".repeat(64),6)].digest,[1;16]);
  assert!(p.error.is_some());assert!(p.plan(id(6,1,101),view(2,2),1).is_err());
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn malformed_registry_refuses_rebinding(){
  let root=std::env::temp_dir().join(crate::uid());let p=AutoProfiles::load(&root,"default");atomic_write(&p.path,"bad").unwrap();
  let mut p=AutoProfiles::load(&root,"default");assert!(p.plan(id(6,1,100),view(1,2),44).is_err());
  assert!(p.commit(&Scope::new("a",1).unwrap(),false).is_err());fs::remove_dir_all(root).unwrap();
 }
 #[test]fn cannot_bind_same_character_to_two_slots_or_accounts(){
  let root=std::env::temp_dir().join(crate::uid());let mut p=AutoProfiles::load(&root,"default");
  let a=Scope::new("a",1).unwrap();p.plan(id(6,1,100),view(1,2),44).unwrap();p.commit(&a,true).unwrap();p.leave(Some(view(1,2)));
  let old=fs::read(&p.path).unwrap();
  p.plan(id(1,1,105),view(1,2),44).unwrap();assert!(p.commit(&a,false).is_err());assert_eq!(fs::read(&p.path).unwrap(),old);
  let mut other=view(1,2);other.account="b".repeat(64);p.plan(id(6,1,105),other,44).unwrap();assert!(p.commit(&a,false).is_err());assert_eq!(fs::read(&p.path).unwrap(),old);
  let duplicate=format!("{}{}\t1\ta\t{}\t1\n",String::from_utf8(old.clone()).unwrap(),"a".repeat(64),"02".repeat(16));atomic_write(&p.path,&duplicate).unwrap();
  let mut broken=AutoProfiles::load(&root,"default");assert!(broken.plan(id(6,1,100),view(1,2),44).is_err());assert_eq!(fs::read_to_string(&p.path).unwrap(),duplicate);
  fs::remove_dir_all(root).unwrap();
 }
 #[test]fn native_identity_guard_matches_slot_and_cycle(){
  #[derive(Default)]struct Mem(BTreeMap<u64,u8>);impl Mem{fn q(&mut self,a:u64,v:u64){for(i,x)in v.to_le_bytes().into_iter().enumerate(){self.0.insert(a+i as u64,x);}}fn d(&mut self,a:u64,v:u32){for(i,x)in v.to_le_bytes().into_iter().enumerate(){self.0.insert(a+i as u64,x);}}}
  impl ReadMemory for Mem{fn bytes(&self,a:u64,n:usize)->Option<Vec<u8>>{(0..n).map(|i|self.0.get(&(a+i as u64)).copied()).collect()}}
  let base=0x140000000;let mut m=Mem::default();let(w,pl,gm,pd,sm,su)=(0x200000,0x300000,0x400000,0x500000,0x600000,0x700000);
  m.q(base+0x3d6d018,w);m.q(w,base+0x2a509d0);m.q(w+0x1e508,pl);m.q(pl,base+0x2a81cb0);m.d(pl+0x30,0x3c000000);m.d(pl+0x38,0x3c000001);
  m.q(base+0x3d64fb8,gm);m.q(gm+8,pd);m.q(pd,base+0x29eafa8);m.d(gm+0x120,0);m.q(gm+0x78,su);
  m.q(base+0x3d709a8,sm);m.d(sm+0xac0,6);m.0.insert(su+8+6,1);
  assert_eq!(identity(&m,base),Some(id(6,1,pl)));
  assert!(native_deaths(&m,base).is_none());
  m.d(gm+0x94,47);assert!(native_deaths(&m,base).is_none()); // field alone is not proof
  for (i,x) in DEATH_GETTER.iter().enumerate(){m.0.insert(base+DEATH_GETTER_RVA+i as u64,*x);}
  assert_eq!(native_deaths(&m,base),Some((id(6,1,pl),47)));
  m.0.insert(base+DEATH_GETTER_RVA+14,0x95);assert!(native_deaths(&m,base).is_none());
  m.0.insert(base+DEATH_GETTER_RVA+14,0x94);
  m.d(gm+0x94,48);assert_eq!(native_deaths(&m,base),Some((id(6,1,pl),48)));
  m.d(sm+0xac0,1);m.0.insert(su+8+1,1);m.d(gm+0x120,2);assert_eq!(identity(&m,base),Some(id(1,3,pl)));
  assert_eq!(native_deaths(&m,base),Some((id(1,3,pl),48)));
  m.d(gm+0x94,u32::MAX);assert!(native_deaths(&m,base).is_none());
  m.d(gm+0x120,9999);assert_eq!(identity(&m,base),Some(id(1,10000,pl)));
  m.d(gm+0x120,10000);assert!(identity(&m,base).is_none());
  m.d(gm+0x120,0);m.q(w+0x1e508,0);assert!(identity(&m,base).is_none());assert!(native_deaths(&m,base).is_none());
 }
 #[test]fn md5_integrity_vectors(){assert_eq!(digest_hex(&md5(b"abc")),"900150983cd24fb0d6963f7d28e17f72");assert_eq!(digest_hex(&md5(&vec![0;0x280000])),EMPTY_MD5);}
 #[test]fn exact_bnd4_slot_layout(){
  let mut b=[0u8;0x300];b[..4].copy_from_slice(b"BND4");b[0xc..0x10].copy_from_slice(&12u32.to_le_bytes());
  for i in 0..10{let at=0x40+i*0x20;let o=0x300+i*0x280010;let n=0x1c0+i*0x1a;b[at+8..at+16].copy_from_slice(&0x280010u64.to_le_bytes());b[at+16..at+20].copy_from_slice(&(o as u32).to_le_bytes());b[at+20..at+24].copy_from_slice(&(n as u32).to_le_bytes());for(j,c)in format!("USER_DATA{i:03}").encode_utf16().enumerate(){b[n+j*2..n+j*2+2].copy_from_slice(&c.to_le_bytes())}}
  assert!(parse_header(&b,28967888).is_some());b[0x50]=0xff;assert!(parse_header(&b,28967888).is_none());
 }
}
