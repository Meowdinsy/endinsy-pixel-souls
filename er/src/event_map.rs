//! Independent decoder of local EMEVD event evidence.
use std::{collections::{BTreeMap,BTreeSet},io::Read,path::Path};
const CAP:usize=32*1024*1024;
const PARSE_ARG_CAP:usize=64*1024*1024;
const WALK_ARG_CAP:usize=128*1024*1024;
const WALK_WORK_CAP:usize=4_000_000;
const WALK_INSTANCE_CAP:usize=20_000;
// Bound compressed input before allocation and while reading, even if it grows.
fn read_event(p:&Path)->Result<Vec<u8>,String>{
 let m=std::fs::symlink_metadata(p).map_err(|e|e.to_string())?;
 if !m.is_file()||m.file_type().is_symlink()||m.len()==0||m.len()>CAP as u64{return Err("Invalid or oversized event".into())}
 let f=std::fs::File::open(p).map_err(|e|e.to_string())?;let m=f.metadata().map_err(|e|e.to_string())?;
 if !m.is_file()||m.len()==0||m.len()>CAP as u64{return Err("Invalid or oversized event".into())}
 let mut b=Vec::with_capacity(m.len() as usize);f.take(CAP as u64+1).read_to_end(&mut b).map_err(|e|e.to_string())?;
 if b.is_empty()||b.len()>CAP{return Err("Invalid or oversized event".into())}Ok(b)
}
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
#[derive(Clone,Debug)]
struct Inst {cat:u32,op:u32,args:Vec<u8>}
#[derive(Clone,Debug)]
struct Evt {ins:Vec<Inst>,pars:Vec<(usize,usize,usize,usize)>}
type Events=BTreeMap<u64,Evt>;
fn parse(raw:&[u8])->Option<Events>{
 let d=dcx(raw)?;
 if d.get(..4)?!=b"EVD\0"{return None}
 let(ec,eo,ic,io,pc,po,al,ao)=(u64at(&d,16)?,u64at(&d,24)?,u64at(&d,32)?,u64at(&d,40)?,u64at(&d,80)?,u64at(&d,88)?,u64at(&d,112)?,u64at(&d,120)?);
 if ec>20_000||ic>1_000_000||pc>1_000_000||eo.checked_add(ec.checked_mul(48)?)?>d.len()||io.checked_add(ic.checked_mul(32)?)?>d.len()||po.checked_add(pc.checked_mul(32)?)?>d.len()||ao.checked_add(al)?>d.len(){return None}
 let mut out=Events::new();let(mut ins_total,mut par_total,mut arg_total)=(0usize,0usize,0usize);
 for i in 0..ec{
  let e=eo+i*48;let id=u64at(&d,e)? as u64;let n=u64at(&d,e+8)?;let rel=u64at(&d,e+16)?;let pn=u64at(&d,e+24)?;let pr=u64at(&d,e+32)?;
  if n>ic||pn>pc||(n!=0&&(rel%32!=0||rel.checked_add(n.checked_mul(32)?)?>ic*32))||(pn!=0&&(pr%32!=0||pr.checked_add(pn.checked_mul(32)?)?>pc*32)){return None}
  // Overlapping event ranges must not multiply the global table's work.
  ins_total=ins_total.checked_add(n)?;par_total=par_total.checked_add(pn)?;
  if ins_total>ic||par_total>pc{return None}
  let mut ins=Vec::with_capacity(n);
  for j in 0..n{
   let p=io+rel+j*32;let cat=u32at(&d,p)?;let op=u32at(&d,p+4)?;let len=u64at(&d,p+8)?;let ar=u64at(&d,p+16)?;
   if len>8192{return None}
   arg_total=arg_total.checked_add(len)?;if arg_total>PARSE_ARG_CAP{return None}
   let args=if len==0{vec![]}else{
      if ar.checked_add(len)?>al{return None}
      d.get(ao+ar..ao+ar+len)?.to_vec()
   };ins.push(Inst{cat,op,args});
  }
  let mut pars=Vec::with_capacity(pn);
  for j in 0..pn{let p=po+pr+j*32;let a=u64at(&d,p)?;let b=u64at(&d,p+8)?;let c=u64at(&d,p+16)?;let n=u32at(&d,p+24)? as usize;pars.push((a,b,c,n));}
  if out.insert(id,Evt{ins,pars}).is_some(){return None}
 }Some(out)
}
fn instantiate(e:&Evt,params:&[u8])->Option<Vec<Inst>>{
 let mut out=e.ins.clone();
 for &(i,dst,src,n) in &e.pars{
  let arg=out.get_mut(i)?;
  arg.args.get_mut(dst..dst.checked_add(n)?)?.copy_from_slice(params.get(src..src.checked_add(n)?)?);
 }Some(out)
}
fn words(i:&Inst)->Vec<u32>{i.args.chunks_exact(4).map(|w|u32::from_le_bytes(w.try_into().unwrap())).collect()}
#[derive(Default,Debug)]
pub struct Evidence{
 pub exact:BTreeSet<u32>,
 pub all_set:BTreeSet<u32>,
 pub gauges:BTreeMap<u32,BTreeSet<u32>>,
 pub aliases:BTreeMap<u32,BTreeSet<u32>>,
 pub death_sets:BTreeMap<u32,BTreeSet<u32>>,
 pub files:usize,
 pub map_gauges:BTreeMap<(u32,u32),BTreeSet<u32>>,
}
fn collect(ins:&[Inst],ids:&BTreeSet<u32>,out:&mut Evidence){
 let mut death=BTreeSet::new();let mut zero_hp=BTreeSet::new();let mut defeat_banner=BTreeSet::new();let mut sets=BTreeSet::new();let mut guards=BTreeSet::new();let mut chars=BTreeSet::new();let mut alias=Vec::new();
 for i in ins{
  let a=words(i);let get=|j|a.get(j).copied();
  match (i.cat,i.op){
   (4,0) if a.len()==4&&a[2]&255==1&&ids.contains(&a[1])=>{death.insert(a[1]);},
   // 4,2 and 4,14 are the HP ratio/value condition, comparison 0
   // (equal) or 5 (<=), target zero; NOT a death on its own.
   (4,2|14) if a.len()==6&&(a[2]&255==0||a[2]&255==5)&&a[3]==0&&ids.contains(&a[1])=>{zero_hp.insert(a[1]);},
   // The actual boss-defeat banner requires the same arena entity.
   (2003,12) if a.len()>=2&&ids.contains(&a[0])=>{defeat_banner.insert(a[0]);},
   (2003,66|69) if a.len()>=3&&a[2]&255==1&&a[1]!=0=>{sets.insert(a[1]);out.all_set.insert(a[1]);},
   (2003,11) if a.len()>=4&&a[0]&255==1&&a[3]!=0=>{
    if ids.contains(&a[1]){out.gauges.entry(a[1]).or_default().insert(a[3]);}
    else if (4_000_000..5_000_000).contains(&a[1]){alias.push(a[3]);}
   },
   (1003,2|101) if a.len()>=2&&ids.contains(&a[1])=>{guards.insert(a[1]);},
   (2004,_)=>{if let Some(v)=get(0){if ids.contains(&v){chars.insert(v);}}},
   _=>()
  }
 }
 // Only promote a HP-zero condition if this exact event also contains
 // the terminal boss-defeat banner and sets the SAME arena's flag ON.
 // Never infer unrelated/quest flags from HP conditions alone.
 for id in zero_hp.intersection(&defeat_banner){if sets.contains(id){out.exact.insert(*id);}}
 for id in death{if sets.contains(&id){out.exact.insert(id);}out.death_sets.entry(id).or_default().extend(&sets)}
 if guards.len()==1&&guards.is_subset(&chars){let id=*guards.first().unwrap();out.aliases.entry(id).or_default().extend(alias);}
}
fn walk(local:&Events,common:&Events,ids:&BTreeSet<u32>,out:&mut Evidence)->Result<(),String>{
 let mut todo:Vec<(bool,u64,Vec<u8>)>=[0,50,200].into_iter().filter(|i|local.get(i).is_some_and(|e|e.pars.is_empty())).map(|i|(false,i,vec![])).collect();
 // Deduplicate before enqueuing, and bound total retained argument bytes,
 // expanded instructions and decoded arguments. A tiny event graph cannot
 // grow a huge queue or repeatedly clone huge parameterized events.
 let mut seen: BTreeSet<_>=todo.iter().cloned().collect();
 let(mut queue_bytes,mut work,mut arg_work)=(0usize,0usize,0usize);
 while let Some((is_common,id,params))=todo.pop(){
  let scope=if is_common{common}else{local};
  let Some(e)=scope.get(&id)else{continue};
  work=work.checked_add(e.ins.len()).and_then(|n|n.checked_add(e.pars.len())).ok_or("event work limit")?;
  if work>WALK_WORK_CAP{return Err("event work limit".into())}
  for i in &e.ins{arg_work=arg_work.checked_add(i.args.len()).ok_or("event argument work limit")?;if arg_work>WALK_ARG_CAP{return Err("event argument work limit".into())}}
  let Some(ins)=instantiate(e,&params)else{continue};
  collect(&ins,ids,out);
  for i in &ins{
   if i.cat!=2000||!(i.op==0||i.op==6)||i.args.len()<8{continue}
   let target=u32at(&i.args,4).unwrap() as u64;
   let scope_common=if i.op==6&&!scope.contains_key(&target){true}else{is_common};
   let task=(scope_common,target,i.args[8..].to_vec());
   if seen.contains(&task){continue}
   queue_bytes=queue_bytes.checked_add(task.2.len()).ok_or("event instance argument limit")?;
   if seen.len()>=WALK_INSTANCE_CAP||queue_bytes>PARSE_ARG_CAP{return Err("event recursion/instance limit".into())}
   seen.insert(task.clone());todo.push(task);
  }
 }Ok(())
}
fn map_id(file:&str)->Option<u32>{
 let stem=file.strip_prefix('m')?.strip_suffix(".emevd.dcx")?;let mut v=stem.split('_').map(str::parse::<u8>);
 let a=v.next()?.ok()? as u32;let b=v.next()?.ok()? as u32;let c=v.next()?.ok()? as u32;let d=v.next()?.ok()? as u32;if v.next().is_some(){return None}Some((a<<24)|(b<<16)|(c<<8)|d)
}
pub fn analyze(path:&Path,ids:&BTreeSet<u32>)->Result<Evidence,String>{
 let mut out=Evidence::default();
 let read=|p:&Path|->Result<Events,String>{
  let b=read_event(p)?;
  parse(&b).ok_or_else(||format!("unsupported EMEVD: {}",p.display()))
 };
 let common=read(&path.join("common_func.emevd.dcx"))?;
 let mut files=std::fs::read_dir(path).map_err(|e|e.to_string())?.filter_map(Result::ok).map(|e|e.path()).filter(|p|p.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.starts_with('m')&&n.ends_with(".emevd.dcx"))).take(2001).collect::<Vec<_>>();
 files.sort();if files.is_empty()||files.len()>2000{return Err("event file count out of range".into())}
 for p in files{let local=read(&p)?;let mut one=Evidence::default();walk(&local,&common,ids,&mut one)?;
  let map=p.file_name().and_then(|n|n.to_str()).and_then(map_id);
  if let Some(m)=map{
   for (&d,ns) in one.gauges.iter().chain(one.aliases.iter()){for &n in ns{out.map_gauges.entry((m,n)).or_default().insert(d);}}
  }
  out.exact.extend(one.exact);out.all_set.extend(one.all_set);
  for (k,v) in one.gauges{out.gauges.entry(k).or_default().extend(v);}
  for (k,v) in one.aliases{out.aliases.entry(k).or_default().extend(v);}
  for (k,v) in one.death_sets{out.death_sets.entry(k).or_default().extend(v);}
  out.files+=1;
 }
 Ok(out)
}
#[cfg(test)]mod tests{
 use super::*;
 fn ins(c:u32,o:u32,a:&[u32])->Inst{Inst{cat:c,op:o,args:a.iter().flat_map(|x|x.to_le_bytes()).collect()}}
 fn repeated_event_bytes(events:usize,inst:usize,args:usize)->Vec<u8>{
  let eo=128;let io=eo+events*48;let ao=io+inst*32;let mut d=vec![0u8;ao+args];d[..4].copy_from_slice(b"EVD\0");
  fn set(d:&mut[u8],i:usize,n:usize){d[i..i+8].copy_from_slice(&(n as u64).to_le_bytes());}
  for (i,n) in [(16,events),(24,eo),(32,inst),(40,io),(112,args),(120,ao)]{set(&mut d,i,n);}
  for i in 0..events{let e=eo+i*48;set(&mut d,e,1000+i);set(&mut d,e+8,inst);}
  for j in 0..inst{set(&mut d,io+j*32+8,args);}
  let n=d.len() as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&n.to_le_bytes());z.extend_from_slice(&(!n).to_le_bytes());z.extend_from_slice(&d);
  let(mut a,mut b)=(1u32,0u32);for &v in &d{a=(a+v as u32)%65521;b=(b+a)%65521;}z.extend_from_slice(&((b<<16)|a).to_be_bytes());
  let mut h=vec![0u8;48];h[..4].copy_from_slice(b"DCX\0");h[4..8].copy_from_slice(b"DFLT");h[28..32].copy_from_slice(&(d.len() as u32).to_be_bytes());h[32..36].copy_from_slice(&(z.len() as u32).to_be_bytes());h[40..44].copy_from_slice(b"DCA\0");h.extend_from_slice(&z);h
 }
 #[test]fn overlapping_events_cannot_amplify_table_work(){
  assert!(parse(&repeated_event_bytes(1,192,8192)).is_some());
  assert!(parse(&repeated_event_bytes(64,192,8192)).is_none());
 }
 #[test]fn release_truncated_and_checksum_corrupt_events_are_rejected(){
  let raw=repeated_event_bytes(1,1,16);assert!(parse(&raw).is_some());for n in 0..raw.len(){assert!(parse(&raw[..n]).is_none(),"truncation {n}");}
  let mut b=raw.clone();let last=b.len()-1;b[last]^=1;assert!(parse(&b).is_none());
  let mut b=raw.clone();b[28..32].copy_from_slice(&u32::MAX.to_be_bytes());assert!(parse(&b).is_none());
 }
 #[test]fn duplicate_calls_do_not_amplify_pending_queue(){
  let mut local=Events::new();let call=ins(2000,6,&[0,5,123]);local.insert(0,Evt{ins:vec![call;25_000],pars:vec![]});
  local.insert(5,Evt{ins:vec![ins(4,0,&[0,0,1,0]),ins(2003,66,&[0,0,1])],pars:vec![(0,4,0,4),(1,4,0,4)]});
  let mut e=Evidence::default();walk(&local,&Events::new(),&BTreeSet::from([123]),&mut e).unwrap();assert_eq!(e.exact,BTreeSet::from([123]));
 }
 #[test]fn expand_and_map(){let evt=Evt{ins:vec![ins(4,0,&[0,0,1,0]),ins(2003,66,&[0,0,1]),ins(2003,11,&[1,0,0,90001])],pars:vec![(0,4,0,4),(1,4,0,4),(2,4,0,4)]};let mut local=Events::new();local.insert(0,Evt{ins:vec![ins(2000,6,&[0,5,123])],pars:vec![]});local.insert(5,evt);let mut e=Evidence::default();walk(&local,&Events::new(),&BTreeSet::from([123]),&mut e).unwrap();assert!(e.exact.contains(&123));assert!(e.gauges[&123].contains(&90001));}
 #[test]fn hp_zero_requires_terminal_banner_and_self_flag(){
  let ids=BTreeSet::from([123,456]);let hp=ins(4,14,&[0,123,5,0,0,1065353216]);
  let flag=ins(2003,66,&[0,123,1]);let banner=ins(2003,12,&[123,18]);
  let mut e=Evidence::default();collect(&[hp.clone(),flag.clone()],&ids,&mut e);assert!(!e.exact.contains(&123));
  collect(&[hp.clone(),flag.clone(),ins(2003,12,&[456,18])],&ids,&mut e);assert!(!e.exact.contains(&123));
  collect(&[hp.clone(),banner.clone(),ins(2003,66,&[0,456,1])],&ids,&mut e);assert!(e.exact.is_empty());
  collect(&[hp.clone(),banner.clone(),flag.clone()],&ids,&mut e);assert_eq!(e.exact,BTreeSet::from([123]));
  let mut e=Evidence::default();collect(&[ins(4,2,&[0,123,5,0,0,1065353216]),banner.clone(),flag.clone()],&ids,&mut e);assert_eq!(e.exact,BTreeSet::from([123]));
  let mut e=Evidence::default();collect(&[ins(4,14,&[0,123,5,5,0,1065353216]),banner,flag],&ids,&mut e);assert!(e.exact.is_empty());
 }
 #[test]fn aliases_not_unscoped(){let mut e=Evidence::default();let ids=BTreeSet::from([123]);collect(&[ins(2003,11,&[1,4_000_001,0,90001])],&ids,&mut e);assert!(e.aliases.is_empty());collect(&[ins(1003,2,&[256,123]),ins(2004,1,&[123,0]),ins(2003,11,&[1,4_000_001,0,90001])],&ids,&mut e);assert!(e.aliases[&123].contains(&90001));}
}

