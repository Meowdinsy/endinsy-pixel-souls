//! Persistent, read-only game-process barrier across tracker restarts.
//! The marker is committed BEFORE changing layout; a failed profile write may
//! conservatively leave a restart requirement but cannot misattribute flags.
use super::{Game,profiles};
use endinsy_pixel_souls::sha256;
use std::{fs,io::{self,Read},path::Path};
const FILE:&str="layout-blocked.txt";
const CAP:u64=512;
#[derive(Clone,Debug,PartialEq,Eq)]
pub(super) struct Guard{pub pid:u32,pub creation:Option<u64>,pub fingerprint:String}
impl Guard{
 pub fn blocks(&self,pid:u32,creation:Option<u64>)->bool{
  self.pid==pid&&match(self.creation,creation){(Some(a),Some(b))=>a==b,_=>true}
 }
 fn valid(&self)->bool{self.pid>0&&self.creation.is_none_or(|x|x>0)&&self.fingerprint.len()==64&&self.fingerprint.bytes().all(|x|x.is_ascii_digit()||matches!(x,b'a'..=b'f'))}
 fn encode(&self,game:Game)->Result<String,String>{
  if !self.valid(){return Err("Invalid layout process guard".into())}
  let body=format!("EPS-LAYOUT-GUARD-1\n{}\n{}\n{}\n{}",game.key(),self.pid,self.creation.map(|x|x.to_string()).unwrap_or("-".into()),self.fingerprint);
  Ok(format!("{body}\n{}",sha256::hex(body.as_bytes())))
 }
 fn decode(game:Game,raw:&str)->Result<Self,String>{
  let (body,hash)=raw.rsplit_once('\n').ok_or("Malformed layout guard")?;
  if sha256::hex(body.as_bytes())!=hash{return Err("Layout guard checksum mismatch".into())}
  let fields:Vec<_>=body.split('\n').collect();if fields.len()!=5||fields[0]!="EPS-LAYOUT-GUARD-1"||fields[1]!=game.key(){return Err("Wrong layout guard version or game".into())}
  let guard=Self{pid:fields[2].parse().map_err(|_|"Invalid layout guard PID")?,creation:if fields[3]=="-"{None}else{Some(fields[3].parse().map_err(|_|"Invalid process creation time")?)},fingerprint:fields[4].to_owned()};
  if !guard.valid(){return Err("Invalid layout process guard".into())}Ok(guard)
 }
}
pub(super) fn read(data:&Path,game:Game)->Result<Option<Guard>,String>{
 let path=data.join(FILE);let m=match fs::symlink_metadata(&path){Ok(m)=>m,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
 if !m.is_file()||m.file_type().is_symlink()||m.len()>=CAP{return Err("Unsafe layout guard file".into())}
 let file=fs::File::open(path).map_err(|e|e.to_string())?;let m=file.metadata().map_err(|e|e.to_string())?;
 if !m.is_file()||m.len()>=CAP{return Err("Unsafe layout guard file".into())}
 let mut s=String::new();file.take(CAP).read_to_string(&mut s).map_err(|e|e.to_string())?;if s.len()as u64>=CAP{return Err("Oversized layout guard".into())}
 Guard::decode(game,&s).map(Some)
}
pub(super) fn write(data:&Path,game:Game,guard:&Guard)->Result<(),String>{profiles::atomic_write(&data.join(FILE),guard.encode(game)?.as_bytes()).map_err(|e|e.to_string())}
pub(super) fn clear(data:&Path)->Result<(),String>{match fs::remove_file(data.join(FILE)){Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())}}
