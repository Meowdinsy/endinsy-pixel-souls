//! SHA-256 per FIPS 180-4, standalone with no dependencies.
const K:[u32;64]=[
0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
fn compress(h:&mut [u32;8], block:&[u8;64]){
    let mut w=[0u32;64];
    for (i,c) in block.chunks_exact(4).enumerate(){w[i]=u32::from_be_bytes(c.try_into().unwrap());}
    for i in 16..64{
        let a=w[i-15];let s0=a.rotate_right(7)^a.rotate_right(18)^(a>>3);
        let b=w[i-2];let s1=b.rotate_right(17)^b.rotate_right(19)^(b>>10);
        w[i]=w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
    }
    let [mut a,mut b,mut c,mut d,mut e,mut f,mut g,mut hh]=*h;
    for i in 0..64{
        let s1=e.rotate_right(6)^e.rotate_right(11)^e.rotate_right(25);
        let ch=(e&f)^(!e&g);
        let t1=hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
        let s0=a.rotate_right(2)^a.rotate_right(13)^a.rotate_right(22);
        let maj=(a&b)^(a&c)^(b&c);
        let t2=s0.wrapping_add(maj);
        hh=g;g=f;f=e;e=d.wrapping_add(t1);d=c;c=b;b=a;a=t1.wrapping_add(t2);
    }
    for (x,y) in h.iter_mut().zip([a,b,c,d,e,f,g,hh]){*x=x.wrapping_add(y);}
}
pub fn digest(data:&[u8])->[u8;32]{
    let mut h=[0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut chunks=data.chunks_exact(64);
    for c in &mut chunks{compress(&mut h,c.try_into().unwrap());}
    let rem=chunks.remainder();let mut tail=[0u8;128];
    tail[..rem.len()].copy_from_slice(rem);tail[rem.len()]=0x80;
    let n=if rem.len()<56{64}else{128};tail[n-8..n].copy_from_slice(&((data.len() as u64).wrapping_mul(8)).to_be_bytes());
    for c in tail[..n].chunks_exact(64){compress(&mut h,c.try_into().unwrap());}
    let mut out=[0u8;32];for (i,x) in h.iter().enumerate(){out[i*4..i*4+4].copy_from_slice(&x.to_be_bytes());}out
}
pub fn hex(data:&[u8])->String{digest(data).iter().map(|x|format!("{x:02x}")).collect()}
/// Stream large executable files using a fixed 64 KiB buffer. No whole-file allocation.
pub fn digest_reader(mut reader:impl std::io::Read)->std::io::Result<[u8;32]>{
    let mut h=[0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut buf=vec![0u8;64*1024];let mut carry=0usize;let mut total=0u64;
    loop{
        let n=match reader.read(&mut buf[carry..]){Ok(n)=>n,Err(e) if e.kind()==std::io::ErrorKind::Interrupted=>continue,Err(e)=>return Err(e)};
        if n==0{break}
        total=total.wrapping_add(n as u64);
        let end=carry+n;let full=end/64*64;
        for c in buf[..full].chunks_exact(64){compress(&mut h,c.try_into().unwrap());}
        buf.copy_within(full..end,0);carry=end-full;
    }
    let mut tail=[0u8;128];tail[..carry].copy_from_slice(&buf[..carry]);tail[carry]=0x80;
    let n=if carry<56{64}else{128};tail[n-8..n].copy_from_slice(&total.wrapping_mul(8).to_be_bytes());
    for c in tail[..n].chunks_exact(64){compress(&mut h,c.try_into().unwrap());}
    let mut out=[0u8;32];for(i,x)in h.iter().enumerate(){out[i*4..i*4+4].copy_from_slice(&x.to_be_bytes());}
    Ok(out)
}
pub fn hex_reader(reader:impl std::io::Read)->std::io::Result<String>{Ok(digest_reader(reader)?.iter().map(|x|format!("{x:02x}")).collect())}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn streamed_digest_matches_slice_for_short_reads(){
  struct Short<'a>(&'a [u8]);impl std::io::Read for Short<'_>{fn read(&mut self,buf:&mut[u8])->std::io::Result<usize>{let n=buf.len().min(self.0.len()).min(13);buf[..n].copy_from_slice(&self.0[..n]);self.0=&self.0[n..];Ok(n)}}
  for n in [0,1,55,56,63,64,65,127,128,65535,65536,65537,200003]{
   let data=(0..n).map(|i|(i%251)as u8).collect::<Vec<_>>();
   assert_eq!(digest_reader(Short(&data)).unwrap(),digest(&data));
   assert_eq!(digest_reader(data.as_slice()).unwrap(),digest(&data));
  }
  assert_eq!(hex_reader(&b"abc"[..]).unwrap(),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
 }
 #[test]fn empty(){assert_eq!(hex(b""),"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");}
 #[test]fn abc(){assert_eq!(hex(b"abc"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");}
 #[test]fn two_blocks(){assert_eq!(hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");}
}
