//! Finding and opening the user's copy of the original.

use crate::artpack::ArtPack;
use crate::dgds::Archive;
use crate::settings::Settings;
use crate::sound::Sounds;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Original {
    pub dir: PathBuf,
    pub archive: Archive,
    /// Artwork with colours of its own, already laid over the archive. Empty
    /// for nearly everybody.
    pub art: Rc<ArtPack>,
}

impl Original {
    /// Open the copy in `dir`. The error is a sentence for the user.
    ///
    /// The art pack is the `art` folder in there, or the one `JC_ART` names.
    pub fn open(dir: &Path) -> Result<Original, String> {
        let at = dir.display();
        let data = read(dir, "RESOURCE.001")
            .map_err(|e| format!("Could not open RESOURCE.001 in {at}: {e}"))?;
        let map = read(dir, "RESOURCE.MAP").ok();
        let mut archive = Archive::load(&data, map.as_deref())
            .map_err(|e| format!("RESOURCE.001 in {at} is damaged: {e}"))?;
        let art = std::env::var_os("JC_ART").map_or_else(|| dir.join("art"), PathBuf::from);
        let art = Rc::new(ArtPack::load(&art));
        if !art.is_empty() {
            archive.with_art(Rc::clone(&art));
        }
        Ok(Original {
            dir: dir.to_path_buf(),
            archive,
            art,
        })
    }

    /// The sound effects, which are Windows resources inside the original's
    /// own executable and not in the archive. Without it the island is
    /// silent, which beats no island.
    pub fn sounds(&self) -> Option<Sounds> {
        ["SCRANTIC.EXE", "SCRANTIC.SCR"]
            .iter()
            .find_map(|name| read(&self.dir, name).ok())
            .and_then(|exe| Sounds::from_exe(&exe))
    }
}

/// Which folder to open: the one `JC_DATA` names, or the one the settings
/// name if the data is there, or else `usual`.
///
/// If it is there, because somebody's own 1992 file says where it was on
/// their 1992 machine.
pub fn folder(settings: &Settings, usual: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("JC_DATA") {
        return PathBuf::from(dir);
    }
    let named = Path::new(&settings.source_dir);
    if !settings.source_dir.is_empty() && find(named, "RESOURCE.001").is_some() {
        return named.to_path_buf();
    }
    usual.to_path_buf()
}

fn read(dir: &Path, name: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(find(dir, name).unwrap_or_else(|| dir.join(name)))
}

/// A file by name, in whatever case it was copied off the floppies in.
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .map(|e| e.path())
}
