//! Check an art pack against the archive it stands in for.
//!
//!     cargo run --release --bin jcart -- original/art
//!
//! With no argument, the pack the screensaver would use. Says what a pack
//! covers, what in it will never be drawn, and -- the one mistake worth
//! catching early -- which replacements are the wrong size. The scripts place
//! every sprite themselves in the original's coordinates, so a frame drawn a
//! few pixels larger does not land a few pixels larger: it is refused, and
//! the original is drawn instead.

use johnny::{artpack::ArtPack, settings::Settings, tool};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

const USAGE: &str = "usage: jcart [folder]";

fn main() -> ExitCode {
    tool::help(USAGE);
    let original = tool::original(&Settings::default());
    let mut archive = original.archive;
    let root = std::env::args_os()
        .nth(1)
        .or_else(|| std::env::var_os("JC_ART"))
        .map_or_else(|| original.dir.join("art"), PathBuf::from);
    if !root.is_dir() {
        tool::stop(&format!("no folder {}\n{USAGE}", root.display()));
    }
    let pack = Rc::new(ArtPack::load(&root));
    println!("{}: {} images read", root.display(), pack.loaded);
    for line in &pack.rejected {
        println!("  not usable  {line}");
    }

    archive.with_art(Rc::clone(&pack));

    let mut covered = 0usize;
    let mut total = 0usize;
    let mut wrong = Vec::new();
    let mut partial = Vec::new();
    for name in archive.names().to_vec() {
        let frames = if name.ends_with(".BMP") {
            archive.bitmap(&name)
        } else {
            archive.screen(&name).map(|f| vec![f])
        };
        let Some(frames) = frames else { continue };
        total += frames.len();
        let n = frames.iter().filter(|f| f.colour.is_some()).count();
        covered += n;
        wrong.extend(pack.mismatches(&name, &frames));
        if n > 0 && n < frames.len() {
            partial.push(format!("{name}: {n} of {}", frames.len()));
        }
    }
    wrong.extend(
        pack.records()
            .filter(|name| archive.bitmap(name).is_none() && archive.screen(name).is_none())
            .map(|name| format!("{name}: no such bitmap or screen")),
    );
    for line in &wrong {
        println!("  not used    {line}");
    }
    if !partial.is_empty() {
        println!("\npart done:");
        for line in partial.iter().take(20) {
            println!("  {line}");
        }
    }
    let refused = wrong.len() + pack.rejected.len();
    println!(
        "\n{covered} of {total} images redrawn ({:.1}%), {refused} refused",
        100.0 * covered as f32 / total.max(1) as f32,
    );
    if refused == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
