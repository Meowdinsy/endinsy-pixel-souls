//! Differential bit search. Addresses are session-local candidates, never verified flags.
use std::collections::BTreeMap;
pub type Snapshot = BTreeMap<usize, Vec<u8>>;

pub struct Experiment {
    base: Snapshot,
    stable: Snapshot,
    possible: Option<Snapshot>,
}
impl Experiment {
    pub fn new(base: Snapshot) -> Self {
        let stable=base.iter().map(|(&addr,bytes)|(addr,vec![255;bytes.len()])).collect();
        Self{base,stable,possible:None}
    }
    pub fn control(&mut self, sample:&Snapshot) -> Result<(), &'static str> {
        if self.possible.is_some() { return Err("controls must precede victory capture"); }
        self.stable.retain(|addr, mask| {
            let Some(data)=sample.get(addr) else {return false;};
            let before=&self.base[addr];
            if data.len()!=before.len() {return false;}
            for ((m,b),a) in mask.iter_mut().zip(before).zip(data) { *m &= !(*b ^ *a); }
            mask.iter().any(|m|*m!=0)
        });
        Ok(())
    }
    pub fn victory(&mut self, sample:&Snapshot) -> Result<(), &'static str> {
        if self.possible.is_some(){return Err("already captured victory; use verify");}
        let mut possible=Snapshot::new();
        for (&addr,mask) in &self.stable {
            let Some(data)=sample.get(&addr) else {continue;};
            let before=&self.base[&addr]; if data.len()!=before.len(){continue;}
            let bits:Vec<_>=mask.iter().zip(before).zip(data).map(|((m,b),a)|*m & !*b & *a).collect();
            if bits.iter().any(|m|*m!=0){possible.insert(addr,bits);}
        }
        self.possible=Some(possible);Ok(())
    }
    pub fn verify(&mut self, sample:&Snapshot) -> Result<(), &'static str> {
        let Some(possible)=self.possible.as_mut() else { return Err("capture victory first"); };
        possible.retain(|addr,mask|{
            let Some(data)=sample.get(addr) else{return false;};
            if data.len()!=mask.len(){return false;}
            for (m,a) in mask.iter_mut().zip(data){*m &= *a;}
            mask.iter().any(|m|*m!=0)
        }); Ok(())
    }
    pub fn count(&self) -> Option<u64> {
        self.possible.as_ref().map(|s|s.values().flatten().map(|b|b.count_ones() as u64).sum())
    }
    pub fn candidates(&self, limit:usize) -> Vec<(usize,u8)> {
        let mut out=Vec::new(); if limit==0{return out;}
        if let Some(s)=&self.possible { for (&addr,masks) in s { for (i,mask) in masks.iter().enumerate(){ for bit in 0..8 {
            if *mask & (1<<bit)!=0 {out.push((addr+i,bit));if out.len()>=limit{return out;}}
        }}}} out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn snap(data:&[u8])->Snapshot {BTreeMap::from([(0x1000,data.to_vec())])}
    #[test] fn excludes_changing_bits() {
        let mut e=Experiment::new(snap(&[0]));e.control(&snap(&[1])).unwrap();e.control(&snap(&[0])).unwrap();
        e.victory(&snap(&[3])).unwrap();assert_eq!(e.candidates(8),vec![(0x1000,1)]);
    }
    #[test] fn excludes_transient_victory_bits() {
        let mut e=Experiment::new(snap(&[0,0]));e.victory(&snap(&[1,2])).unwrap();e.verify(&snap(&[0,2])).unwrap();
        assert_eq!(e.candidates(5),vec![(0x1001,1)]);
    }
    #[test] fn existing_set_bits_not_candidates() {
        let mut e=Experiment::new(snap(&[1]));e.victory(&snap(&[3])).unwrap();assert_eq!(e.candidates(5),vec![(0x1000,1)]);
    }
    #[test] fn missing_memory_is_not_evidence() {
        let mut e=Experiment::new(snap(&[0]));e.control(&Snapshot::new()).unwrap();e.victory(&snap(&[1])).unwrap();assert_eq!(e.count(),Some(0));
    }
    #[test] fn out_of_order_capture_rejected() {
        let mut e=Experiment::new(snap(&[0]));assert!(e.verify(&snap(&[1])).is_err());e.victory(&snap(&[1])).unwrap();assert!(e.control(&snap(&[1])).is_err());
    }
}
