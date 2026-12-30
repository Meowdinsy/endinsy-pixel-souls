#[cfg(any(windows,test))]mod run_timer;
mod death_counter;
mod er;
mod sha256;
mod live_flags;
mod event_map;
mod live_map;
mod live_state;
#[cfg(any(windows,test))]mod live_profiles;
#[cfg(any(windows,test))]mod live_identity;
#[cfg(any(windows,test))]mod live_source;
#[cfg(windows)]mod live_windows;
#[cfg(windows)]mod live_server;
use er::{Arena,Portrait,Run,Binding,Event,Change};
use std::{fs,io::{Read,Write},net::{TcpListener,TcpStream},path::{Path,PathBuf},time::{Duration,SystemTime,UNIX_EPOCH}};
const HOST:&str="127.0.0.1:17848";
const ROSTER:[(&str,&str,&str);26]=[
 ("godrick","Godrick","O02"),("rennala","Rennala","O04"),("radahn","Starscourge Radahn","O05"),("rykard","Rykard","I05"),
 ("morgott","Morgott","O07"),("fire-giant","Fire Giant","O08"),("maliketh","Maliketh","O09"),("godfrey","Godfrey / Hoarah Loux","O10"),
 ("malenia","Malenia","O11"),("elden-beast","Radagon / Elden Beast","O13"),("mohg","Mohg","A11"),("fortissax","Fortissax","A09"),
 ("astel","Astel","A10"),("regal-ancestor","Regal Ancestor Spirit","A13"),("placidusax","Placidusax","A14"),
 ("dancing-lion","Divine Beast Dancing Lion","O14"),("rellana","Rellana","G07"),("putrescent","Putrescent Knight","H05"),("gaius","Commander Gaius","H11"),
 ("scadutree","Scadutree Avatar","H12"),("messmer","Messmer","O15"),("romina","Romina","H03"),("metyr","Metyr","G13"),("midra","Midra","H14"),
 ("consort","Promised Consort Radahn","I10"),("bayle","Bayle","H10")];
