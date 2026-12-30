//! Read-only DSR/DS3 character-slot observation. A slot is not a character generation.
//! An exact encrypted slot payload digest is a continuity witness, not an ID
//! inferred from character name, level, stats, or victory flags.
use std::{fs,io::{Read,Seek,SeekFrom},path::Path};
use endinsy_pixel_souls::sha256;

#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Binding {pub account:String,pub slot:u8,pub generation:u32,pub digest:String}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Observation{pub binding:Binding,pub cycle:u32,pub name:String,pub entries:Vec<String>}
impl Observation{pub fn valid(&self)->bool{self.binding.valid()&&matches!(self.entries.len(),11|12)&&self.entries.iter().all(|h|hex_hash(h))&&self.entries.get(self.binding.slot as usize)==Some(&self.binding.digest)} pub fn only_active_changed(&self,next:&Self)->bool{self.binding.same_slot(&next.binding)&&self.binding.generation==next.binding.generation&&matches!(self.entries.len(),11|12)&&self.entries.len()==next.entries.len()&&self.entries.iter().zip(&next.entries).enumerate().all(|(i,(a,b))|i==usize::from(self.binding.slot)||i>=10||a==b)}}
impl Binding{
 pub fn valid(&self)->bool{self.slot<10&&hex_hash(&self.account)&&hex_hash(&self.digest)}
 pub fn same_slot(&self,b:&Self)->bool{self.account==b.account&&self.slot==b.slot}
}
pub(crate) fn hex_hash(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())}

/// Strictly parse the installed DSR BND4 format. Read the header and only the
/// selected USER_DATA000..009 payload. USER_DATA010 is common metadata, not a character.
fn read_dsr_entries(path:&Path,slot:Option<u8>)->Option<Vec<String>>{
 if slot.is_some_and(|s|s>=10){return None;}
 let meta=fs::metadata(path).ok()?;if !meta.is_file()||meta.len()!=4_326_608{return None;}
 let mut f=fs::File::open(path).ok()?;let mut header=[0u8;0x2c0];f.read_exact(&mut header).ok()?;
 if &header[..4]!=b"BND4"||u32::from_le_bytes(header[12..16].try_into().ok()?)!=11||u64::from_le_bytes(header[16..24].try_into().ok()?)!=0x40||u64::from_le_bytes(header[32..40].try_into().ok()?)!=0x20{return None}
 let mut last=0x2c0usize;let mut records=Vec::new();
 for i in 0..11usize{
  let h=0x40+i*0x20;let n=usize::try_from(u64::from_le_bytes(header[h+8..h+16].try_into().ok()?)).ok()?;let offset=u32::from_le_bytes(header[h+16..h+20].try_into().ok()?)as usize;let name=u32::from_le_bytes(header[h+20..h+24].try_into().ok()?)as usize;
  if n!=0x60030||offset!=last||offset.checked_add(n)? as u64>meta.len(){return None;}
  let expected=format!("USER_DATA{i:03}").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();if header.get(name..name.checked_add(expected.len())?)?!=expected{return None;}
  if slot.is_none()||slot.map(usize::from)==Some(i){records.push((offset,n));}
  last=offset+n;
 }
 if last as u64!=meta.len(){return None;}
 let mut out=Vec::new();for(offset,n)in records{f.seek(SeekFrom::Start(offset as u64)).ok()?;let mut data=vec![0u8;n];f.read_exact(&mut data).ok()?;out.push(sha256::hex(&data));}
 let after=fs::metadata(path).ok()?;if after.len()!=meta.len()||after.modified().ok()?!=meta.modified().ok()?{return None}Some(out)
}
pub(crate) fn read_dsr_slot(path:&Path,slot:u8)->Option<String>{read_dsr_entries(path,Some(slot))?.pop()}
/// Without a proven active-account field, accept only the single canonical
/// installed save path. Multiple accounts, missing/redirected files, symlinks,
/// unexpected container or file changes all result in "unknown".
fn dsr_path()->Option<(std::path::PathBuf,String)>{
 let base=std::path::PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents").join("NBGI").join("DARK SOULS REMASTERED");
 let mut paths=Vec::new();
 for e in fs::read_dir(&base).ok()?{
  let e=e.ok()?;let ty=e.file_type().ok()?;
  if !ty.is_dir()||ty.is_symlink(){continue;}let account=e.file_name();let a=account.to_str()?;if a.is_empty()||!a.bytes().all(|b|b.is_ascii_digit()){continue}
  let path=e.path().join("DRAKS0005.sl2");if let Ok(m)=fs::symlink_metadata(&path){if !m.is_file()||m.file_type().is_symlink(){return None;}paths.push(path);}
 }
 if paths.len()!=1{return None}
 let path=paths.pop()?;let canonical=fs::canonicalize(&path).ok()?;let name=canonical.to_str()?.to_lowercase();let account=sha256::hex(format!("endinsy-dsr-save-account-v1\n{name}").as_bytes());
 Some((canonical,account))
}

