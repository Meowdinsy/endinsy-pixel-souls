use crate::{er,event_map,sha256};
use std::{collections::{BTreeMap,BTreeSet},path::Path};
#[derive(Clone,Debug)]
pub struct Place{pub id:u32,pub source:u32,pub name:String,pub codes:Vec<String>,pub group:u32}
#[derive(Clone,Debug)]
pub struct Group{pub id:u32,pub main:bool,pub flag:Option<u32>,pub members:Vec<u32>}
#[derive(Clone,Debug)]
pub struct Layout{
 pub seed:u32,pub digest:String,pub places:BTreeMap<u32,Place>,pub groups:BTreeMap<u32,Group>,pub gauge:BTreeMap<u32,u32>,pub events:usize,pub map_gauge:BTreeMap<(u32,u32),u32>,pub vanilla:bool,
}
const MAIN:&str=include_str!("../research/er-main26-static.tsv");
const ART:&str=include_str!("../research/er-portrait-names.tsv");
const MAJOR44:&str=include_str!("../research/er-major44-static.tsv");
fn random_major_groups()->Result<BTreeSet<u32>,String>{
 let ids=MAJOR44.lines().map(str::trim).filter(|s|!s.is_empty()&&!s.starts_with('#')).map(|s|s.parse::<u32>().map_err(|_|"invalid major arena".to_owned())).collect::<Result<BTreeSet<_>,_>>()?;
 if ids.len()!=44{return Err("randomizer major roster must contain 44 arenas".into())}Ok(ids)
}
fn curated()->Result<Vec<(u32,u32,Vec<u32>)>,String>{
 let mut out=Vec::new();
 for l in MAIN.lines(){let l=l.trim().trim_start_matches('\u{feff}');if l.is_empty()||l.starts_with('#'){continue}
  let a=l.split('\t').collect::<Vec<_>>();if a.len()!=3{return Err("bad main arena table".into())}
  let flag=a[1].parse::<u32>().map_err(|_|"bad main flag")?;let members=a[2].split(',').map(|x|x.parse::<u32>().map_err(|_|"bad main entity".to_owned())).collect::<Result<Vec<_>,_>>()?;
  let id=*members.last().ok_or("empty main group")?;out.push((id,flag,members));
 }
 if out.len()!=26{return Err("main roster must be 26".into())}Ok(out)
}
fn art()->BTreeMap<&'static str,Vec<String>>{
 ART.lines().filter_map(|s|{let s=s.trim().trim_start_matches('\u{feff}');if s.starts_with('#'){return None}let(k,v)=s.split_once('\t')?;let codes=v.split(',').filter(|p|er::valid_portrait(p)).map(str::to_owned).collect();Some((k,codes))}).collect()
}
// Independently audited from local generated events. A quest flag is not an
// arena victory; Ymir remains manual until another signal is verified.
const SPECIAL:&[(u32,u32)]=&[
 (11000800,11000800),(30020800,30020800),(31110800,31110800),(35000800,35000800),
 (1036450340,1036450800),(1036480340,1036480800),(1037420340,1037420800),(1038520340,1038520800),
 (1039430340,1039430800),(1043370340,1043370800),(1044320340,1044320800),(1044320342,1044320850),
 (1052380800,1252380800),(1052520800,1252520800),(1054560800,1254560800),(2049440710,2049440800),
];
fn valid_flag(e:&event_map::Evidence,dest:u32,flag:u32)->bool{
 if dest==2051450720{return false}
 if dest==flag&&e.exact.contains(&dest){return true}
 if SPECIAL.contains(&(dest,flag)){
  return e.death_sets.get(&dest).is_some_and(|s|s.contains(&flag))||(dest==flag&&e.all_set.contains(&flag))
 }
 false
}
pub fn seed_from_log(log:&str)->Result<u32,String>{
 let head=log.lines().next().unwrap_or("").trim_start_matches('\u{feff}');
 let mut seeds=head.strip_prefix("Options and seed:").unwrap_or(head).split_whitespace().filter_map(|s|s.strip_prefix("seed:"));
 let raw=seeds.next().ok_or("missing seed")?;
 if raw.is_empty()||!raw.bytes().all(|c|c.is_ascii_digit()){return Err("invalid seed".into())}
 let v=raw.parse::<u32>().map_err(|_|"invalid seed")?;
 if seeds.next().is_some(){return Err("duplicate seed".into())}Ok(v)
}
// Enforce a bound before allocation and during the read, even if a log or
// database is replaced/grows concurrently. Error out rather than parse a prefix.
fn read_bounded(path:&Path,cap:usize,limit_error:&str)->Result<Vec<u8>,String>{
 use std::io::Read;let f=std::fs::File::open(path).map_err(|e|e.to_string())?;let m=f.metadata().map_err(|e|e.to_string())?;
 if !m.is_file()||m.len()>cap as u64{return Err(limit_error.into())}
 let mut b=Vec::with_capacity(m.len() as usize);f.take(cap as u64+1).read_to_end(&mut b).map_err(|e|e.to_string())?;
 if b.len()>cap{return Err(limit_error.into())}Ok(b)
}
// Only the independently verified complete v0.13.1 option combination
// promises all 218 placements / 208 arenas / 44 main. Other presets retain
// their dynamic rosters, including configurations that intentionally omit DLC.
fn is_audited_full_preset(log:&str)->bool{
 const KNOWN:&str="allmaps bossbgm changestats crashfix dlc dlcblessing dlckeysilo earlylegacy editnames enemy helper item mats phasehp raceloc_health raceloc_scadu raceloc_shops racemode_health racemode_key racemode_scadu racemode_upgrades scale spellshops v17 weaponprogression";
 let mut lines=log.lines();let Some(header)=lines.next().and_then(|h|h.trim_start_matches('\u{feff}').strip_prefix("Options and seed:"))else{return false};
 let found=header.split_whitespace().filter(|x|!x.starts_with("seed:")&&!x.starts_with("bias:")).collect::<BTreeSet<_>>();
 found==KNOWN.split_whitespace().collect()&&lines.take(5).any(|l|l.trim()=="Version: v0.13.1")
}
pub fn load(log_path:&Path,event_path:&Path)->Result<Layout,String>{
 let raw=read_bounded(log_path,16*1024*1024,"log exceeds 16 MiB")?;
 let log=std::str::from_utf8(&raw).map_err(|_|"invalid log UTF-8")?;
 let seed=seed_from_log(log)?;
 let cs=er::candidates(log)?;let ids=cs.iter().map(|x|u32::try_from(x.destination).map_err(|_|"invalid destination")).collect::<Result<BTreeSet<_>,_>>()?;
 let full=is_audited_full_preset(log);
 if full&&(!log.lines().any(|l|l.trim().strip_prefix("-- ").unwrap_or(l.trim()).starts_with("Basic placements"))
  ||ids.len()!=218||ids!=original_art().groups.keys().copied().collect()){
  return Err("Полный лог рандомайзера ещё не записан: ожидается 218 размещений и раздел Basic placements".into())
 }
 let ev=event_map::analyze(event_path,&ids)?;
 let layout=build(seed,sha256::hex(&raw),cs,ev)?;
 if full&&(layout.groups.len()!=208||layout.main_count()!=44){return Err("Полный список арен повреждён; ожидается 208 встреч и 44 основных".into())}
 Ok(layout)
}
fn build(seed:u32,digest:String,cs:Vec<er::Candidate>,ev:event_map::Evidence)->Result<Layout,String>{
 let names=art();let mut places=BTreeMap::new();let mut groups=BTreeMap::new();let mut assigned=BTreeSet::new();
 for c in cs{
  let id=u32::try_from(c.destination).map_err(|_|"destination overflow")?;
  let codes=names.get(c.source_name.as_str()).cloned().unwrap_or_default();
  if places.insert(id,Place{id,source:u32::try_from(c.source).map_err(|_|"source overflow")?,name:c.source_name,codes,group:id}).is_some(){return Err("duplicate destination".into())}
 }
 let major=random_major_groups()?;
 let mut group_defs=curated()?.into_iter().map(|(id,flag,members)|(id,flag,members,major.contains(&id))).collect::<Vec<_>>();
 group_defs.extend([(1041510800,1041510800,vec![1041510800,1041510801],false),(1248550800,1248550800,vec![1248550800,1248550801],false)]);
 for(id,flag,members,main)in group_defs{
  let mut present=members.into_iter().filter(|x|places.contains_key(x)).collect::<Vec<_>>();
  if present.is_empty(){continue}
  if !places.contains_key(&id){continue} // Do not guess missing final phase.
  if present.iter().any(|d|assigned.contains(d)){return Err("arena grouping overlaps".into())}
  let validated=valid_flag(&ev,id,flag).then_some(flag);
  for d in &present{assigned.insert(*d);places.get_mut(d).unwrap().group=id;}
  present.shrink_to_fit();groups.insert(id,Group{id,main,flag:validated,members:present});
 }
 for p in places.values(){if assigned.contains(&p.id){continue}
  let flag=if valid_flag(&ev,p.id,p.id){Some(p.id)}else{SPECIAL.iter().find(|&&(id,flag)|id==p.id&&valid_flag(&ev,id,flag)).map(|&(_,f)|f)};
  groups.insert(p.id,Group{id:p.id,main:major.contains(&p.id),flag,members:vec![p.id]});
 }
 // Independent groups sharing a flag must never double-count.
 let mut reverse=BTreeMap::<u32,Vec<u32>>::new();
 for g in groups.values(){if let Some(f)=g.flag{reverse.entry(f).or_default().push(g.id)}}
 for v in reverse.values().filter(|v|v.len()>1){for id in v{groups.get_mut(id).unwrap().flag=None}}
 let mut direct=BTreeMap::<u32,BTreeSet<u32>>::new();let mut alias=BTreeMap::<u32,BTreeSet<u32>>::new();
 for (d,ns)in &ev.gauges{if places.contains_key(d){for n in ns{direct.entry(*n).or_default().insert(*d);}}}
 for (d,ns)in &ev.aliases{if places.contains_key(d){for n in ns{alias.entry(*n).or_default().insert(*d);}}}
 // A direct and alias reading may use the same name for different
 // destinations. Never fall back to a globally ambiguous name; exact map
 // evidence below can still disambiguate each legitimate arena.
 for (n,ds)in alias{direct.entry(n).or_default().extend(ds);}
 let gauge:BTreeMap<_,_>=direct.into_iter().filter_map(|(n,ds)|(ds.len()==1).then(||(n,*ds.first().unwrap()))).collect();
 let map_gauge:BTreeMap<_,_>=ev.map_gauges.iter().filter_map(|(&k,ds)|{
  let ds=ds.iter().copied().filter(|d|places.contains_key(d)).collect::<BTreeSet<_>>();
  (ds.len()==1).then(|| (k,*ds.first().unwrap()))
 }).collect();
 if gauge.is_empty()&&map_gauge.is_empty(){return Err("no gauge identity mappings; seed/event layout unsupported".into())}
 Ok(Layout{seed,digest,places,groups,gauge,events:ev.files,map_gauge,vanilla:false})
}
impl Layout{
 pub fn main_count(&self)->usize{self.groups.values().filter(|g|g.main).count()}
 pub fn group_for_reading(&self,name:u32,handle:u64)->Option<(u32,u32)>{
  // An exact map identity wins for duplicate boss names. Never infer a
  // placement from a shared gauge name when multiple entities match.
  let map=(handle>>32)as u32;
  let d=self.map_gauge.get(&(map,name)).or_else(||self.gauge.get(&name))?;
  Some((self.places.get(d)?.group,*d))
 }
 pub fn group_for_gauge(&self,name:u32)->Option<(u32,u32)>{
  let d=*self.gauge.get(&name)?;Some((self.places.get(&d)?.group,d))
 }
}
// Compact derived data only — no original EMEVD payload or foreign tracker code.
pub fn export_static(l:&Layout)->String{
 let mut v=vec!["ERMAP1".to_owned(),format!("events\t{}",l.events)];
 for p in l.places.values(){v.push(format!("P\t{}\t{}\t{}\t{}",p.id,p.group,p.name.replace(['\t','\n','\r']," "),p.codes.join(",")))}
 for g in l.groups.values(){v.push(format!("G\t{}\t{}\t{}\t{}",g.id,u8::from(g.main),g.flag.unwrap_or(0),g.members.iter().map(u32::to_string).collect::<Vec<_>>().join(",")))}
 for (&n,&d) in &l.gauge{v.push(format!("N\t{n}\t{d}"))}
 for (&(m,n),&d) in &l.map_gauge{v.push(format!("M\t{m}\t{n}\t{d}"))}
 v.join("\n")+"\n"
}
pub fn load_static(p:&Path)->Result<Layout,String>{
 let raw=read_bounded(p,1024*1024,"vanilla database too large")?;
 let t=std::str::from_utf8(&raw).map_err(|_|"invalid vanilla map")?;
 let mut l=parse_static(t,sha256::hex(&raw))?;
 // Derived evidence from the original local EMEVD: m32_01_00_00 32012800,
 // m32_05_00_00 32052800, m39_20_00_00 39202800. Each has HP-zero,
 // boss-defeat banner for this entity, and SetEventFlag(entity, ON).
 // Apply at load-time; leave the stored static TSV and run digest unchanged.
 for id in [32010800,32050800,39200800]{
  if l.groups.values().any(|g|g.id!=id&&g.flag==Some(id)){return Err("duplicate verified vanilla flag".into())}
  let g=l.groups.get_mut(&id).ok_or("missing verified vanilla arena")?;
  if g.flag.is_none(){g.flag=Some(id)}
 }
 Ok(l)
}
fn parse_static(t:&str,digest:String)->Result<Layout,String>{
 let mut lines=t.lines();if lines.next()!=Some("ERMAP1"){return Err("invalid vanilla map version".into())}
 let(mut places,mut groups,mut gauge,mut map_gauge)=(BTreeMap::new(),BTreeMap::new(),BTreeMap::new(),BTreeMap::new());let mut events=0;
 let number=|x:&str|x.parse::<u32>().map_err(|_|"invalid vanilla mapping number".to_owned());
 for line in lines{let a=line.split('\t').collect::<Vec<_>>();match a.as_slice(){
  ["events",n]=>events=number(n)? as usize,
  ["P",id,g,name,codes]=>{let id=number(id)?;let group=number(g)?;let codes=codes.split(',').filter(|x|!x.is_empty()).map(str::to_owned).collect::<Vec<_>>();
   if name.is_empty()||codes.iter().any(|c|!er::valid_portrait(c))||places.insert(id,Place{id,source:id,group,name:(*name).into(),codes}).is_some(){return Err("invalid vanilla place".into())}},
  ["G",id,main,flag,members]=>{let id=number(id)?;let flag=number(flag)?;let members=members.split(',').map(number).collect::<Result<Vec<_>,_>>()?;
   if !["0","1"].contains(main)||members.is_empty()||members.iter().copied().collect::<BTreeSet<_>>().len()!=members.len()||groups.insert(id,Group{id,main:*main=="1",flag:(flag!=0).then_some(flag),members}).is_some(){return Err("invalid vanilla arena".into())}},
  ["N",n,d]=>{if gauge.insert(number(n)?,number(d)?).is_some(){return Err("duplicate gauge".into())}},
  ["M",m,n,d]=>{if map_gauge.insert((number(m)?,number(n)?),number(d)?).is_some(){return Err("duplicate mapped gauge".into())}},
  _=>return Err("invalid vanilla mapping row".into())
 }}
 if groups.values().filter(|g|g.main).count()!=26||places.is_empty()||gauge.is_empty()||events==0||groups.values().any(|g|g.members.iter().any(|d|places.get(d).map(|p|p.group)!=Some(g.id)))||places.values().any(|p|!groups.get(&p.group).is_some_and(|g|g.members.contains(&p.id)))||gauge.values().chain(map_gauge.values()).any(|d|!places.contains_key(d)){return Err("incomplete vanilla map".into())}
 let flags=groups.values().filter_map(|g|g.flag).collect::<Vec<_>>();if flags.iter().copied().collect::<BTreeSet<_>>().len()!=flags.len(){return Err("duplicate victory flag".into())}
 Ok(Layout{seed:0,digest,places,groups,gauge,map_gauge,events,vanilla:true})
}
// Original portrait identities derived from the exact same local vanilla map.
// This lookup never modifies the static map or its persisted run digest.
struct OriginalArt{by_code:BTreeMap<&'static str,Vec<u32>>,groups:BTreeMap<u32,u32>}
fn original_art()->&'static OriginalArt{
 static DATA:std::sync::OnceLock<OriginalArt>=std::sync::OnceLock::new();
 DATA.get_or_init(||{
  let mut by_code=BTreeMap::<&'static str,Vec<u32>>::new();let mut groups=BTreeMap::new();
  for l in include_str!("../research/er-vanilla-map.tsv").lines(){
   let a=l.split('\t').collect::<Vec<_>>();if let ["P",id,g,_name,codes]=a.as_slice(){
    if let (Ok(id),Ok(g))=(id.parse::<u32>(),g.parse::<u32>()){
     groups.insert(id,g);for c in codes.split(',').filter(|c|!c.is_empty()){by_code.entry(c).or_default().push(id);}
    }
   }
  }
  for ids in by_code.values_mut(){ids.sort_unstable();ids.dedup();}
  OriginalArt{by_code,groups}
 })
}
impl Layout{
 pub fn portrait_variant(&self,p:&Place,code:&str)->(usize,&'static str,&'static str){
  let orig=original_art();
  let original=orig.by_code.get(code).map(Vec::as_slice).unwrap_or(&[]);
  // Keep the variant attached to its original boss when the randomizer moves it.
  // Additional repeated instances of the same original receive unique accent indices.
  let placements=self.places.values().filter(|x|x.codes.iter().any(|c|c==code)).collect::<Vec<_>>();
  let mut extra=placements.iter().map(|x|x.source).filter(|id|!original.contains(id)).collect::<Vec<_>>();extra.sort_unstable();extra.dedup();
  let sources=original.len()+extra.len();
  let base=original.iter().position(|&id|id==p.source).or_else(||extra.iter().position(|&id|id==p.source).map(|i|i+original.len())).unwrap_or(0);
  let repeats=placements.iter().filter(|x|x.source==p.source&&x.id<p.id).count();
  let variant=if sources<=1&&placements.len()<=1{0}else{base+1+repeats*sources.max(1)};
  let (_,loc,region)=arena_meta(orig.groups.get(&p.source).copied().unwrap_or(p.group));
  (variant,region,loc)
 }
}
pub fn arena_meta(id:u32)->(&'static str,&'static str,&'static str){
 static META:std::sync::OnceLock<BTreeMap<u32,(&'static str,&'static str,&'static str)>>=std::sync::OnceLock::new();
 META.get_or_init(||include_str!("../research/er-arena-meta.tsv").lines().filter_map(|l|{let a=l.split('\t').collect::<Vec<_>>();if a.len()!=4{return None}Some((a[0].parse().ok()?,(a[1],a[2],a[3])))}).collect()).get(&id).copied().unwrap_or(("","","other"))
}
// A portable fixture for the cross-compiled native Windows test harness.
// Exercise the real on-disk loader without relying on the process working directory.
#[cfg(test)]
pub(crate) fn test_vanilla_layout()->Layout{
 let root=std::env::temp_dir().join(crate::uid());std::fs::create_dir(&root).unwrap();
 let path=root.join("er-vanilla-map.tsv");std::fs::write(&path,include_bytes!("../research/er-vanilla-map.tsv")).unwrap();
 let result=load_static(&path);std::fs::remove_dir_all(&root).unwrap();result.unwrap()
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn audited_vanilla_flags_do_not_change_run_digest(){
  let l=test_vanilla_layout();
  assert_eq!(l.digest,sha256::hex(include_bytes!("../research/er-vanilla-map.tsv")));
  assert_eq!(l.groups.len(),208);assert_eq!(l.main_count(),26);
  for id in [32010800,32050800,39200800]{assert_eq!(l.groups[&id].flag,Some(id));}
  assert_eq!(l.groups[&2051450720].flag,None);
 }
 #[test]fn repeated_portrait_variants_unique_and_follow_source(){
  let l=parse_static(include_str!("../research/er-vanilla-map.tsv"),"variant-test".into()).unwrap();
  let mut seen=BTreeMap::<String,BTreeSet<usize>>::new();
  for p in l.places.values(){for c in &p.codes{let(v,_,_)=l.portrait_variant(p,c);assert!(seen.entry(c.clone()).or_default().insert(v),"duplicate variant for {c} source {}",p.source);}}
  let p=l.places.get(&30020800).unwrap();let c=&p.codes[0];let (v,r,loc)=l.portrait_variant(p,c);assert!(v>0);assert!(!loc.is_empty());
  let mut moved=p.clone();moved.id=99999999;moved.group=99999999;let (v2,r2,loc2)=l.portrait_variant(&moved,c);assert_eq!((r,loc),(r2,loc2));assert!(v2>=v);
 }
 #[test]fn randomizer_major_44_matches_static_arenas(){
  let l=parse_static(include_str!("../research/er-vanilla-map.tsv"),"major-test".into()).unwrap();
  let major=random_major_groups().unwrap();assert_eq!(major.len(),44);assert_eq!(l.groups.len(),208);assert_eq!(l.main_count(),26);
  assert!(major.iter().all(|id|l.groups.contains_key(id)));assert!(l.groups.values().filter(|g|g.main).all(|g|major.contains(&g.id)));
  assert!(major.contains(&10000850));assert!(major.contains(&13000850));assert!(!major.contains(&1041510800));
  let cs=l.places.values().map(|p|er::Candidate{destination:p.id as _,source:p.source as _,source_name:p.name.clone()}).collect::<Vec<_>>();
  let mut e=event_map::Evidence::default();for p in l.places.values(){e.gauges.insert(p.id,BTreeSet::from([p.id]));}
  let r=build(1,"same-digest".into(),cs,e).unwrap();assert_eq!(r.main_count(),44);assert_eq!(r.groups.len(),208);assert_eq!(r.places.len(),218);
  assert_eq!(r.groups.keys().collect::<Vec<_>>(),l.groups.keys().collect::<Vec<_>>());assert_eq!(r.digest,"same-digest");
 }
 #[test]fn actual_randomizer_header(){assert_eq!(seed_from_log("Options and seed: allmaps enemy seed:1607523961\r\nVersion: v0.13.1"),Ok(1607523961));assert!(seed_from_log("Options and seed: seed:1 seed:2").is_err());}
 #[test]fn repeated_gauge_disambiguated_by_map(){
  let mut e=event_map::Evidence::default();e.gauges.insert(1,BTreeSet::from([777]));e.gauges.insert(2,BTreeSet::from([777]));e.map_gauges.insert((0x3c2a2400,777),BTreeSet::from([1]));e.map_gauges.insert((0x3c2b2400,777),BTreeSet::from([2]));e.gauges.insert(3,BTreeSet::from([888]));
  let cs=[1,2,3].into_iter().map(|x|er::Candidate{destination:x,source:x,source_name:"Frenzied Duelist".into()}).collect();let l=build(1,"x".into(),cs,e).unwrap();
  assert_eq!(l.group_for_reading(777,0x3c2a240000000001),Some((1,1)));assert_eq!(l.group_for_reading(777,0x3c2b240000000001),Some((2,2)));assert_eq!(l.group_for_reading(777,0x3c2c240000000001),None);
 }
 #[test]fn ymir_never_uses_unverified_quest_flag_even_with_exact_evidence(){
  let id=2051450720;let mut e=event_map::Evidence::default();e.exact.insert(id);e.gauges.insert(id,BTreeSet::from([777]));
  let c=er::Candidate{destination:id as u64,source:id as u64,source_name:"Count Ymir".into()};
  let l=build(1,"test".into(),vec![c],e).unwrap();assert_eq!(l.groups[&id].flag,None);
 }
 #[test]fn malformed_source_id_is_not_substituted_with_destination(){
  let mut e=event_map::Evidence::default();e.gauges.insert(1,BTreeSet::from([777]));
  let c=er::Candidate{destination:1,source:u64::from(u32::MAX)+1,source_name:"Frenzied Duelist".into()};
  assert!(build(1,"test".into(),vec![c],e).is_err());
 }
 #[test]fn release_alias_conflict_never_falls_back_to_wrong_arena(){
  let mut e=event_map::Evidence::default();e.gauges.insert(1,BTreeSet::from([777]));e.aliases.insert(2,BTreeSet::from([777]));
  e.map_gauges.insert((0x3c2a2400,777),BTreeSet::from([1,2]));e.gauges.insert(3,BTreeSet::from([888]));
  let cs=[1,2,3].into_iter().map(|x|er::Candidate{destination:x,source:x,source_name:"Frenzied Duelist".into()}).collect();let l=build(1,"x".into(),cs,e).unwrap();
  assert_eq!(l.group_for_reading(777,0x3c2a240000000001),None,"ambiguous direct/alias gauge mapped to wrong arena");
  assert_eq!(l.group_for_reading(777,0x3c2b240000000001),None);
  assert_eq!(l.group_for_reading(888,0x3c2b240000000001),Some((3,3)));
 }
 #[test]fn release_exact_map_disambiguates_direct_and_alias(){
  let mut e=event_map::Evidence::default();e.gauges.insert(1,BTreeSet::from([777]));e.aliases.insert(2,BTreeSet::from([777]));
  e.map_gauges.insert((0x3c2a2400,777),BTreeSet::from([1]));e.map_gauges.insert((0x3c2b2400,777),BTreeSet::from([2]));
  let cs=[1,2].into_iter().map(|x|er::Candidate{destination:x,source:x,source_name:"Frenzied Duelist".into()}).collect();let l=build(1,"x".into(),cs,e).unwrap();
  assert_eq!(l.group_for_reading(777,0x3c2a240000000001),Some((1,1)));assert_eq!(l.group_for_reading(777,0x3c2b240000000001),Some((2,2)));
  assert_eq!(l.group_for_reading(777,0x3c2c240000000001),None);
 }
 // A small generated DFLT/EVD fixture uses only ShowBossHealthBar instructions;
 // it is not copied from the game, and contains no unowned data.
 fn generated_gauge_event(ids:&[u32])->Vec<u8>{
  let ec=usize::from(!ids.is_empty());let eo=128;let io=eo+ec*48;let ao=io+ids.len()*32;let mut d=vec![0u8;ao+ids.len()*16];d[..4].copy_from_slice(b"EVD\0");
  fn q(d:&mut[u8],i:usize,n:usize){d[i..i+8].copy_from_slice(&(n as u64).to_le_bytes());}
  fn w(d:&mut[u8],i:usize,n:u32){d[i..i+4].copy_from_slice(&n.to_le_bytes());}
  for (i,n) in [(16,ec),(24,eo),(32,ids.len()),(40,io),(112,ids.len()*16),(120,ao)]{q(&mut d,i,n)}
  if ec>0{q(&mut d,eo,0);q(&mut d,eo+8,ids.len());}
  for (i,id) in ids.iter().enumerate(){let off=io+i*32;w(&mut d,off,2003);w(&mut d,off+4,11);q(&mut d,off+8,16);q(&mut d,off+16,i*16);for(j,n)in [1,*id,0,*id].into_iter().enumerate(){w(&mut d,ao+i*16+j*4,n);}}
  assert!(d.len()<=u16::MAX as usize);let n=d.len() as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&n.to_le_bytes());z.extend_from_slice(&(!n).to_le_bytes());z.extend_from_slice(&d);let(mut a,mut b)=(1u32,0u32);for &v in &d{a=(a+v as u32)%65521;b=(b+a)%65521;}z.extend_from_slice(&((b<<16)|a).to_be_bytes());
  let mut h=vec![0u8;48];h[..4].copy_from_slice(b"DCX\0");h[4..8].copy_from_slice(b"DFLT");h[28..32].copy_from_slice(&(d.len() as u32).to_be_bytes());h[32..36].copy_from_slice(&(z.len() as u32).to_be_bytes());h[40..44].copy_from_slice(b"DCA\0");h.extend_from_slice(&z);h
 }
 fn audited_header()->&'static str{"Options and seed: allmaps bossbgm changestats crashfix dlc dlcblessing dlckeysilo earlylegacy editnames enemy helper item mats phasehp raceloc_health raceloc_scadu raceloc_shops racemode_health racemode_key racemode_scadu racemode_upgrades scale spellshops v17 weaponprogression bias:20 seed:42\nVersion: v0.13.1\n-- Boss placements\n"}
 #[test]fn release_truncated_known_full_preset_cannot_be_loaded(){
  let root=std::env::temp_dir().join(crate::uid());std::fs::create_dir_all(&root).unwrap();let log=root.join("seed.txt");let id=10000800u32;
  std::fs::write(root.join("common_func.emevd.dcx"),generated_gauge_event(&[])).unwrap();std::fs::write(root.join("m10_00_00_00.emevd.dcx"),generated_gauge_event(&[id])).unwrap();
  let text=format!("{}Replacing A (#{id}) in X: Rellana (#{id}) from Y\n",audited_header());std::fs::write(&log,text).unwrap();
  assert!(load(&log,&root).is_err(),"partially written full preset accepted");std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_complete_known_full_preset_and_partial_other_setting(){
  let root=std::env::temp_dir().join(crate::uid());std::fs::create_dir_all(&root).unwrap();let log=root.join("seed.txt");let orig=test_vanilla_layout();let ids=orig.places.keys().copied().collect::<Vec<_>>();
  std::fs::write(root.join("common_func.emevd.dcx"),generated_gauge_event(&[])).unwrap();std::fs::write(root.join("m10_00_00_00.emevd.dcx"),generated_gauge_event(&ids)).unwrap();
  let mut text=audited_header().to_owned();for(i,id)in ids.iter().enumerate(){if i==52{text.push_str("-- Miniboss placements\n")}text.push_str(&format!("Replacing A (#{id}) in X: Rellana (#{id}) from Y\n"))}text.push_str("-- Basic placements\n");std::fs::write(&log,text).unwrap();
  let l=load(&log,&root).unwrap();assert_eq!((l.places.len(),l.groups.len(),l.main_count()),(218,208,44));
  // Deliberately different options must retain dynamic roster support.
  let text="Options and seed: enemy seed:43\nVersion: v0.13.1\n-- Boss placements\nReplacing A (#10000800) in X: Rellana (#10000800) from Y\n";std::fs::write(&log,text).unwrap();assert_eq!(load(&log,&root).unwrap().groups.len(),1);
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn release_repeated_source_full_208_arena_roster(){
  let orig=parse_static(include_str!("../research/er-vanilla-map.tsv"),"orig".into()).unwrap();let mut e=event_map::Evidence::default();let mut cs=Vec::new();
  for p in orig.places.values(){e.gauges.insert(p.id,BTreeSet::from([p.id]));e.exact.insert(p.id);cs.push(er::Candidate{destination:p.id as u64,source:30020800,source_name:orig.places[&30020800].name.clone()});}
  let l=build(7,"same-source".into(),cs,e).unwrap();assert_eq!((l.main_count(),l.groups.len(),l.places.len()),(44,208,218));
  let mut v=BTreeSet::new();for p in l.places.values(){assert!(!p.codes.is_empty());for c in &p.codes{assert!(v.insert(l.portrait_variant(p,c).0));}}
  assert_eq!(v.len(),218);assert!(l.groups[&2051450720].flag.is_none());
 }
 #[test]fn release_seed_bounds_and_syntax(){
  for bad in ["Options and seed: seed:+1","Options and seed: seed:-1","Options and seed: seed:4294967296","Options and seed: seed:","Options and seed: seed:11 seed:11"]{assert!(seed_from_log(bad).is_err(),"{bad}");}
  assert_eq!(seed_from_log("\u{feff}Options and seed: allmaps enemy seed:0\r\nVersion:"),Ok(0));assert_eq!(seed_from_log("Options and seed: seed:4294967295"),Ok(u32::MAX));
 }
 #[test]fn release_oversized_log_and_static_are_rejected(){
  let root=std::env::temp_dir().join(crate::uid());std::fs::create_dir_all(&root).unwrap();let log=root.join("log.txt");let static_path=root.join("map.tsv");
  std::fs::File::create(&log).unwrap().set_len(16*1024*1024+1).unwrap();std::fs::File::create(&static_path).unwrap().set_len(1024*1024+1).unwrap();
  assert!(load(&log,&root).unwrap_err().contains("16 MiB"));assert!(load_static(&static_path).unwrap_err().contains("too large"));std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn malformed_seed_and_duplicate_group_member_rejected(){
  assert!(seed_from_log("Options and seed: seed: seed:42").is_err());
  let map=include_str!("../research/er-vanilla-map.tsv");let group=map.lines().find(|l|l.starts_with("G	")).unwrap();let last=group.split('\t').last().unwrap();let member=last.split(',').next().unwrap();
  let modified=map.replacen(group,&format!("{group},{member}"),1);
  assert!(parse_static(&modified,"test".into()).is_err());
 }
 #[test]fn no_duplicate_flags_or_ambiguous_names(){
  let mut e=event_map::Evidence::default();e.exact.extend([1041510800,18000850]);e.gauges.insert(1041510800,BTreeSet::from([11,12]));e.gauges.insert(1041510801,BTreeSet::from([13]));e.gauges.insert(18000850,BTreeSet::from([11,14]));
  let cs=[1041510800,1041510801,18000850].into_iter().map(|x|er::Candidate{destination:x,source:x,source_name:"Frenzied Duelist".into()}).collect();
  let l=build(1,"x".into(),cs,e).unwrap();assert_eq!(l.groups.len(),2);assert_eq!(l.group_for_gauge(11),None);assert_eq!(l.group_for_gauge(13),Some((1041510800,1041510801)));assert_eq!(l.groups[&1041510800].flag,Some(1041510800));assert_eq!(l.places[&18000850].codes,vec!["C16"]);
 }
}

