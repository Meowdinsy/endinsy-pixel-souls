//! Own decoder: game register SetBossGauge/ClearBossGauge; two 20-byte slots.
//! Disassembly from installed, hash-guarded DSR executable, no external tracker.
pub const GAUGE_MANAGER_RVA:u64=0x1c88d98;
pub const WORLD_MANAGER_RVA:u64=0x1c77e50;
pub const GAUGE_OFFSET:u64=0x1050;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Gauge{pub display:u32,pub handle:u32}
pub fn decode(bytes:&[u8])->Option<Vec<Gauge>>{
 if bytes.len()!=40{return None;}
 let mut out=Vec::new();
 for x in bytes.chunks_exact(20){
  let display=u32::from_le_bytes(x[..4].try_into().ok()?);
  let handle=u32::from_le_bytes(x[4..8].try_into().ok()?);
  match (display==u32::MAX,handle==u32::MAX){
   (true,true)=>{},(false,false) if display>0=>out.push(Gauge{display,handle}),_=>return None,
  }
 }Some(out)
}
pub fn resolve(handle:u32,pairs:&[(u32,u32)])->Option<u32>{
 let exact:std::collections::BTreeSet<_>=pairs.iter().filter(|x|x.1==handle).map(|x|x.0).collect();
 if exact.len()==1{return exact.first().copied();}if exact.len()>1{return None;}
 let matched:std::collections::BTreeSet<_>=pairs.iter().filter(|x|(x.1&0xfffff)==(handle&0xfffff)).map(|x|x.0).collect();
 if matched.len()==1{matched.first().copied()}else{None}
}
pub fn canonical(entity:u32)->u32{match entity{1010801=>1010800,1510810=>1510800,1410802=>1410800,x=>x}}
#[cfg(test)]mod tests{use super::*;
 #[test]fn empty(){let mut b=[0;40];b[..8].fill(255);b[20..28].fill(255);assert_eq!(decode(&b),Some(vec![]));}
 #[test]fn active_and_clear(){let mut b=[0;40];b[0..4].copy_from_slice(&1234u32.to_le_bytes());b[4..8].copy_from_slice(&0x10040006u32.to_le_bytes());b[20..28].fill(255);assert_eq!(decode(&b).unwrap(),vec![Gauge{display:1234,handle:0x10040006}]);b[..8].fill(255);assert_eq!(decode(&b),Some(vec![]));}
 #[test]fn partial_invalid(){let mut b=[0;40];b[..4].fill(255);assert_eq!(decode(&b),None);}
 #[test]fn exact_and_masked(){assert_eq!(resolve(0x10040006,&[(1810800,0x10040006)]),Some(1810800));assert_eq!(resolve(0x20040006,&[(1810800,0x10040006)]),Some(1810800));assert_eq!(resolve(0x20040006,&[(1810800,0x10040006),(1010700,0x30040006)]),None);}
 #[test]fn aliases(){assert_eq!(canonical(1010801),1010800);assert_eq!(canonical(1510810),1510800);assert_eq!(canonical(1510811),1510811);}
}
