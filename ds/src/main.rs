mod run_timer;
mod death_counter;
mod ui;
mod identity;
use endinsy_pixel_souls::engine::{Scope,Signal,Engine,Encounter};
#[cfg(all(windows,target_pointer_width="64"))]
mod windows;

fn demo() {
    let scope=Scope{game:"ds1".into(),character:"demo".into(),cycle:0,seed:Some(42)};
    let mut engine=Engine::new(scope.clone(),vec![
        Encounter{id:"test-arena-1".into(),portraits:vec!["Ornstein".into(),"Smough".into()]},
        Encounter{id:"test-arena-2".into(),portraits:vec!["Ornstein".into()]},
    ]).expect("known demo data");
    let flag=|id:&str,set|Signal::Completion{id:id.into(),set};
    for signal in [flag("test-arena-1",false),flag("test-arena-2",false),
        Signal::BattleStarted("test-arena-1".into()),Signal::Death,
        Signal::BattleStarted("test-arena-1".into()),flag("test-arena-1",true),
        flag("test-arena-1",true),flag("test-arena-2",true)] {
        let change=engine.apply(&scope,signal);
        println!("{change:?}; wins {}/{}; current {:?}",engine.count(),engine.total(),engine.active());
    }
    println!("Demo only: no game memory, no actual victory tracking.");
}
fn help(){
    println!("Endinsy Pixel Souls v0.6.8 / independent diagnostic prototype");
    println!("  map-ds1 <log> <seed>                     parse explicit spoiler log (26 arenas)");
    println!("  character-probe-ds1 <PID> --offline-confirm Windows x64, read-only scope validation");
    println!("  demo                                      synthetic encounter demonstration");
    println!("  diagnose-ds1 <PID> --offline-confirm [MiB] Windows x64, read-only, experimental");
    println!("  progress-ds1 <PID> --offline-confirm <log> <seed> [--watch] read-only selected-seed estimate");
    println!("  flags-ds1 <PID> --offline-confirm [--watch] read specific independently identified flag IDs");
}
fn main(){
    let args:Vec<String>=std::env::args().skip(1).collect();
    match args.first().map(String::as_str){
        Some("demo")=>demo(),
        Some("aliases-ds3")=>{if args.len()!=2{help();std::process::exit(2);}for(a,b)in endinsy_pixel_souls::ds3_events::load(std::path::Path::new(&args[1])){println!("{a} -> {b}");}},
        Some("ui")=>{
            let root=std::env::current_exe().ok().and_then(|x|x.parent().map(|x|x.to_path_buf())).expect("Executable folder");
            if let Err(e)=ui::serve(root){eprintln!("Tracker stopped: {e}");std::process::exit(1);}
        },
        Some("map-ds1")=>{
            if args.len()!=3{help();std::process::exit(2);}
            let result=(||->Result<(),Box<dyn std::error::Error>>{
                let seed=args[2].parse::<u32>()?;
                let path=std::path::Path::new(&args[1]);
                if std::fs::metadata(path)?.len()>16*1024*1024{return Err("oversized log".into());}
                let map=endinsy_pixel_souls::placements::parse(&endinsy_pixel_souls::read_bounded_text(path,16*1024*1024)?,seed)?;
                println!("Seed {} / {} unique arenas",map.seed,map.arenas.len());
                for a in map.arenas{
                    println!("{} flag {} [{}] -> {} (#{}); {} alternate phase branches",
                        a.destination,a.flag,if a.observed{"observed"}else{"candidate"},a.first.name,a.first.source,a.branches.len());
                }
                Ok(())
            })();
            if let Err(e)=result{eprintln!("Invalid map: {e}");std::process::exit(1);}
        },
        Some("character-probe-ds1")=>{
            if args.len()!=3||args[2]!="--offline-confirm"{help();std::process::exit(2);}
            #[cfg(all(windows,target_pointer_width="64"))]
            {let pid=args[1].parse::<u32>().unwrap_or(0);if pid==0{std::process::exit(2);}
             let result=windows::UiReader::open_for(pid,false,false).and_then(|r|r.diagnose_dsr_slot());
             if let Err(e)=result{eprintln!("Scope probe stopped: {e}");std::process::exit(1);}}
            #[cfg(not(all(windows,target_pointer_width="64")))]
            {eprintln!("Windows x64 diagnostic required.");std::process::exit(1);}
        },
        Some("progress-ds1")=>{
            if args.len()<5||args.len()>6||args[2]!="--offline-confirm"||args.get(5).is_some_and(|x|x!="--watch"){
                help();std::process::exit(2);
            }
            #[cfg(all(windows,target_pointer_width="64"))]
            {let result=(||->Result<(),Box<dyn std::error::Error>>{
                let pid=args[1].parse::<u32>()?;if pid==0{return Err("Invalid game PID".into());}
                let path=std::path::Path::new(&args[3]);
                if std::fs::metadata(path)?.len()>16*1024*1024{return Err("oversized log".into());}
                let map=endinsy_pixel_souls::placements::parse(&endinsy_pixel_souls::read_bounded_text(path,16*1024*1024)?,args[4].parse()?)?;
                println!("Explicitly selected log; loaded character and seed must match it. Research estimate only.");
                windows::flags_run(pid,args.len()==6,Some(&map))
            })();if let Err(e)=result{eprintln!("Stopped: {e}");std::process::exit(1);}}
            #[cfg(not(all(windows,target_pointer_width="64")))]
            {eprintln!("Windows x64 diagnostic required.");std::process::exit(1);}
        },
        Some("flags-ds1")=>{
            if args.len()<3||args.len()>4||args[2]!="--offline-confirm"||args.get(3).is_some_and(|x|x!="--watch"){
                help();std::process::exit(2);
            }
            #[cfg(all(windows,target_pointer_width="64"))]
            {let pid=args[1].parse::<u32>().unwrap_or(0);
             if pid==0{eprintln!("Invalid game PID");std::process::exit(2);}
             if let Err(e)=windows::flags_run(pid,args.len()==4,None){eprintln!("Stopped: {e}");std::process::exit(1);}}
            #[cfg(not(all(windows,target_pointer_width="64")))]
            {eprintln!("Windows x64 diagnostic required.");std::process::exit(1);}
        }
        Some("diagnose-ds1")=>{
            if args.len()<3 || args.len()>4 || args[2]!="--offline-confirm" {
                help();std::process::exit(2);
            }
            #[cfg(all(windows,target_pointer_width="64"))]
            {
                let pid=args[1].parse::<u32>().unwrap_or(0);
                if pid==0 {eprintln!("Invalid game PID.");std::process::exit(2);}
                let limit=match args.get(3){Some(v)=>v.parse::<usize>().unwrap_or(0),None=>128};
                if let Err(e)=windows::run(pid,limit){eprintln!("Diagnostic stopped: {e}");std::process::exit(1);}
            }
            #[cfg(not(all(windows,target_pointer_width="64")))]
            {eprintln!("Windows x64 diagnostic required.");std::process::exit(1);}
        }
        _=>help()
    }
}
