//! Independent DS1 flag address translation, experimentally identified from installed game.
//! Input: factual field/layout observations from the installed game, not another tracker.
use std::collections::BTreeMap;

pub const EXPECTED_HASH:&str="a45aaa36dd2f6cc151670a639ea5547043cf38ea79ff4178b963c6ed71f98d7b";
pub const FLAG_MANAGER_RVA:u64=0x1c7c5f0;
pub const REGION_MANAGER_RVA:u64=0x1c7a058;
/// Known numeric IDs extracted from installed events. Not a validated list of encounters.
pub const RESEARCH_FLAGS:&[u32]=&[2,3,4,5,6,7,9,10,11,12,13,14,15,16,17,11010901,11010902,11200900,11210000,11210001,11210002,11210004,11210005,11410900,11410901,11410410,11510900,11510902,11510903,11600900,11810900,11810001];

pub trait ReadMemory {
    fn bytes(&self,address:u64, size:usize)->Option<Vec<u8>>;
    fn u8(&self,a:u64)->Option<u8>{self.bytes(a,1)?.first().copied()}
    fn u32(&self,a:u64)->Option<u32>{Some(u32::from_le_bytes(self.bytes(a,4)?.try_into().ok()?))}
    fn u64(&self,a:u64)->Option<u64>{Some(u64::from_le_bytes(self.bytes(a,8)?.try_into().ok()?))}
}
fn valid_ptr(p:u64)->Option<u64>{(0x10000..0x0000_8000_0000_0000).contains(&p).then_some(p)}
fn pointer(m:&impl ReadMemory,a:u64)->Option<u64>{valid_ptr(m.u64(a)?)}
#[derive(Clone,Debug)]
pub struct FlagLayout{
    base:u64,
    manager:u64,
    groups:u64,
    regions:BTreeMap<(u32,u32),u32>,
}
impl FlagLayout{
    pub fn from_memory(m:&impl ReadMemory,base:u64)->Option<Self>{
        let manager=pointer(m,base.checked_add(FLAG_MANAGER_RVA)?)?;
        if m.u8(manager+0x224)?!=1{return None;}
        let groups=pointer(m,manager+0x218)?;
        let region_mgr=pointer(m,base.checked_add(REGION_MANAGER_RVA)?)?;
        let region_table=pointer(m,region_mgr+0x18)?;
        let n=m.u32(region_table+8)?;
        if n==0||n>64{return None;}
        let roots=pointer(m,region_table+0x10)?;
        let mut regions=BTreeMap::new();
        for i in 0..n{
            let record=roots+u64::from(i)*0x40;
            let area=m.u8(record+0xb)? as u32;
            let subcount=m.u32(record+0x20)?;
            if subcount>64{return None;}
            if subcount==0{continue;}
            let sub=pointer(m,record+0x28)?;
            for j in 0..subcount{
                let r=sub+u64::from(j)*0x70;
                let code=m.u32(r+8)?;
                let a=code>>24; let block=(code>>16)&255;
                let index=m.u32(r+0x20)?.checked_add(1)?;
                if a!=area||block>9||index>128{return None;}
                if regions.insert((a,block),index).is_some(){return None;}
            }
        }
        Some(Self{base,manager,groups,regions})
    }
    pub fn read(&self,m:&impl ReadMemory,id:u32)->Option<bool>{
        if id>99999999{return None;}
        // IDs encode category, two-digit area, area block, decimal group, and bit index.
        let category=(id/10_000_000)%10;
        let area=(id/100_000)%100;
        let block=(id/10_000)%10;
        let group=(id/1_000)%10;
        let bit=id%1000;
        let index=if area==99||(area==0&&block==0){0}else{*self.regions.get(&(area,block))?};
        let category_base=pointer(m,self.groups+u64::from(category)*24)?;
        let block_ptr=pointer(m,category_base+u64::from(index)*0xa8+u64::from(group)*16)?;
        let word=m.u32(block_ptr+u64::from(bit/32)*4)?;
        Some((word & (1u32<<(31-bit%32)))!=0)
    }
    pub fn coherent(&self,m:&impl ReadMemory)->bool{
        pointer(m,self.base+FLAG_MANAGER_RVA)==Some(self.manager)
            && m.u8(self.manager+0x224)==Some(1)
            && pointer(m,self.manager+0x218)==Some(self.groups)
    }
}
#[cfg(test)]mod tests{
 use super::*;
 #[derive(Default)]struct Fake(BTreeMap<u64,u8>);
 impl Fake{fn put(&mut self,a:u64,b:&[u8]){for(i,x) in b.iter().enumerate(){self.0.insert(a+i as u64,*x);}}fn q(&mut self,a:u64,v:u64){self.put(a,&v.to_le_bytes());}fn d(&mut self,a:u64,v:u32){self.put(a,&v.to_le_bytes());}}
 impl ReadMemory for Fake{fn bytes(&self,a:u64,n:usize)->Option<Vec<u8>>{(0..n).map(|i|self.0.get(&(a+i as u64)).copied()).collect()}}
 fn fixture()->(Fake,u64){let mut m=Fake::default();let base=0x140000000;
 m.q(base+FLAG_MANAGER_RVA,0x100000);m.put(0x100224,&[1]);m.q(0x100218,0x200000);
 m.q(base+REGION_MANAGER_RVA,0x300000);m.q(0x300018,0x310000);m.d(0x310008,1);m.q(0x310010,0x320000);m.put(0x32000b,&[18]);m.d(0x320020,1);m.q(0x320028,0x330000);m.d(0x330008,0x12010000);m.d(0x330020,16);
 m.q(0x200000,0x400000);m.q(0x400000,0x410000);m.d(0x410000,1<<15);
 m.q(0x200018,0x500000);m.q(0x500000+17*0xa8,0x510000);m.d(0x510000,1<<30);
 (m,base)}
 #[test]fn low_id_follows_mask(){let(m,b)=fixture();let l=FlagLayout::from_memory(&m,b).unwrap();assert_eq!(l.read(&m,16),Some(true));assert_eq!(l.read(&m,15),Some(false));}
 #[test]fn local_map_group(){let(m,b)=fixture();let l=FlagLayout::from_memory(&m,b).unwrap();assert_eq!(l.read(&m,11810001),Some(true));assert_eq!(l.read(&m,11810002),Some(false));assert_eq!(l.read(&m,11910001),None);}
 #[test]fn unload_prevents_data(){let(mut m,b)=fixture();let l=FlagLayout::from_memory(&m,b).unwrap();m.put(0x100224,&[0]);assert!(!l.coherent(&m));assert!(FlagLayout::from_memory(&m,b).is_none());}
 #[test]fn rejects_unknown_layout(){let(mut m,b)=fixture();m.d(0x310008,0xffffffff);assert!(FlagLayout::from_memory(&m,b).is_none());}
}
