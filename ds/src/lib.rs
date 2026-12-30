pub mod diff;
pub mod engine;
pub mod flags;
pub mod sha256;

pub mod placements;

pub mod gauge;

pub mod ds3;

pub mod ds3_events;

/// Refuse invalid or oversized local files, including growth after metadata.
/// A single open handle is checked again; reading is capped at cap+1 bytes.
pub fn read_bounded(path:&std::path::Path,cap:usize)->std::io::Result<Vec<u8>>{
 use std::{fs,io::Read};
 let invalid=||std::io::Error::new(std::io::ErrorKind::InvalidData,"Oversized or invalid local data file; original protected");
 let pre=fs::metadata(path)?;if !pre.is_file()||pre.len()>cap as u64{return Err(invalid())}
 let f=fs::File::open(path)?;let m=f.metadata()?;if !m.is_file()||m.len()>cap as u64{return Err(invalid())}
 let mut b=Vec::with_capacity((m.len() as usize).saturating_add(1));f.take(cap as u64+1).read_to_end(&mut b)?;
 if b.len()>cap{return Err(invalid())}Ok(b)
}
pub fn read_bounded_text(path:&std::path::Path,cap:usize)->std::io::Result<String>{
 String::from_utf8(read_bounded(path,cap)?).map_err(|e|std::io::Error::new(std::io::ErrorKind::InvalidData,e))
}
