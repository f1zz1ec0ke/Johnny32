//! `SCRANTIC.INI`, and the state the original kept in it.
//!
//! `seg2:0x0C90` reads ten settings out of the section
//! `[ScreenSaver.ScreenAntics]` with `GetPrivateProfileInt`, and eleven
//! `WritePrivateProfileString` calls put them back. Two of them are not
//! settings at all:
//!
//! * **`Introduction`** is `ds:0x2D9B`, the story day currently on offer.
//! * **`NumDays`** is `ds:0x2D9C`, the story day reached.
//!
//! Together with `CurrentYear` / `CurrentMonth` / `CurrentDay` -- the date
//! those last moved on -- that is how an eleven-day story survives the
//! machine being turned off. A port that keeps them only in memory starts
//! Johnny's story from the beginning every time the screensaver comes on,
//! which is not a story.
//!
//! The file is `johnny.ini`, beside the executable. Rename an original
//! `SCRANTIC.INI` to that and somebody's 1992 settings carry across.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The section every key lives in (`ds:0x0090`).
pub const SECTION: &str = "ScreenSaver.ScreenAntics";

/// How far the story has got: the day on offer, the day reached, and the date
/// they last moved as year, month, day.
pub type Story = (u8, u8, (u16, u8, u8));

/// What the screensaver runs with. Defaults are the values the executable
/// ships with in its data segment, which is what the original uses when the
/// file is missing -- it passes the current value as the default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Where `RESOURCE.001` and friends live. See `original::folder`.
    pub source_dir: String,
    /// The sea and the sky (`ds:0x00B6`). Off, the island sits on black.
    pub background: bool,
    /// Clouds across the sky (`ds:0x00B8`).
    pub clouds: bool,
    /// Waves and glints on the water (`ds:0x00BA`). The surf round the
    /// island stays either way.
    pub waves: bool,
    /// Sound effects (`ds:0x00BC`). The loader does not even run when off.
    pub sounds: bool,
    /// Dawn, as HHMM (`ds:0x00BE`). Johnny's day is eight real hours, so
    /// nine in the morning puts dusk at three.
    pub start_time: u16,
    /// The story day on offer (`ds:0x2D9B`, written as `Introduction`).
    pub story_offered: u8,
    /// The story day reached (`ds:0x2D9C`, written as `NumDays`).
    pub story_reached: u8,
    /// The date the story last moved on: year, month, day.
    pub story_date: (u16, u8, u8),
    /// How long the title card stays up, in ticks. The original has no such
    /// setting -- it shows the card while it loads, and this port loads too
    /// quickly for that to be visible.
    pub intro_ticks: u32,
    /// Percentage of the authored frame rate. See `director::DEFAULT_SPEED`.
    pub speed: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            source_dir: String::new(),
            background: true,
            clouds: true,
            waves: true,
            sounds: true,
            start_time: 900,
            story_offered: 0,
            story_reached: 0,
            story_date: (0, 0, 0),
            intro_ticks: crate::director::INTRO_TICKS,
            speed: crate::director::DEFAULT_SPEED,
        }
    }
}

impl Settings {
    /// Read a settings file. A missing or unreadable one is not an error --
    /// the defaults are what the original uses in that case too.
    pub fn load(path: &Path) -> Settings {
        let mut s = Settings::default();
        let Ok(bytes) = std::fs::read(path) else {
            return s;
        };
        // Whatever it was typed in: Notepad may put a mark in front, and an
        // old file may have an accent in it that is not UTF-8. Neither is a
        // reason to throw somebody's settings away.
        let text = String::from_utf8_lossy(&bytes);
        let keys = parse(text.trim_start_matches('\u{feff}'));
        let flag = |k: &str, now: bool| keys.get(k).map_or(now, |v| v != "0");
        let num = |k: &str, now: u32| {
            keys.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(now)
        };
        s.source_dir = keys.get("sourcedir").cloned().unwrap_or(s.source_dir);
        s.background = flag("background", s.background);
        s.clouds = flag("clouds", s.clouds);
        s.waves = flag("waves", s.waves);
        s.sounds = flag("sounds", s.sounds);
        s.start_time = num("starttime", s.start_time as u32) as u16;
        s.story_offered = num("introduction", s.story_offered as u32) as u8;
        s.story_reached = num("numdays", s.story_reached as u32) as u8;
        s.story_date = (
            num("currentyear", s.story_date.0 as u32) as u16,
            num("currentmonth", s.story_date.1 as u32) as u8,
            num("currentday", s.story_date.2 as u32) as u8,
        );
        s.intro_ticks = num("introticks", s.intro_ticks).min(crate::director::INTRO_MOST);
        s.speed = num("speed", s.speed).clamp(10, 400);
        s
    }

