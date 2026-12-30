//! Original spoiler-log reader, based on the observed text format and installed game facts.
use std::collections::{BTreeMap,BTreeSet};

/// Arena entity, completion flag, and whether a live victory has been verified.
pub const ARENAS: &[(u32,u32,bool)] = &[
    (1810800,16,true), (1010700,11010901,true), (1010750,11010902,false),
    (1010800,3,true), (1200801,11200900,false), (1300800,6,false),
    (1000800,2,false), (1400800,9,true), (1500800,11,false),
    (1510650,11510900,false), (1510800,12,false), (1200800,5,false),
    (1600800,13,false), (1310800,7,false), (1410400,11410410,false),
    (1410600,11410900,false), (1410700,11410901,false), (1100160,4,false),
    (1210800,11210000,false), (1210820,11210001,false), (1210840,11210002,false),
    (1410800,10,false), (1700800,14,false), (1810810,11810900,false),
    (1210401,11210005,false), (1800800,15,false),
];
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Placement { pub destination:u32, pub source:u32, pub name:String }
#[derive(Clone,Debug)]
pub struct Arena {pub destination:u32,pub flag:u32,pub observed:bool,pub first:Placement,
    /// Alternative second-phase branches, resolved from the completed arena's branch flag.
    pub branches:Vec<Placement>}
#[derive(Clone,Debug)]
pub struct Mapping {pub seed:u32,pub arenas:Vec<Arena>}
fn split_entity(s:&str)->Result<(&str,u32,&str),String>{
    let (name,tail)=s.split_once(" (#").ok_or("missing entity")?;
    let (id,rest)=tail.split_once(')').ok_or("missing entity terminator")?;
    let id=id.parse::<u32>().map_err(|_|"invalid entity")?;
    if name.trim().is_empty(){return Err("empty name".into());}
    Ok((name,id,rest))
}
/// Maximum decoded text field width supported by the history format.
pub const MAX_NAME_BYTES:usize=32768;
pub fn parse(input:&str, expected_seed:u32)->Result<Mapping,String>{
    if input.len()>16*1024*1024{return Err("log exceeds 16 MiB".into());}
    let mut seeds=Vec::new(); let mut rows=BTreeMap::new(); let mut section=false; let mut found=false;
    let known:BTreeSet<_>=ARENAS.iter().map(|x|x.0).chain([1510801,1510811]).collect();
    for raw in input.lines(){
        let line=raw.trim().trim_start_matches('\u{feff}');
        if let Some(header)=line.strip_prefix("Options and seed:"){
            for token in header.split_whitespace(){
                if let Some(seed)=token.strip_prefix("seed:"){seeds.push(seed.parse::<u32>().map_err(|_|"invalid seed")?);}
            }
        }
        if line=="-- Boss placements" {
            if found{return Err("multiple boss sections".into());} found=true; section=true; continue;
        }
        if line.starts_with("--"){section=false;}
        if !section||line.is_empty(){continue;}
        let line=line.strip_prefix("Replacing ").ok_or("unexpected boss row")?;
        let (_,destination,rest)=split_entity(line)?;
        let (_,replacement)=rest.strip_prefix(" in ").ok_or("missing destination location")?.split_once(": ").ok_or("missing replacement")?;
        let (name,source,tail)=split_entity(replacement)?;
        if name.len()>MAX_NAME_BYTES{return Err("replacement name exceeds history text limit".into());}
        if !tail.starts_with(" from "){return Err("missing replacement location".into());}
        if !known.contains(&destination)||!known.contains(&source){return Err(format!("unknown boss entity {destination}/{source}"));}
        if rows.insert(destination,Placement{destination,source,name:name.to_string()}).is_some(){return Err(format!("duplicate destination {destination}"));}
    }
    if seeds.as_slice()!=[expected_seed]{return Err("log seed differs from explicitly selected seed".into());}
    if !found||rows.len()!=known.len()||!known.iter().all(|id|rows.contains_key(id)){return Err("incomplete or unsupported boss layout".into());}
    let mut arenas=Vec::new();
    for &(destination,flag,observed) in ARENAS{
        let first=rows.remove(&destination).ok_or("missing arena")?;
        let branches=if destination==1510800 {vec![rows.remove(&1510801).ok_or("missing branch")?,rows.remove(&1510811).ok_or("missing branch")?]}else{vec![]};
        arenas.push(Arena{destination,flag,observed,first,branches});
    }
    Ok(Mapping{seed:expected_seed,arenas})
}
/// Return a read-only estimate, never invent a state for unavailable flags.
/// The two phase alternatives are deliberately excluded from the count.
pub fn summary(map:&Mapping,mut flag:impl FnMut(u32)->Option<bool>)->(usize,usize,usize){
    let mut confirmed=0;let mut candidates=0;let mut unknown=0;
    for arena in &map.arenas{
        match flag(arena.flag){Some(true) if arena.observed=>confirmed+=1,Some(true)=>candidates+=1,None=>unknown+=1,_=>{}}
    }
    (confirmed,candidates,unknown)
}
#[cfg(test)]
mod tests{
    use super::*;
    const LIVE:&str=include_str!("../research/fixtures/synthetic_log_610000004_1.txt");
    #[test]fn four_synthetic_seeds(){
        for (text,seed) in [
            (LIVE,610000004),
            (include_str!("../research/fixtures/synthetic_log_610000003_1.txt"),610000003),
            (include_str!("../research/fixtures/synthetic_log_610000002_1.txt"),610000002),
            (include_str!("../research/fixtures/synthetic_log_610000001_1.txt"),610000001),
        ] { let m=parse(text,seed).unwrap(); assert_eq!(m.arenas.len(),26);assert_eq!(m.arenas.iter().map(|a|1+a.branches.len()).sum::<usize>(),28);assert_eq!(m.arenas.iter().map(|a|a.flag).collect::<BTreeSet<_>>().len(),26);}
    }
    #[test]fn synthetic_verified_mapping(){
        let m=parse(LIVE,610000004).unwrap();
        assert_eq!(m.arenas[0].first.source,1510800);
        assert_eq!(m.arenas[1].first.source,1510811);
        assert_eq!(m.arenas[3].first.source,1400800);
        assert_eq!(m.arenas[3].flag,3);
        assert_eq!(summary(&m,|id|Some(matches!(id,16|11010901|3))),(3,0,0));
    }
    #[test]fn rejects_stale(){assert!(parse(LIVE,610000001).is_err());}
    #[test]fn rejects_truncated(){assert!(parse(LIVE.lines().take(15).collect::<Vec<_>>().join("\n").as_str(),610000004).is_err());}
    #[test]fn phase_not_extra_win(){let m=parse(LIVE,610000004).unwrap();assert_eq!(summary(&m,|id|Some(id==12)),(0,1,0));}
    #[test]fn read_failure_unknown(){let m=parse(LIVE,610000004).unwrap();assert_eq!(summary(&m,|_|None),(0,0,26));}
}
