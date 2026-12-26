//! What the command-line tools share.

use crate::original::{folder, Original};
use crate::settings::Settings;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Stop with a message. For a mistake in how a tool was run.
pub fn stop(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(2);
}

/// Print `usage` and stop, if that is what was asked for.
pub fn help(usage: &str) {
    if std::env::args().any(|a| a == "-h" || a == "--help") {
        println!("{usage}");
        std::process::exit(0);
    }
}

/// A number off the command line, or `default` if it was left out.
pub fn number<T: FromStr>(arg: Option<String>, default: T, usage: &str) -> T {
    arg.map_or(default, |a| {
        a.parse().unwrap_or_else(|_| stop(&format!("\"{a}\" is not a number\n{usage}")))
    })
}

/// The original data, out of `original/` unless something says otherwise.
pub fn original(settings: &Settings) -> Original {
    Original::open(&folder(settings, Path::new("original"))).unwrap_or_else(|e| {
        stop(&format!(
            "{e}\nIf you have not unpacked it yet: python3 tools/extract_original.py"
        ))
    })
}

/// `frames/`, with nothing in it called `<stem>_<number>.png`. What an earlier
/// run left there would otherwise end up in this one's video.
pub fn frames(stem: &str) -> PathBuf {
    let dir = Path::new("frames");
    let clear = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let number = name
                .to_str()
                .and_then(|n| n.strip_prefix(stem)?.strip_prefix('_')?.strip_suffix(".png"));
            if number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    };
    if let Err(e) = clear() {
        stop(&format!("frames/: {e}"));
    }
    dir.to_path_buf()
}