    /// Write it back, keeping the original's key names so the file stays
    /// readable by the thing it came from.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let b = |v: bool| if v { 1 } else { 0 };
        let text = format!(
            "; Johnny Castaway, a native port. The key names are the \
             original's.\n\
             ; Introduction and NumDays are the story: the day on offer and \
             the day reached.\n\
             [{SECTION}]\n\
             SourceDir={}\n\
             Background={}\n\
             Clouds={}\n\
             Waves={}\n\
             Sounds={}\n\
             StartTime={}\n\
             Introduction={}\n\
             NumDays={}\n\
             CurrentYear={}\n\
             CurrentMonth={}\n\
             CurrentDay={}\n\
             \n\
             ; This port's own, which the 1992 settings dialog had no room \
             for.\n\
             Speed={}\n\
             IntroTicks={}\n",
            self.source_dir,
            b(self.background),
            b(self.clouds),
            b(self.waves),
            b(self.sounds),
            self.start_time,
            self.story_offered,
            self.story_reached,
            self.story_date.0,
            self.story_date.1,
            self.story_date.2,
            self.speed,
            self.intro_ticks,
        );
        std::fs::write(path, text)
    }

    /// Save to `path`, or to `spare` if this user cannot write there. Returns
    /// the one it went to.
    pub fn save_or(&self, path: &Path, spare: Option<&Path>) -> std::io::Result<PathBuf> {
        let Err(e) = self.save(path) else {
            return Ok(path.to_path_buf());
        };
        let Some(spare) = spare else { return Err(e) };
        if let Some(folder) = spare.parent() {
            std::fs::create_dir_all(folder)?;
        }
        self.save(spare)?;
        Ok(spare.to_path_buf())
    }

    /// Let the environment win, for the tools. Nothing the screensaver does
    /// depends on this; it is how `jcisland` and `jcplay` stay one command
    /// long.
    pub fn with_env(mut self) -> Settings {
        fn num<T: std::str::FromStr>(key: &str) -> Option<T> {
            let v = std::env::var(key).ok()?;
            let n = v.parse().ok();
            if n.is_none() {
                eprintln!("{key}={v} is not a number it can use, and is ignored");
            }
            n
        }
        if let Some(v) = num::<u32>("JC_SPEED") {
            self.speed = v.clamp(10, 400);
        }
        if let Some(v) = num::<u32>("JC_INTRO") {
            self.intro_ticks = v.min(crate::director::INTRO_MOST);
        }
        if let Some(v) = num::<u16>("JC_DAWN") {
            self.start_time = v;
        }
        if let Some(v) = num::<u8>("JC_DAY") {
            self.story_offered = v;
            self.story_reached = v;
        }
        self
    }

    /// Where the settings file lives: where `JC_CONFIG` says, or else
    /// `own_path` if there is a file there, or else beside the executable.
    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("JC_CONFIG") {
            return PathBuf::from(p);
        }
        if let Some(own) = Settings::own_path().filter(|p| p.exists()) {
            return own;
        }
        let beside = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("johnny.ini")));
        beside.unwrap_or_else(|| PathBuf::from("johnny.ini"))
    }

    /// A place on Windows that the user can always write to. A screensaver in
    /// `System32` runs as a user who cannot write beside it, and without this
    /// their story would never get past the first day.
    pub fn own_path() -> Option<PathBuf> {
        if std::env::var_os("JC_CONFIG").is_some() {
            return None;
        }
        let folder = std::env::var_os("APPDATA").filter(|d| !d.is_empty())?;
        Some(Path::new(&folder).join("Johnny Castaway").join("johnny.ini"))
    }
}

/// Keeps the story in the settings file, for the screensavers.
///
/// The original writes it once, on its way out. The system may end a
/// screensaver without telling it, so this writes it whenever it moves, which
/// is a few times a day.
pub struct StoryKeeper {
    path: PathBuf,
    spare: Option<PathBuf>,
    kept: Story,
}

impl StoryKeeper {
    /// `story` is the one `path` already has. `spare` is where to go if
    /// `path` turns out not to be writable.
    pub fn new(path: PathBuf, spare: Option<PathBuf>, story: Story) -> StoryKeeper {
        StoryKeeper {
            path,
            spare,
            kept: story,
        }
    }

    pub fn keep(&mut self, story: Story) {
        if story == self.kept {
            return;
        }
        self.kept = story;
        // Read afresh, so that nothing but the story changes: not a setting
        // edited since we started, and not one the environment overrode.
        let mut s = Settings::load(&self.path);
        (s.story_offered, s.story_reached, s.story_date) = story;
        if let Ok(path) = s.save_or(&self.path, self.spare.as_deref()) {
            self.path = path;
        }
    }
}

/// Where a comment starts, if there is one: a `;` or `#` that begins the
/// line, or a `;` after a space. Windows' own INI reader only honours one at
/// the start of a line, but people write them after values too.
///
/// Cutting at every `;` and `#` instead would truncate a value that contains
/// one -- `SourceDir=/home/me/Games #1` is a legal path, and silently losing
/// half of it sends the loader looking in the wrong place.
fn comment(line: &str) -> Option<usize> {
    if line.starts_with('#') {
        return Some(0);
    }
    let bytes = line.as_bytes();
    (0..bytes.len()).find(|&i| bytes[i] == b';' && (i == 0 || bytes[i - 1].is_ascii_whitespace()))
}

/// `key=value` lines under `[section]` headers, lower-cased keys. Only the
/// one section is read; anything else is skipped, so an original
/// `SCRANTIC.INI` with other sections in it still works.
fn parse(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        let line = match comment(line) {
            Some(i) => line[..i].trim(),
            None => line,
        };
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            inside = name.eq_ignore_ascii_case(SECTION);
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            out.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    out
}