fn uid()->String{format!("demo-{}-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(),std::process::id())}
fn demo()->Run {
 let mut arenas=Vec::new();
 for (i,(id,name,_)) in ROSTER.iter().enumerate(){
  let (_,replacement,code)=ROSTER[(i+7)%ROSTER.len()];
  let portrait=if i==0{Portrait{code:"D04".into(),name:"Stonedigger Troll".into()}}else if i==1||i==2{Portrait{code:"G07".into(),name:"Rellana".into()}}else{Portrait{code:code.into(),name:replacement.into()}};
  arenas.push(Arena{id:id.to_string(),location:name.to_string(),phases:vec![portrait]});
 }
 let raw=arenas.iter().map(|a|format!("{}:{}",a.id,a.phases[0].code)).collect::<Vec<_>>().join("\n");
 let binding=Binding{character:"synthetic-demo".into(),cycle:0,overall:"demo".into(),enemy:"demo".into(),preset:"manual-demo".into(),layout:er::layout_digest(raw.as_bytes())};
 Run::new(binding,uid(),arenas).expect("valid demo")
}
pub(crate) fn safe_atomic_write(path:&Path,data:&[u8])->std::io::Result<()>{
 let parent=path.parent().ok_or_else(||std::io::Error::new(std::io::ErrorKind::InvalidInput,"missing parent"))?;fs::create_dir_all(parent)?;
 let temp=path.with_extension("tmp");
 // Never follow a pre-existing link or hard link when creating a write target.
 // A stale regular file can be safely unlinked; interrupted writes recover next time.
 match fs::symlink_metadata(&temp){Ok(m) if m.is_file()&&!m.file_type().is_symlink()=>fs::remove_file(&temp)?,Ok(_)=>return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists,"Unsafe temporary file")),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
 {let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;f.write_all(data)?;f.sync_all()?;}fs::rename(temp,path)
}
fn save(path:&Path,run:&Run)->std::io::Result<()>{safe_atomic_write(path,run.serialize().as_bytes())}
// Reject malformed/oversized assets before allocation; cap reads even if a file grows.
fn read_asset(path:&Path,cap:usize)->std::io::Result<Vec<u8>>{
 let m=fs::symlink_metadata(path)?;
 if !m.is_file()||m.file_type().is_symlink()||m.len()==0||m.len()>=cap as u64{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}
 let f=fs::File::open(path)?;let m=f.metadata()?;
 if !m.is_file()||m.len()==0||m.len()>=cap as u64{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}
 let mut bytes=Vec::with_capacity(m.len() as usize);f.take(cap as u64).read_to_end(&mut bytes)?;
 if bytes.is_empty()||bytes.len()>=cap{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Invalid or oversized asset"))}Ok(bytes)
}
// Bound the entire response, not each individual write. TCP may accept only
// part of a response, so a per-write timeout alone can stall the state loop.
fn response_write(s:&mut TcpStream,mut bytes:&[u8],deadline:std::time::Instant)->std::io::Result<()>{
 while !bytes.is_empty(){
  let remaining=deadline.checked_duration_since(std::time::Instant::now()).filter(|d|!d.is_zero()).ok_or_else(||std::io::Error::new(std::io::ErrorKind::TimedOut,"Response deadline"))?;
  s.set_write_timeout(Some(remaining.max(Duration::from_millis(1))))?;
  match s.write(bytes){
   Ok(0)=>return Err(std::io::Error::new(std::io::ErrorKind::WriteZero,"Connection closed")),
   Ok(n)=>bytes=&bytes[n..],
   Err(e) if e.kind()==std::io::ErrorKind::Interrupted=>continue,
   Err(e)=>return Err(e),
  }
 }Ok(())
}
fn response(s:&mut TcpStream,status:&str,mime:&str,data:&[u8])->std::io::Result<()>{
 response_with_ancestors(s,status,mime,data,"'none'")
}
fn response_dashboard(s:&mut TcpStream,status:&str,mime:&str,data:&[u8])->std::io::Result<()>{
 response_with_ancestors(s,status,mime,data,"http://127.0.0.1:17847")
}
fn response_with_ancestors(s:&mut TcpStream,status:&str,mime:&str,data:&[u8],ancestors:&str)->std::io::Result<()>{
 let cache=if mime=="image/png"&&status=="200 OK"{"private, max-age=86400"}else{"no-store"};
 let deadline=std::time::Instant::now()+Duration::from_secs(2);let head=format!("HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: {cache}\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self'; style-src 'self'; script-src 'self'; connect-src 'self'; object-src 'none'; frame-ancestors {ancestors}\r\nConnection: close\r\n\r\n",data.len());
 response_write(s,head.as_bytes(),deadline)?;response_write(s,data,deadline)
}
fn deadline_read(s:&mut TcpStream,b:&mut [u8],deadline:std::time::Instant)->Result<usize,String>{
 let left=deadline.checked_duration_since(std::time::Instant::now()).filter(|d|!d.is_zero()).ok_or("Request deadline")?;
 s.set_read_timeout(Some(left)) .map_err(|e|e.to_string())?;
 s.read(b).map_err(|e|e.to_string())
}
fn get_req(s:&mut TcpStream)->Result<(String,String,Vec<(String,String)>,String),String>{
 // The live listener is nonblocking so its accept loop can observe shutdown.
 // Winsock can inherit that mode on accepted streams; timeouts do not wait
 // on a nonblocking socket and an ordinary delayed browser GET then fails.
 s.set_nonblocking(false).map_err(|e|e.to_string())?;
 // A serial local HTTP listener must bound the entire request, not refresh
 // the budget for every fragment of a partial header/body.
 let request_budget=Duration::from_millis(700);
 s.set_read_timeout(Some(request_budget)).map_err(|e|e.to_string())?;
 s.set_write_timeout(Some(Duration::from_secs(2))).map_err(|e|e.to_string())?;
 let deadline=std::time::Instant::now()+request_budget;let mut buf=Vec::new();let mut temp=[0;1024];
 let header_end=loop{
  if buf.len()>16384{return Err("header too large".into())}
  let n=deadline_read(s,&mut temp,deadline)?;if n==0{return Err("empty request".into())}buf.extend_from_slice(&temp[..n]);
  if let Some(i)=buf.windows(4).position(|w|w==b"\r\n\r\n"){if i+4>16384{return Err("header too large".into())}break i+4}
 };
 let head=std::str::from_utf8(&buf[..header_end]).map_err(|_|"invalid header")?;
 let mut lines=head.split("\r\n");let mut first=lines.next().unwrap_or("").split_whitespace();
 let method=first.next().unwrap_or("").to_owned();let uri=first.next().unwrap_or("").to_owned();
 if !uri.starts_with('/')||uri.len()>1024||!matches!(first.next(),Some("HTTP/1.1"|"HTTP/1.0"))||first.next().is_some(){return Err("invalid request line".into())}
 let mut headers:Vec<(String,String)>=Vec::new();
 for line in lines.filter(|x|!x.is_empty()){
  let (k,v)=line.split_once(':').ok_or("bad header")?;
  if k.is_empty()||!k.bytes().all(|c|c.is_ascii_alphanumeric()||b"!#$%&'*+-.^_`|~".contains(&c)){return Err("bad header name".into())}
  let k=k.to_ascii_lowercase();
  if headers.iter().any(|(old,_)|old==&k){return Err("duplicate header".into())}
  headers.push((k,v.trim().to_owned()));
 }
 let value=|k:&str|headers.iter().find(|(h,_)|h==k).map(|(_,v)|v.as_str());
 if value("host")!=Some(HOST)||value("transfer-encoding").is_some(){return Err("invalid host or encoding".into())}
 let len=value("content-length").unwrap_or("0").parse::<usize>().map_err(|_|"invalid length")?;
 let body_cap=if method=="POST"&&uri=="/live/timer-goals"{4096}else{1024};
 if len>body_cap||(method!="POST"&&len!=0){return Err("invalid body length".into())}
 while buf.len()<header_end+len {let n=deadline_read(s,&mut temp,deadline)?;if n==0{return Err("truncated body".into())}buf.extend_from_slice(&temp[..n]);}
 let body=std::str::from_utf8(&buf[header_end..header_end+len]).map_err(|_|"invalid body")?.to_owned();
 Ok((method,uri,headers,body))
}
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
fn serve(root:PathBuf)->Result<(),String>{
 let path=root.join("er-data").join("demo-run.txt");
 let mut run=demo();
 if path.exists(){run.restore(&read_bounded_text(&path,512*1024).map_err(|e|e.to_string())?)?;}
 let listener=TcpListener::bind(HOST).map_err(|e|e.to_string())?;
 println!("Elden Ring prototype DEMO ONLY: http://{HOST}/");
 for socket in listener.incoming(){
  let Ok(mut s)=socket else{continue};
  let Ok((method,uri,headers,body))=get_req(&mut s)else{let _=response(&mut s,"400 Bad Request","text/plain",b"Invalid request");continue};
  if headers.iter().any(|(k,v)|k=="sec-fetch-site"&&v.eq_ignore_ascii_case("cross-site"))&&!(method=="GET"&&matches!(uri.split('?').next().unwrap_or(""),"/"|"/obs")&&headers.iter().any(|(k,v)|k=="sec-fetch-mode"&&v=="navigate")&&headers.iter().any(|(k,v)|k=="sec-fetch-dest"&&v=="document")){let _=response(&mut s,"403 Forbidden","text/plain",b"Cross-site browser request");continue;}
  let req=uri.split('?').next().unwrap_or("");
  let result=if method=="GET"{
   match req{
    "/"|"/obs"=>response(&mut s,"200 OK","text/html; charset=utf-8",include_bytes!("../web/er.html")),
    "/er.css"=>response(&mut s,"200 OK","text/css",include_bytes!("../web/er.css")),
    "/er.js"=>response(&mut s,"200 OK","application/javascript",include_bytes!("../web/er.js")),
    "/state"=>response(&mut s,"200 OK","application/json",run.snapshot().as_bytes()),
    "/locations"=>{
     let data=ROSTER.iter().map(|(id,name,_)|format!("{{\"id\":{},\"location\":{}}}",er::json(id),er::json(name))).collect::<Vec<_>>().join(",");
     response(&mut s,"200 OK","application/json",format!("[{data}]").as_bytes())
    }
    _=>{
     if let Some(code)=req.strip_prefix("/art/").and_then(|x|x.strip_suffix(".png")).filter(|x|er::valid_portrait(x)){
      match read_asset(&root.join("portraits-er").join(format!("{code}.png")),4*1024*1024){Ok(data)=>response(&mut s,"200 OK","image/png",&data),_=>response(&mut s,"404 Not Found","text/plain",b"No portrait")}
     }else{response(&mut s,"404 Not Found","text/plain",b"Not found")}
    }
   }
  }else if method=="POST"{
   let header=|k:&str|headers.iter().find(|(h,_)|h==k).map(|(_,v)|v.as_str());
   if header("origin")!=Some("http://127.0.0.1:17848")||header("x-endinsy-local")!=Some("1"){
    response(&mut s,"403 Forbidden","text/plain",b"Local client only")
   }else{
    let mut next=run.clone();let scope=next.binding.clone();
    let change=match req{
     "/demo/enter"=>next.observe(&scope,Event::Enter(body.clone())),
     "/demo/leave"=>next.observe(&scope,Event::Leave),
     "/demo/death"=>next.observe(&scope,Event::Death),
     "/demo/win"=>if let Some(id)=next.active.clone(){next.confirm(id)}else{Change::Ignored},
     "/demo/new"=>{next=demo();Change::Changed},
     "/demo/disconnect"=>next.observe(&scope,Event::Disconnect),
     _=>Change::Ignored
    };
    if change==Change::Ignored{response(&mut s,"409 Conflict","text/plain",b"No valid change")}
    else if let Err(e)=save(&path,&next){eprintln!("Save failed: {e}");response(&mut s,"500 Internal Server Error","text/plain",b"Save failed; progress unchanged")}
    else{run=next;response(&mut s,"200 OK","application/json",run.snapshot().as_bytes())}
   }
  }else{response(&mut s,"405 Method Not Allowed","text/plain",b"GET or POST")};
  if let Err(e)=result{eprintln!("HTTP: {e}")}
 }
 Ok(())
}
#[cfg(any(windows,test))]
fn startup_log(preferred:Option<&str>,capture:impl FnOnce()->Result<PathBuf,String>)->Result<Option<PathBuf>,String>{
 match preferred.map(str::trim){
  Some("vanilla")=>Ok(None),
  Some("random")=>capture().map(Some).map_err(|e|format!("Режим рандомайзера: спойлер-лог или файлы событий недоступны. Создайте/дождитесь записи сида и перезапустите трекер. Прогресс и режим не изменены. Причина: {e}")),
  // A new installation, with no explicit choice, keeps auto detection.
  None=>Ok(capture().ok()),
  Some(_)=>Err("Повреждён файл выбранного режима source-mode.txt. Сохраните резервную копию и укажите vanilla или random; прогресс не изменён.".into()),
 }
}
#[cfg(test)]
mod startup_tests{
 use super::*;
 #[test]fn timer_goal_body_cap_is_endpoint_specific(){
  use std::{net::{TcpListener,TcpStream},io::Write,thread};
  fn req(path:&str,body:&str)->Result<String,String>{
   let listener=TcpListener::bind("127.0.0.1:0").unwrap();
   let addr=listener.local_addr().unwrap();let packet=format!("POST {path} HTTP/1.1\r\nHost: {HOST}\r\nContent-Length: {}\r\n\r\n{body}",body.len());
   let worker=thread::spawn(move||{let mut s=TcpStream::connect(addr).unwrap();let _=s.write_all(packet.as_bytes());});
   let(mut socket,_)=listener.accept().unwrap();let result=get_req(&mut socket).map(|(_,_,_,body)|body);worker.join().unwrap();result
  }
  let body="a".repeat(2400);assert_eq!(req("/live/timer-goals",&body).unwrap(),body);
  assert!(req("/live/timer-goals",&"a".repeat(4097)).is_err());
  assert!(req("/live/timer-goals?anything",&body).is_err());
  assert!(req("/live/mark",&body).is_err());
 }
 #[test]fn accepted_nonblocking_socket_waits_for_delayed_fragmented_get(){
  use std::{net::{TcpListener,TcpStream},io::Write,thread};
  for delay_ms in [30u64,100]{
   let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
   let worker=thread::spawn(move||{let mut s=TcpStream::connect(addr).unwrap();thread::sleep(Duration::from_millis(delay_ms));s.write_all(b"GET /state HTTP/1.1\r\n").unwrap();thread::sleep(Duration::from_millis(30));s.write_all(format!("Host: {HOST}\r\n\r\n").as_bytes()).unwrap();});
   let(mut socket,_)=listener.accept().unwrap();
   // Reproduce the socket mode inherited on Windows, even on Linux.
   socket.set_nonblocking(true).unwrap();let result=get_req(&mut socket);
   worker.join().unwrap();let (method,uri,_,body)=result.unwrap();
   assert_eq!((method.as_str(),uri.as_str(),body.as_str()),("GET","/state",""));
  }
 }
 #[test]fn partial_header_cannot_extend_total_request_budget(){
  use std::{net::{TcpListener,TcpStream},io::Write,thread,time::Instant};
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
  let worker=thread::spawn(move||{let mut s=TcpStream::connect(addr).unwrap();let _=s.write_all(b"GET /state HTTP/1.1\r\n");thread::sleep(Duration::from_millis(400));let _=s.write_all(b"Host: ");thread::sleep(Duration::from_millis(450));let _=s.write_all(format!("{HOST}\r\n\r\n").as_bytes());});
  let(mut socket,_)=listener.accept().unwrap();socket.set_nonblocking(true).unwrap();
  let start=Instant::now();let result=get_req(&mut socket);let elapsed=start.elapsed();worker.join().unwrap();
  assert!(result.is_err(),"fragmented request exceeded absolute deadline");
  assert!(elapsed>=Duration::from_millis(500)&&elapsed<Duration::from_millis(1600),"unexpected elapsed {elapsed:?}");
 }
 #[test]fn malformed_mode_never_autoselects(){
  assert!(startup_log(Some("rnadom"),||panic!("malformed mode cannot probe randomizer")).is_err());
  assert!(startup_log(Some(""),||panic!("empty existing mode cannot probe randomizer")).is_err());
 }
 #[test]fn explicit_random_no_silent_fallback(){
  assert!(startup_log(Some("random"),||Err("missing log".into())).unwrap_err().contains("missing log"));
  assert_eq!(startup_log(Some("random"),||Ok(PathBuf::from("spoiler.txt"))).unwrap(),Some(PathBuf::from("spoiler.txt")));
  assert_eq!(startup_log(Some("vanilla"),||panic!("vanilla must not probe randomizer")).unwrap(),None);
  assert_eq!(startup_log(None,||Err("missing log".into())).unwrap(),None);
 }
}
fn main(){
 let args:Vec<_>=std::env::args().skip(1).collect();
 match args.first().map(String::as_str){
  #[cfg(windows)]
  Some("live-flags") if args.len()>=4=>{
   let result=(||->Result<(),String>{let pid=args[1].parse::<u32>().map_err(|_|"invalid PID")?;let base=u64::from_str_radix(args[2].trim_start_matches("0x"),16).map_err(|_|"invalid base")?;let ids=args[3..].iter().map(|x|x.parse::<u32>().map_err(|_|"invalid flag".to_owned())).collect::<Result<Vec<_>,_>>()?;live_flags::diagnostic(pid,base,&ids)})();
   if let Err(e)=result{eprintln!("{e}");std::process::exit(2)}
  },
  #[cfg(windows)]
  Some("identity-check") if args.len()==1=>{
   let result=(||->Result<(),String>{let g=live_windows::Game::connect()?.ok_or("Offline game not running")?;
    let id=g.character_identity().ok_or("No coherent in-world character")?;
    let save=live_identity::read_current_save()?;live_identity::verify_slot(&save,id.slot)?;
    if !g.allowed()||g.character_identity()!=Some(id){return Err("Character changed during check".into())}
    println!("PID {} slot={} journey={} save account unique",g.pid,id.slot+1,id.cycle);Ok(())
   })();if let Err(e)=result{eprintln!("{e}");std::process::exit(2)}
  },
  Some("map-export") if args.len()==4=>{
   match live_map::load(Path::new(&args[1]),Path::new(&args[2])).and_then(|l|std::fs::write(&args[3],live_map::export_static(&l)).map_err(|e|e.to_string())){Ok(())=>println!("Derived map exported"),Err(e)=>{eprintln!("{e}");std::process::exit(2)}}
  },
  Some("map-check") if args.len()==3=>{
   match live_map::load(Path::new(&args[1]),Path::new(&args[2])){Ok(l)=>println!("Seed {} placements={} arenas={} main={} gauges={} mapped={} flags={} maps={}",l.seed,l.places.len(),l.groups.len(),l.main_count(),l.gauge.len(),l.map_gauge.len(),l.groups.values().filter(|x|x.flag.is_some()).count(),l.events),Err(e)=>{eprintln!("{e}");std::process::exit(2)}}
  },
  #[cfg(windows)]
  Some("unified") if args.len()==3=>{
   let root=std::env::current_exe().ok().and_then(|x|x.parent().map(Path::to_path_buf)).expect("exe directory");
   let randomizer=PathBuf::from(&args[1]);let events=randomizer.join("event");let logs=randomizer.join("spoiler_logs");
   let preferred=match read_bounded_text(&root.join("er-data").join("source-mode.txt"),64){
    Ok(s)=>Some(s),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
    Err(e)=>{eprintln!("Не удалось прочитать выбранный режим. Прогресс и режим не изменены: {e}");std::process::exit(3)}
   };
   let log=match startup_log(preferred.as_deref(),||live_source::Source::capture(&logs,&events).map(|s|s.log)){
    Ok(log)=>log,
    Err(e)=>{eprintln!("{e}");std::process::exit(3)}
   };
   if let Err(e)=live_server::serve(root,log,events,args[2].clone(),None){eprintln!("{e}");std::process::exit(2)}
  },
  #[cfg(windows)]
  Some("live") if args.len()==4||args.len()==5=>{
   let root=std::env::current_exe().ok().and_then(|x|x.parent().map(Path::to_path_buf)).expect("exe directory");
   let confirmed=args.get(4).and_then(|x|x.parse::<u32>().ok());
   if let Err(e)=live_server::serve(root,Some(PathBuf::from(&args[1])),PathBuf::from(&args[2]),args[3].clone(),confirmed){eprintln!("{e}");std::process::exit(2)}
  },
  Some("parse-log") if args.len()==2=>{
   let result=(||->Result<(),String>{let p=Path::new(&args[1]);if fs::metadata(p).map_err(|e|e.to_string())?.len()>16*1024*1024{return Err("oversized log".into())}
    let raw=read_bounded(p,16*1024*1024).map_err(|e|e.to_string())?;println!("Layout SHA256: {}",er::layout_digest(&raw));
    let s=std::str::from_utf8(&raw).map_err(|_|"invalid UTF-8")?;
    let c=er::candidates(s)?;println!("{} candidate placements; no confirmed arena flags",c.len());Ok(())})();
   if let Err(e)=result{eprintln!("{e}");std::process::exit(2)}
  },
  Some("demo")=>{let root=std::env::current_exe().ok().and_then(|x|x.parent().map(Path::to_path_buf)).expect("exe directory");
   if let Err(e)=serve(root){eprintln!("{e}");std::process::exit(1)}},
  _=>println!("Endinsy Elden Ring prototype: demo | parse-log <path> | map-check <log> <event-dir> | live <log> <events> <profile>")
 }
}