/// Normally hash only the current saved slot. On first stable observation, a
/// changed active digest or an exit boundary, hash the complete set of 11
/// entries; this detects unrelated save modifications without continuously
/// reading every slot during gameplay.
pub(crate) fn dsr_observation(slot:u8,generation:u32,cycle:u32,name:String,prior:Option<&Observation>,full:bool)->Option<Observation>{
 let(path,account)=dsr_path()?;let digest=read_dsr_slot(&path,slot)?;
 let entries=if !full&&prior.is_some_and(|o|o.binding.account==account&&o.binding.slot==slot&&o.binding.generation==generation&&o.binding.digest==digest&&o.entries.len()==11){prior?.entries.clone()}else{let entries=read_dsr_entries(&path,None)?;if entries.get(usize::from(slot))?!=&digest{return None;}entries};
 Some(Observation{binding:Binding{account,slot,generation,digest},cycle,name,entries})
}

/// Exact DS3 BND4 metadata verified on the installed save (12 named entries).
/// Only hash encrypted slot payloads; do not decrypt or inspect game contents.
/// Common entries 010/011 are metadata, never character identity.
fn read_ds3_entries(path:&Path,slot:Option<u8>)->Option<Vec<String>>{
 if slot.is_some_and(|s|s>=10){return None}
 let meta=fs::symlink_metadata(path).ok()?;if !meta.is_file()||meta.file_type().is_symlink()||meta.len()!=9_307_472{return None}
 let mut f=fs::File::open(path).ok()?;let mut header=[0u8;0x300];f.read_exact(&mut header).ok()?;
 if &header[..4]!=b"BND4"||u32::from_le_bytes(header[12..16].try_into().ok()?)!=12||u64::from_le_bytes(header[16..24].try_into().ok()?)!=0x40||u64::from_le_bytes(header[32..40].try_into().ok()?)!=0x20||u64::from_le_bytes(header[40..48].try_into().ok()?)!=0x300{return None}
 let mut last=0x300usize;let mut records=Vec::new();
 for i in 0..12usize{
  let h=0x40+i*0x20;let n=usize::try_from(u64::from_le_bytes(header[h+8..h+16].try_into().ok()?)).ok()?;let offset=u32::from_le_bytes(header[h+16..h+20].try_into().ok()?)as usize;let name=u32::from_le_bytes(header[h+20..h+24].try_into().ok()?)as usize;
  let expected_n=if i<10{0xc0030}else if i==10{0x60030}else{0x100040};
  if n!=expected_n||offset!=last||name!=0x1c0+i*26||offset.checked_add(n)? as u64>meta.len(){return None}
  let expected=format!("USER_DATA{i:03}").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();if header.get(name..name.checked_add(expected.len())?)?!=expected{return None}
  if slot.is_none()||slot.map(usize::from)==Some(i){records.push((offset,n));}last=offset+n;
 }
 if last as u64!=meta.len(){return None}
 let mut out=Vec::new();for(offset,n)in records{f.seek(SeekFrom::Start(offset as u64)).ok()?;let mut bytes=vec![0u8;n];f.read_exact(&mut bytes).ok()?;out.push(sha256::hex(&bytes));}
 let after=fs::symlink_metadata(path).ok()?;if !after.is_file()||after.file_type().is_symlink()||after.len()!=meta.len()||after.modified().ok()?!=meta.modified().ok()?{return None}Some(out)
}
fn ds3_path()->Option<(std::path::PathBuf,String)>{
 let base=std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("DarkSoulsIII");
 let root=fs::symlink_metadata(&base).ok()?;if !root.is_dir()||root.file_type().is_symlink(){return None}
 let mut paths=Vec::new();
 for e in fs::read_dir(&base).ok()?{let e=e.ok()?;let name=e.file_name();let n=name.to_str()?;if n.is_empty()||n.len()>64||!n.bytes().all(|b|b.is_ascii_hexdigit()){continue}
  let ty=e.file_type().ok()?;if ty.is_symlink(){return None}if !ty.is_dir(){continue}
  let path=e.path().join("DS30000.sl2");match fs::symlink_metadata(&path){Ok(m)=>{if !m.is_file()||m.file_type().is_symlink(){return None}paths.push(path)},Err(e)if e.kind()==std::io::ErrorKind::NotFound=>{},Err(_)=>return None}
 }
 if paths.len()!=1{return None}
 let path=fs::canonicalize(paths.pop()?).ok()?;let name=path.to_str()?.to_lowercase();let account=sha256::hex(format!("endinsy-ds3-save-account-v1\n{name}").as_bytes());Some((path,account))
}
pub(crate) fn ds3_observation(slot:u8,generation:u32,cycle:u32,name:String,prior:Option<&Observation>,full:bool)->Option<Observation>{
 let(path,account)=ds3_path()?;let digest=read_ds3_entries(&path,Some(slot))?.pop()?;
 let entries=if !full&&prior.is_some_and(|o|o.binding.account==account&&o.binding.slot==slot&&o.binding.generation==generation&&o.binding.digest==digest&&o.entries.len()==12){prior?.entries.clone()}else{let entries=read_ds3_entries(&path,None)?;if entries.get(usize::from(slot))?!=&digest{return None}entries};
 Some(Observation{binding:Binding{account,slot,generation,digest},cycle,name,entries})
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn strict_bnd_slots_and_digest_distinguish_entry_recreation(){
  let d=std::env::temp_dir().join(format!("endinsy-bnd-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();let p=d.join("save.sl2");let mut b=vec![0u8;4_326_608];
  b[..4].copy_from_slice(b"BND4");b[12..16].copy_from_slice(&11u32.to_le_bytes());b[16..24].copy_from_slice(&0x40u64.to_le_bytes());b[32..40].copy_from_slice(&0x20u64.to_le_bytes());
  for i in 0..11{let h=0x40+i*32;let o=0x2c0+i*0x60030;let n=0x1a0+i*26;b[h+8..h+16].copy_from_slice(&0x60030u64.to_le_bytes());b[h+16..h+20].copy_from_slice(&(o as u32).to_le_bytes());b[h+20..h+24].copy_from_slice(&(n as u32).to_le_bytes());let name=format!("USER_DATA{i:03}").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();b[n..n+name.len()].copy_from_slice(&name);b[o]=i as u8;}
  fs::write(&p,&b).unwrap();let h=read_dsr_slot(&p,2).unwrap();assert_ne!(read_dsr_slot(&p,3).unwrap(),h);assert!(read_dsr_slot(&p,10).is_none());b[0x2c0+2*0x60030+8]=99;fs::write(&p,&b).unwrap();assert_ne!(read_dsr_slot(&p,2).unwrap(),h);b[0x40+16]=0;fs::write(&p,&b).unwrap();assert!(read_dsr_slot(&p,2).is_none());fs::remove_dir_all(d).unwrap();
 }
 #[test]fn ds3_verified_bnd_table_and_slot_digest_are_strict(){
  let d=std::env::temp_dir().join(format!("eps-ds3-bnd-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&d).unwrap();
  let p=d.join("DS30000.sl2");let mut b=vec![0u8;9_307_472];b[..4].copy_from_slice(b"BND4");b[12..16].copy_from_slice(&12u32.to_le_bytes());b[16..24].copy_from_slice(&0x40u64.to_le_bytes());b[32..40].copy_from_slice(&0x20u64.to_le_bytes());b[40..48].copy_from_slice(&0x300u64.to_le_bytes());
  let mut off=0x300usize;for i in 0..12usize{let h=0x40+i*32;let n=if i<10{0xc0030usize}else if i==10{0x60030}else{0x100040};let name_off=0x1c0+i*26;b[h+8..h+16].copy_from_slice(&(n as u64).to_le_bytes());b[h+16..h+20].copy_from_slice(&(off as u32).to_le_bytes());b[h+20..h+24].copy_from_slice(&(name_off as u32).to_le_bytes());let name=format!("USER_DATA{i:03}").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();b[name_off..name_off+name.len()].copy_from_slice(&name);b[off]=i as u8;off+=n;}
  assert_eq!(off,b.len());fs::write(&p,&b).unwrap();let entries=read_ds3_entries(&p,None).unwrap();assert_eq!(entries.len(),12);assert_ne!(entries[0],entries[2]);assert_eq!(read_ds3_entries(&p,Some(2)).unwrap(),vec![entries[2].clone()]);assert!(read_ds3_entries(&p,Some(10)).is_none());
  b[0x300+2*0xc0030+8]=99;fs::write(&p,&b).unwrap();let next=read_ds3_entries(&p,None).unwrap();assert_ne!(entries[2],next[2]);assert_eq!(entries[0],next[0]);assert_eq!(entries[11],next[11]);
  b[0x40+17]=0;fs::write(&p,&b).unwrap();assert!(read_ds3_entries(&p,Some(2)).is_none());fs::remove_dir_all(d).unwrap();
 }

}
