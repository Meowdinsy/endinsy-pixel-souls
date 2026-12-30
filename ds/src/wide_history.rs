//! Optional OBS presentation history. It is intentionally not an authority
//! for progress, flags, timer credit or character selection. Older profiles
//! remain byte-for-byte compatible; this journal survives widget restarts
//! and is scoped to the verified profile and actual mapping fingerprint.
use std::{collections::BTreeSet,fs,path::{Path,PathBuf},time::{Duration,Instant}};
use super::profiles;
const MAGIC:&str="ENDINSY_DS_WIDE_V1";
const CAP:usize=8192;

#[derive(Default)]
pub(super) struct WideHistory {
    key:String,
    pub ids:Vec<u32>,
    observed:BTreeSet<u32>,
    pub approximate:bool,
    dirty:bool,
    protected:bool,
    retry:Option<Instant>,
}

impl WideHistory {
    fn path(data:&Path,key:&str)->PathBuf { data.join(format!("roulette-v1-{key}.txt")) }
    fn decode(text:&str,key:&str)->Option<(Vec<u32>,BTreeSet<u32>,bool)> {
        let (body,hash)=text.rsplit_once("\nSHA256\t")?;
        if endinsy_pixel_souls::sha256::hex(body.as_bytes())!=hash {return None;}
        let mut lines=body.lines();
        if lines.next()!=Some(MAGIC)||lines.next()!=Some(key){return None;}
        let approximate=match lines.next()?{"0"=>false,"1"=>true,_=>return None};
        let mut ids=Vec::new();let mut observed=BTreeSet::new();let mut uniq=BTreeSet::new();
        for row in lines {
            let (id,seen)=row.split_once('\t')?;
            let id:u32=id.parse().ok()?;
            if id==0||ids.len()>=64||!uniq.insert(id){return None}
            ids.push(id);
            match seen{"0"=>{},"1"=>{observed.insert(id);},_=>return None}
        }
        Some((ids,observed,approximate))
    }
    fn encode(&self)->String {
        let mut out=format!("{MAGIC}\n{}\n{}",self.key,self.approximate as u8);
        for id in &self.ids {out.push_str(&format!("\n{id}\t{}",self.observed.contains(id) as u8));}
        let hash=endinsy_pixel_souls::sha256::hex(out.as_bytes());
        format!("{out}\nSHA256\t{hash}")
    }

    /// The caller supplies only authoritative mapped destination IDs. The
    /// active list contains verified coherent gauges; done is canonical
    /// card-level completion (including only resolved DS1 alternatives).
    pub(super) fn sync(&mut self,data:&Path,key:Option<String>,allowed:&BTreeSet<u32>,active:&[u32],done:&[u32],last:u32){
        let Some(key)=key else{*self=Self::default();return;};
        let path=Self::path(data,&key);
        let fresh=self.key!=key;
        if fresh {
            *self=Self{key:key.clone(),..Self::default()};
            match fs::symlink_metadata(&path){
                Ok(meta) if meta.is_file()&&!meta.file_type().is_symlink()&&meta.len()<=CAP as u64=>{
                    match endinsy_pixel_souls::read_bounded_text(&path,CAP).ok().and_then(|v|Self::decode(&v,&key)){
                        Some((ids,seen,approximate))=>{self.ids=ids;self.observed=seen;self.approximate=approximate;},
                        None=>{self.protected=true;self.approximate=true;}
                    }
                },
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
                _=>{self.protected=true;self.approximate=true;}
            }
        }
        let before=(self.ids.clone(),self.observed.clone(),self.approximate);
        // Undone manually credited encounters vanish unless a real gauge had
        // revealed them. Finished or discovered encounters are never duplicated.
        self.observed.retain(|id|allowed.contains(id));
        self.ids.retain(|id|allowed.contains(id)&&(self.observed.contains(id)||done.contains(id)));
        let mut unknown_done:Vec<u32>=done.iter().copied().filter(|id|allowed.contains(id)&&!self.ids.contains(id)).collect();
        if unknown_done.len()>1{
            // Existing/imported or same-sample victories have no recoverable
            // precise timeline. Preserve deterministic order and report that.
            self.approximate=true;
            if let Some(i)=unknown_done.iter().position(|id|*id==last){let id=unknown_done.remove(i);unknown_done.push(id);}
        }
        // On a baseline, previous wins precede the currently loaded battle.
        // On a continuing run a known gauge ID is already in its original slot.
        for id in unknown_done{if !self.ids.contains(&id){self.ids.push(id)}}
        for &id in active{
            if !allowed.contains(&id){continue;}
            self.observed.insert(id);
            if !self.ids.contains(&id){self.ids.push(id);}
        }
        if before!=(self.ids.clone(),self.observed.clone(),self.approximate){self.dirty=true;}
        if self.dirty&&!self.protected&&self.retry.is_none_or(|t|Instant::now()>=t){
            match profiles::atomic_write(&path,self.encode().as_bytes()){
                Ok(())=>{self.dirty=false;self.retry=None;},
                Err(_)=>{self.retry=Some(Instant::now()+Duration::from_secs(10));}
            }
        }
    }
}

#[cfg(test)]mod tests{
    use super::*;
    fn root()->PathBuf {let p=std::env::temp_dir().join(format!("eps-wide-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&p).unwrap();p}
    fn ids(xs:&[u32])->BTreeSet<u32>{xs.iter().copied().collect()}
    #[test]fn history_restart_no_dup_and_undo(){
        let dir=root();let mut h=WideHistory::default();let allowed=ids(&[1,2,3]);let key=Some("1-abc".to_string());
        h.sync(&dir,key.clone(),&allowed,&[2],&[],0);assert_eq!(h.ids,[2]);
        h.sync(&dir,key.clone(),&allowed,&[1,2],&[],0);assert_eq!(h.ids,[2,1]);
        h.sync(&dir,key.clone(),&allowed,&[],&[1,3],3);assert_eq!(h.ids,[2,1,3]);
        let mut restored=WideHistory::default();restored.sync(&dir,key.clone(),&allowed,&[],&[1,3],3);assert_eq!(restored.ids,[2,1,3]);
        restored.sync(&dir,key,&allowed,&[],&[1],1);assert_eq!(restored.ids,[2,1]);
        restored.sync(&dir,Some("2-abc".into()),&allowed,&[],&[],0);assert!(restored.ids.is_empty());fs::remove_dir_all(dir).unwrap();
    }
    #[test]fn old_import_marks_approximate_and_scope_protects(){
        let dir=root();let mut h=WideHistory::default();let allowed=ids(&[1,2,3]);
        h.sync(&dir,Some("1-abc".into()),&allowed,&[999],&[3,1,2],1);assert_eq!(h.ids,[3,2,1]);assert!(h.approximate);
        let path=WideHistory::path(&dir,"2-def");fs::write(&path,b"broken").unwrap();
        h.sync(&dir,Some("2-def".into()),&allowed,&[3],&[2],2);
        assert_eq!(h.ids,[2,3]);assert_eq!(fs::read(path).unwrap(),b"broken");fs::remove_dir_all(dir).unwrap();
    }
}
