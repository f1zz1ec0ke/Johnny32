//! Run one `.TTM` scene and write its frames out as PNGs.
//!
//!     cargo run --release --bin jcrender -- MJRAFT.TTM 3 12
//!
//! Arguments: the record name, an optional scene number, an optional frame
//! count. Reads `original/RESOURCE.001` unless `JC_DATA` says otherwise.

use johnny::{png, settings::Settings, tool, ttm};
use std::process::ExitCode;
use std::rc::Rc;

const USAGE: &str = "usage: jcrender [record.TTM] [scene] [frames]";

fn main() -> ExitCode {
    tool::help(USAGE);
    let mut args = std::env::args().skip(1);
    let record = args.next().unwrap_or_else(|| "MJRAFT.TTM".into()).to_ascii_uppercase();
    let scene: Option<u16> = args.next().map(|a| tool::number(Some(a), 0, USAGE));
    let count: usize = tool::number(args.next(), 8, USAGE);
    let archive = tool::original(&Settings::default()).archive;

    let Some(program) = ttm::Program::load(&archive, &record) else {
        eprintln!("no TTM record {record}");
        return ExitCode::FAILURE;
    };
    let mut stage = ttm::Stage::new();
    let mut inst = ttm::Instance::new(Rc::new(program));
    if let Some(s) = scene {
        // The header before the first scene marker does the loads, so run it
        // once before seeking, or the scene paints onto nothing.
        let _ = inst.run_frame(&mut stage, &archive);
        if !inst.seek_scene(s) {
            eprintln!("{record} has no scene {s}");
            return ExitCode::FAILURE;
        }
    }

    let stem = record.split('.').next().unwrap_or("scene").to_string();
    let out = tool::frames(&stem);
    for i in 0..count {
        match inst.run_frame(&mut stage, &archive) {
            ttm::Step::Finished => {
                println!("finished after {i} frames");
                break;
            }
            ttm::Step::Frame { asked, had } => {
                let delay = asked.unwrap_or(had);
                let path = out.join(format!("{stem}_{i:03}.png"));
                if let Err(e) = png::write_indexed(
                    &path,
                    stage.surface.width,
                    stage.surface.height,
                    &stage.surface.pixels,
                    stage.palette(),
                    None,
                ) {
                    eprintln!("{}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
                println!("{} (delay {delay})", path.display());
                stage.restore_background();
            }
        }
    }

    if !stage.todo_seen.is_empty() {
        println!("\nopcodes decoded but not implemented:");
        for (op, n) in &stage.todo_seen {
            println!("  {op:04X}  x{n}");
        }
    }
    ExitCode::SUCCESS
}
