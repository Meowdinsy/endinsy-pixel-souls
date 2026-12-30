//! Independent encounter state machine. No game-specific offsets or external tracker code.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    pub game: String,
    pub character: String,
    pub cycle: u32,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encounter {
    pub id: String,
    /// Portraits/phases belonging to this one encounter.
    pub portraits: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// Authoritatively observed completed-encounter flag, not phase or HP.
    Completion { id: String, set: bool },
    BattleStarted(String),
    BattleEnded,
    Death,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Baseline,
    Victory(String),
    Ignored,
    ActiveChanged,
}

pub struct Engine {
    scope: Scope,
    encounters: BTreeMap<String, Encounter>,
    seen: BTreeMap<String, bool>,
    wins: BTreeSet<String>,
    active: Option<String>,
}

impl Engine {
    pub fn new(scope: Scope, encounters: Vec<Encounter>) -> Result<Self, String> {
        let mut map = BTreeMap::new();
        for encounter in encounters {
            if encounter.id.is_empty() || encounter.portraits.is_empty() {
                return Err("invalid encounter".into());
            }
            if map.insert(encounter.id.clone(), encounter).is_some() {
                return Err("duplicate encounter id".into());
            }
        }
        Ok(Self {scope, encounters: map, seen: BTreeMap::new(), wins: BTreeSet::new(), active: None})
    }
    pub fn apply(&mut self, scope: &Scope, signal: Signal) -> Change {
        // Never mix character, NG cycle, game or randomizer seed.
        if scope != &self.scope { return Change::Ignored; }
        match signal {
            Signal::Completion {id, set} => {
                if !self.encounters.contains_key(&id) { return Change::Ignored; }
                let old = self.seen.insert(id.clone(), set);
                // A flag which was already set on first observation is not a new win.
                if old.is_none() { return Change::Baseline; }
                if old == Some(false) && set && self.wins.insert(id.clone()) {
                    if self.active.as_ref() == Some(&id) { self.active = None; }
                    Change::Victory(id)
                } else { Change::Ignored }
            }
            Signal::BattleStarted(id) if self.encounters.contains_key(&id) && !self.wins.contains(&id) => {
                if self.active.as_ref() == Some(&id) { return Change::Ignored; }
                self.active = Some(id);
                Change::ActiveChanged
            }
            Signal::Disconnected => {
                // Upon a new connection, establish baseline again. Keep existing wins.
                self.seen.clear();
                self.active = None;
                Change::ActiveChanged
            }
            Signal::Death | Signal::BattleEnded => {
                if self.active.take().is_some() { Change::ActiveChanged } else { Change::Ignored }
            }
            _ => Change::Ignored,
        }
    }
    pub fn total(&self) -> usize { self.encounters.len() }
    pub fn count(&self) -> usize { self.wins.len() }
    pub fn active(&self) -> Option<&str> { self.active.as_deref() }
    pub fn won_portraits(&self) -> BTreeSet<String> {
        self.wins.iter().flat_map(|id| self.encounters[id].portraits.iter().cloned()).collect()
    }
    pub fn wins(&self) -> &BTreeSet<String> { &self.wins }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope { Scope {game:"ds1".into(), character:"test".into(), cycle:0, seed:Some(42)} }
    fn encounter(id: &str, portraits: &[&str]) -> Encounter {
        Encounter {id:id.into(), portraits:portraits.iter().map(|p|p.to_string()).collect()}
    }
    fn engine() -> Engine { Engine::new(scope(), vec![encounter("arena-a",&["ornstein","smough"]),encounter("arena-b",&["ornstein"]),encounter("arena-c",&["sif"])]).unwrap() }
    fn flag(e: &mut Engine, id: &str, set: bool) -> Change {
        e.apply(&scope(), Signal::Completion{id:id.into(),set})
    }
    #[test] fn pair_is_one_victory() {
        let mut e=engine(); flag(&mut e,"arena-a",false);
        assert!(matches!(flag(&mut e,"arena-a",true),Change::Victory(_)));
        assert_eq!(e.count(),1); assert_eq!(e.won_portraits().len(),2);
    }
    #[test] fn repeated_boss_separate_arena() {
        let mut e=engine(); for id in ["arena-a","arena-b"] {flag(&mut e,id,false);flag(&mut e,id,true);}
        assert_eq!(e.count(),2); assert_eq!(e.total(),3);
    }
    #[test] fn death_no_win_and_clears_active() {
        let mut e=engine();flag(&mut e,"arena-a",false);
        e.apply(&scope(), Signal::BattleStarted("arena-a".into()));
        e.apply(&scope(), Signal::Death);
        assert_eq!(e.count(),0);assert_eq!(e.active(),None);
    }
    #[test] fn leave_no_win() {
        let mut e=engine(); e.apply(&scope(),Signal::BattleStarted("arena-a".into()));e.apply(&scope(),Signal::BattleEnded);
        assert_eq!(e.active(),None); assert_eq!(e.count(),0);
    }
    #[test] fn prior_completed_not_a_new_win() {
        let mut e=engine();assert_eq!(flag(&mut e,"arena-a",true),Change::Baseline);assert_eq!(e.count(),0);
    }
    #[test] fn duplicate_flag_no_win() {
        let mut e=engine();flag(&mut e,"arena-a",false);flag(&mut e,"arena-a",true);
        flag(&mut e,"arena-a",true);flag(&mut e,"arena-a",false);flag(&mut e,"arena-a",true);
        assert_eq!(e.count(),1);
    }
    #[test] fn disconnection_discards_stale_state() {
        let mut e=engine();flag(&mut e,"arena-a",false);e.apply(&scope(),Signal::Disconnected);
        flag(&mut e,"arena-a",true);assert_eq!(e.count(),0);
    }
    #[test] fn reconnect_preserves_victories() {
        let mut e=engine();flag(&mut e,"arena-a",false);flag(&mut e,"arena-a",true);
        e.apply(&scope(),Signal::Disconnected);flag(&mut e,"arena-a",true);assert_eq!(e.count(),1);
    }
    #[test] fn scopes_do_not_mix() {
        let mut e=engine();flag(&mut e,"arena-a",false);
        let mut other=scope();other.seed=Some(43);
        assert_eq!(e.apply(&other,Signal::Completion{id:"arena-a".into(),set:true}),Change::Ignored);
        other=scope();other.cycle=1;
        assert_eq!(e.apply(&other,Signal::Completion{id:"arena-a".into(),set:true}),Change::Ignored);
        assert_eq!(e.count(),0);
    }
    #[test] fn unknown_flags_do_not_count() {
        let mut e=engine();flag(&mut e,"unknown",false);flag(&mut e,"unknown",true);assert_eq!(e.count(),0);
    }
    #[test] fn invalid_duplicate_ids_fail() {
        assert!(Engine::new(scope(),vec![encounter("a",&["p"]),encounter("a",&["q"])]).is_err());
    }
    #[test] fn victory_clears_matching_active() {
        let mut e=engine();flag(&mut e,"arena-a",false);e.apply(&scope(),Signal::BattleStarted("arena-a".into()));flag(&mut e,"arena-a",true);
        assert_eq!(e.active(),None);
    }
}