#[cfg(test)]mod security_bounded_file_regression{
 use super::*;
 fn root(label:&str)->PathBuf{let p=std::env::temp_dir().join(format!("eps-er-security-bounds-{label}-{}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
 #[test]fn source_mode_size_cap_fails_closed_and_preserves_original(){let p=root("mode");let f=p.join("source-mode.txt");fs::write(&f,"vanilla").unwrap();assert_eq!(read_bounded_text(&f,64).unwrap(),"vanilla");fs::File::create(&f).unwrap().set_len(65).unwrap();assert_eq!(read_bounded_text(&f,64).unwrap_err().kind(),std::io::ErrorKind::InvalidData);assert_eq!(fs::metadata(&f).unwrap().len(),65);fs::remove_dir_all(p).unwrap();}
 #[test]fn demo_oversized_progress_aborts_before_binding_socket(){let p=root("demo");let q=p.join("er-data");fs::create_dir_all(&q).unwrap();let f=q.join("demo-run.txt");fs::File::create(&f).unwrap().set_len(512*1024+1).unwrap();assert!(serve(p.clone()).is_err());assert_eq!(fs::metadata(&f).unwrap().len(),512*1024+1);fs::remove_dir_all(p).unwrap();}
 #[test]fn bounded_cli_log_file_caps_exact_limit_and_invalid_files(){let p=root("log");let f=p.join("log.txt");fs::write(&f,b"1234").unwrap();assert_eq!(read_bounded(&f,4).unwrap(),b"1234");assert!(read_bounded(&f,3).is_err());assert!(read_bounded(&p,32).is_err());fs::write(&f,[0xff]).unwrap();assert!(read_bounded_text(&f,4).is_err());fs::remove_dir_all(p).unwrap();}
}
