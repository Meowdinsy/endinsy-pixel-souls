//! Read-only alias discovery from the current randomized game event files.
//! Only enabled boss gauges with an unambiguous canonical encounter are mapped.
use std::{collections::{BTreeMap,BTreeSet},io::Read,path::Path};
type Aliases=BTreeMap<u32,u32>;
const CAP:usize=32*1024*1024;
struct Bits<'a>{data:&'a[u8],pos:usize}
impl Bits<'_>{
 fn read(&mut self,n:usize)->Option<usize>{let mut a=0;for i in 0..n{a|=usize::from((*self.data.get(self.pos/8)?>>(self.pos%8))&1)<<i;self.pos+=1;}Some(a)}
}
struct Tree(Vec<BTreeMap<usize,usize>>);
impl Tree{
 fn new(lens:&[usize])->Option<Self>{
  let mut count=[0usize;16];for &n in lens{if n>15{return None} if n!=0{count[n]+=1}}
  let mut next=[0usize;16];for n in 1..16{next[n]=(next[n-1]+count[n-1])*2;if next[n]+count[n]>(1<<n){return None}}
  let mut m=vec![BTreeMap::new();16];for (v,&n) in lens.iter().enumerate(){if n>0{m[n].insert(next[n],v);next[n]+=1;}}Some(Self(m))
 }
 fn get(&self,b:&mut Bits)->Option<usize>{let mut c=0;for n in 1..16{c=(c<<1)|b.read(1)?;if let Some(&v)=self.0[n].get(&c){return Some(v)}}None}
}
fn inflate(z:&[u8],expected:usize)->Option<Vec<u8>>{
 if z.len()<6||expected>CAP||z[0]&15!=8||z[0]>>4>7||(u16::from_be_bytes([z[0],z[1]])%31)!=0||z[1]&32!=0{return None}
 let mut b=Bits{data:&z[2..z.len()-4],pos:0};let mut out=Vec::with_capacity(expected);
 let lb=[3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
 let le=[0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];
 let db=[1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
 loop{
  let end=b.read(1)?;let t=b.read(2)?;
  if t==0{b.pos=(b.pos+7)&!7;let n=b.read(16)?;if n^b.read(16)?!=65535||out.len()+n>expected{return None}for _ in 0..n{out.push(b.read(8)? as u8);}}
  else{
   let (lit,dist)=if t==1{let mut l=vec![8;288];l[144..256].fill(9);l[256..280].fill(7);(Tree::new(&l)?,Tree::new(&[5;32])?)}
   else if t==2{
    let nl=b.read(5)?+257;let nd=b.read(5)?+1;let nc=b.read(4)?+4;if nl>286{return None}
    let order=[16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];let mut lens=[0;19];
    for i in 0..nc{lens[order[i]]=b.read(3)?}
    let tree=Tree::new(&lens)?;let mut all=Vec::new();
    while all.len()<nl+nd{let v=tree.get(&mut b)?;let (n,val)=match v{0..=15=>(1,v),16=>(b.read(2)?+3,*all.last()?),17=>(b.read(3)?+3,0),18=>(b.read(7)?+11,0),_=>return None};if all.len()+n>nl+nd{return None}all.resize(all.len()+n,val);}
    (Tree::new(&all[..nl])?,Tree::new(&all[nl..])?)
   }else{return None};
   loop{let v=lit.get(&mut b)?;if v==256{break}if v<256{if out.len()>=expected{return None}out.push(v as u8);continue}
    let k=v.checked_sub(257)?;let n=*lb.get(k)?+b.read(*le.get(k)?)?;
    let k=dist.get(&mut b)?;let extra=if k<4{0}else{k/2-1};let back=*db.get(k)?+b.read(extra)?;
    if back==0||back>out.len()||out.len()+n>expected{return None}for _ in 0..n{out.push(out[out.len()-back]);}
   }
  }
  if end!=0{break}
 }
 if out.len()!=expected{return None}
 let(mut a,mut c)=(1u32,0u32);for &v in &out{a=(a+v as u32)%65521;c=(c+a)%65521;}
 ((c<<16)|a==u32::from_be_bytes(z[z.len()-4..].try_into().ok()?)).then_some(out)
}
fn u64at(d:&[u8],i:usize)->Option<usize>{usize::try_from(u64::from_le_bytes(d.get(i..i.checked_add(8)?)?.try_into().ok()?)).ok()}
fn u32at(d:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(d.get(i..i.checked_add(4)?)?.try_into().ok()?))}
fn dcx(b:&[u8])->Option<Vec<u8>>{
 if b.get(..4)?!=b"DCX\0"||!b.windows(4).any(|w|w==b"DFLT"){return None}
 let n=u32::from_be_bytes(b.get(0x1c..0x20)?.try_into().ok()?) as usize;
 let p=b.windows(4).position(|w|w==b"DCA\0")?+8;let z=b.get(p..)?;
 // DCX may pad the zlib stream; the compressed size is in the DCS header.
 let len=u32::from_be_bytes(b.get(0x20..0x24)?.try_into().ok()?) as usize;
 inflate(z.get(..len)?,n)
}
fn legal()->BTreeSet<u32>{crate::ds3::ARENAS.iter().flat_map(|&(id,_,x)|[Some(id),x].into_iter().flatten()).collect()}
fn resolve(entities:&BTreeSet<u32>,flags:&BTreeSet<u32>)->Option<u32>{
 let legal=legal();let known:BTreeSet<_>=entities.intersection(&legal).copied().collect();
 let flagged:Vec<_>=crate::ds3::ARENAS.iter().filter(|x|flags.contains(&x.1)).collect();
 if flagged.len()==1{
  let (id,_,extra)=*flagged[0];let within:Vec<_>=known.iter().filter(|&&e|e==id||Some(e)==extra).copied().collect();
  if within.len()==1{return Some(within[0])}
  if extra.is_none(){return Some(id)}
  return None
 }
 if known.len()==1{known.first().copied()}else{None}
}
fn scan(d:&[u8])->Option<Vec<(u32,u32)>>{
 if d.get(..4)?!=b"EVD\0"{return None}
 let ec=u64at(d,16)?;let eo=u64at(d,24)?;let ic=u64at(d,32)?;let io=u64at(d,40)?;let al=u64at(d,112)?;let ao=u64at(d,120)?;
 if ec>10000||ic>1000000||eo.checked_add(ec*48)?>d.len()||io.checked_add(ic*32)?>d.len()||ao.checked_add(al)?>d.len(){return None}
 let legal=legal();let flag_ids:BTreeSet<_>=crate::ds3::ARENAS.iter().map(|x|x.1).collect();let mut result=Vec::new();let mut scanned=0usize;
 for i in 0..ec{
  let e=eo+i*48;let n=u64at(d,e+8)?;let rel=u64at(d,e+16)?;
  if n==0{continue}if rel%32!=0||n>ic||rel.checked_add(n*32)?>ic*32{return None}
  // Bound aggregate table work, not only each event's range.
  scanned=scanned.checked_add(n)?;if scanned>ic{return None}
  let mut entities=BTreeSet::new();let mut flags=BTreeSet::new();let mut gauges=BTreeSet::new();
  for j in 0..n{
   let p=io+rel+j*32;let cat=u32at(d,p)?;let op=u32at(d,p+4)?;let len=u64at(d,p+8)?;let arg=u64at(d,p+16)?;
   if len==0||len>256||arg>al||len>al-arg{continue}
   let args:Vec<_>=(0..len/4).filter_map(|k|u32at(d,ao+arg+k*4)).collect();
   for &v in &args{if legal.contains(&v){entities.insert(v);}if flag_ids.contains(&v){flags.insert(v);}}
   if (cat,op)==(2003,11)&&args.len()==4&&args[0]&255==1{gauges.insert(args[1]);}
  }
  // An enabled gauge for a canonical character is especially strong evidence
  // of the phase when the event references both halves of a grouped arena.
  let direct:BTreeSet<_>=gauges.intersection(&legal).copied().collect();
  let target=if direct.len()==1{direct.first().copied()}else{resolve(&entities,&flags)};
  if let Some(target)=target{for g in gauges{if g>0&&!legal.contains(&g)&&g!=u32::MAX{result.push((g,target));}}}
 }
 Some(result)
}
fn read_event(p:&Path)->Option<Vec<u8>>{
 let m=std::fs::symlink_metadata(p).ok()?;if !m.is_file()||m.file_type().is_symlink()||m.len()==0||m.len()>CAP as u64{return None}
 let f=std::fs::File::open(p).ok()?;let m=f.metadata().ok()?;if !m.is_file()||m.len()==0||m.len()>CAP as u64{return None}
 let mut b=Vec::with_capacity(m.len() as usize);f.take(CAP as u64+1).read_to_end(&mut b).ok()?;
 (!b.is_empty()&&b.len()<=CAP).then_some(b)
}
pub fn load(dir:&Path)->Aliases{
 let mut all:BTreeMap<u32,BTreeSet<u32>>=BTreeMap::new();
 if let Ok(entries)=std::fs::read_dir(dir){for e in entries.flatten(){let p=e.path();let Some(name)=p.file_name().and_then(|n|n.to_str())else{continue};
  if !name.starts_with('m')||!name.ends_with(".emevd.dcx")||e.metadata().map_or(true,|m|!m.is_file()||m.len()>CAP as u64){continue}
  if let Some(pairs)=read_event(&p).and_then(|b|dcx(&b)).and_then(|d|scan(&d)){for (a,b) in pairs{all.entry(a).or_default().insert(b);}}
 }}
 all.into_iter().filter_map(|(a,b)|(b.len()==1).then(||(a,*b.first().unwrap()))).collect()
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn overlapping_event_ranges_rejected(){
  fn set(d:&mut[u8],i:usize,n:usize){d[i..i+8].copy_from_slice(&(n as u64).to_le_bytes());}
  let mut d=vec![0u8;256];d[..4].copy_from_slice(b"EVD\0");
  for (i,n) in [(16,2),(24,128),(32,1),(40,224),(112,0),(120,256)]{set(&mut d,i,n);}
  set(&mut d,136,1);set(&mut d,184,1);
  assert!(scan(&d).is_none());
  set(&mut d,184,0);assert!(scan(&d).is_some());
 }
 #[test]fn alias_resolution(){
  assert_eq!(resolve(&BTreeSet::from([4000800]),&BTreeSet::from([14000800])),Some(4000800));
  assert_eq!(resolve(&BTreeSet::from([3200850,3200851]),&BTreeSet::from([13200850])),None);
  assert_eq!(resolve(&BTreeSet::from([3200850]),&BTreeSet::from([13200850])),Some(3200850));
 }
 #[test]fn zlib_reference(){let z=[120,156,203,72,205,201,201,87,200,64,144,0,58,46,6,125];assert_eq!(inflate(&z,17).as_deref(),Some(b"hello hello hello".as_slice()));}
}
#[cfg(test)]mod integration_tests{
 use super::*;
 #[test]fn synthetic_gauge_matches_canonical_arena(){
  // Synthetic compressed event created solely for this regression.
  let bytes=&[68,67,88,0,0,0,0,0,0,0,0,0,0,0,0,0,68,70,76,84,0,0,0,0,0,0,0,0,0,0,1,0,0,0,0,60,0,0,0,0,68,67,65,0,0,0,0,0,120,218,115,13,115,97,64,6,140,80,186,1,141,191,129,129,58,64,0,74,127,64,19,103,36,82,255,101,118,6,6,110,36,115,112,1,22,40,205,131,197,158,143,49,162,12,10,60,182,12,11,22,93,101,0,0,217,121,7,251];
  assert_eq!(scan(&dcx(bytes).unwrap()).unwrap(),vec![(1400049,4000800)]);
 }
}
