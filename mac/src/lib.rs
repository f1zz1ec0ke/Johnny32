//! The engine behind a C interface, for the macOS screensaver.
//!
//! `johnny_scr.rs` is one program that owns its window, its loop and its
//! exit. A macOS screensaver is a plug-in: the system loads it into a process
//! of its own, makes a view per display and decides when to stop. So the half
//! that knows Cocoa is `JohnnyCastawayView.m`, and this is the half that knows
//! the engine. `johnny_saver.h` documents the calls.

use johnny::artpack::ArtPack;
use johnny::dgds::Archive;
use johnny::director::{days_from_civil, Director, MS_PER_TICK, PASS_MS};
use johnny::settings::Settings;
use johnny::sound::Sounds;
use std::ffi::{c_char, CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The story: the day on offer, the day reached, and when they last moved.
type Story = (u8, u8, (u16, u8, u8));

/// When the next dispatcher pass is due.
///
/// `johnny_scr.rs` polls every millisecond and counts the next pass from the
/// moment the last one ran. A timer here is several milliseconds coarse, and
/// counting from when it fired would add that to every pass, so this counts
/// from when the pass was due. A pass more than one late is still dropped
/// rather than owed, which is how Windows coalesced the original's timer.
struct Pace {
    speed: u64,
    started: Option<u64>,
    last_pass: u64,
    fired: u64,
}

impl Pace {
    fn new(speed: u32) -> Pace {
        Pace {
            speed: speed.clamp(10, 400) as u64,
            started: None,
            last_pass: 0,
            fired: 0,
        }
    }

    /// The ticks of the software clock to run in front of the pass due at
    /// `now`, or `None` if it is not time yet.
    fn due(&mut self, now: u64) -> Option<u32> {
        let started = *self.started.get_or_insert(now);
        let elapsed = now.saturating_sub(started) * self.speed / 100;
        let pass = PASS_MS as u64;
        let late = elapsed.saturating_sub(self.last_pass);
        if late < pass {
            return None;
        }
        self.last_pass = if late < 2 * pass {
            self.last_pass + pass
        } else {
            elapsed
        };
        // The software clock does catch up, bounded so that a hitch cannot
        // make it sprint.
        let ticks = elapsed / MS_PER_TICK as u64;
        let fires = (ticks - self.fired).min(16) as u32;
        self.fired = ticks;
        Some(fires)
    }
}

struct Engine {
    director: Director,
    archive: Archive,
    sounds: Option<Sounds>,
    /// The sound the last pass left to be played.
    sound: Option<u16>,
    pace: Pace,
    /// Where the story is kept, or `None` for a preview, which has none.
    config: Option<PathBuf>,
    kept: Story,
}

impl Engine {
    fn open(dir: &Path, config: &Path, seed: u64, preview: bool) -> Result<Engine, String> {
        let settings = Settings::load(config).with_env();
        let dir = if settings.source_dir.is_empty() {
            dir
        } else {
            Path::new(&settings.source_dir)
        };
        let data = std::fs::read(dir.join("RESOURCE.001"))
            .map_err(|e| format!("Could not open RESOURCE.001 in {}\n\n{e}", dir.display()))?;
        let map = std::fs::read(dir.join("RESOURCE.MAP")).ok();
        let mut archive = Archive::load(&data, map.as_deref())
            .map_err(|e| format!("RESOURCE.001 in {} is damaged\n\n{e}", dir.display()))?;
        let pack = Rc::new(ArtPack::load(&dir.join("art")));
        if !pack.is_empty() {
            archive.with_art(pack);
        }
        // Without the executable the island is silent, which beats no island.
        let sounds = (settings.sounds && !preview)
            .then(|| {
                ["SCRANTIC.EXE", "scrantic.exe", "SCRANTIC.SCR", "scrantic.scr"]
                    .iter()
                    .find_map(|name| std::fs::read(dir.join(name)).ok())
                    .and_then(|exe| Sounds::from_exe(&exe))
            })
            .flatten();
        let pace = Pace::new(settings.speed);
        let mut director = Director::new(seed);
        director.configure(settings);
        Ok(Engine {
            kept: director.story_snapshot(),
            director,
            archive,
            sounds,
            sound: None,
            pace,
            config: (!preview).then(|| config.to_path_buf()),
        })
    }

    fn step(&mut self, now: u64, local: &JCLocalTime) -> bool {
        let Some(fires) = self.pace.due(now) else {
            return false;
        };
        self.director.hhmm = Some((local.hour * 100 + local.minute) as u16);
        self.director.date = days_from_civil(local.year as i64, local.month, local.day);
        let drew = self.director.pass(&self.archive, fires);
        // The log is for the tools. A screensaver can be up all weekend.
        self.director.log.clear();
        // Each sound replaces the one before it, so of several in one pass
        // only the last that exists is ever heard.
        for id in self.director.take_sounds() {
            if self.sounds.as_ref().is_some_and(|s| s.wave(id).is_some()) {
                self.sound = Some(id);
            }
        }
        self.keep_story();
        drew
    }

    /// Write the story back whenever it moves. The original does it on the
    /// way out, but macOS may end the process without saying so.
    fn keep_story(&mut self) {
        let now = self.director.story_snapshot();
        let Some(config) = self.config.as_deref() else {
            return;
        };
        if now == self.kept {
            return;
        }
        self.kept = now;
        // Read afresh: the options may have been changed since we started.
        let mut settings = Settings::load(config);
        (settings.story_offered, settings.story_reached, settings.story_date) = now;
        let _ = settings.save(config);
    }
}

pub struct JCSaver {
    engine: Option<Engine>,
    error: CString,
}

impl JCSaver {
    fn failed(message: String) -> JCSaver {
        JCSaver {
            engine: None,
            error: CString::new(message.replace('\0', " ")).unwrap_or_default(),
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct JCLocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct JCOptions {
    pub sounds: bool,
    pub clouds: bool,
    pub waves: bool,
    pub start_time: u16,
    pub speed: u32,
}

/// # Safety
/// `path` is a NUL-terminated string.
unsafe fn path(path: *const c_char) -> PathBuf {
    PathBuf::from(OsStr::from_bytes(CStr::from_ptr(path).to_bytes()))
}

/// What to say if the engine panics. It runs inside a process of Apple's, so
/// that has to end as a message on the screen and not as a crash.
const BROKEN: &str = "Johnny Castaway has stopped because of a fault in the screensaver.";

/// # Safety
/// Both strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn jc_open(
    data_dir: *const c_char,
    config: *const c_char,
    seed: u64,
    preview: bool,
) -> *mut JCSaver {
    let (dir, config) = (path(data_dir), path(config));
    let opened = catch_unwind(|| Engine::open(&dir, &config, seed, preview))
        .unwrap_or_else(|_| Err(BROKEN.into()));
    Box::into_raw(Box::new(match opened {
        Ok(engine) => JCSaver {
            engine: Some(engine),
            error: CString::default(),
        },
        Err(message) => JCSaver::failed(message),
    }))
}

/// # Safety
/// `saver` came from `jc_open` and is not used again.
#[no_mangle]
pub unsafe extern "C" fn jc_close(saver: *mut JCSaver) {
    drop(Box::from_raw(saver));
}

/// # Safety
/// `saver` came from `jc_open`, as for every call below that takes one.
#[no_mangle]
pub unsafe extern "C" fn jc_error(saver: *const JCSaver) -> *const c_char {
    match &*saver {
        JCSaver { engine: None, error } => error.as_ptr(),
        _ => std::ptr::null(),
    }
}

/// # Safety
/// See `jc_error`.
#[no_mangle]
pub unsafe extern "C" fn jc_interval(saver: *const JCSaver) -> f64 {
    let speed = (*saver).engine.as_ref().map_or(100, |e| e.pace.speed);
    // Four looks at the clock a pass, so a pass is at most a quarter late.
    PASS_MS as f64 / 1000.0 * 100.0 / speed as f64 / 4.0
}

/// # Safety
/// See `jc_error`.
#[no_mangle]
pub unsafe extern "C" fn jc_step(saver: *mut JCSaver, now_ms: u64, local: JCLocalTime) -> bool {
    let saver = &mut *saver;
    let Some(engine) = saver.engine.as_mut() else {
        return false;
    };
    match catch_unwind(AssertUnwindSafe(|| engine.step(now_ms, &local))) {
        Ok(drew) => drew,
        Err(_) => {
            *saver = JCSaver::failed(BROKEN.into());
            false
        }
    }
}

/// # Safety
/// See `jc_error`.
#[no_mangle]
pub unsafe extern "C" fn jc_picture(saver: *const JCSaver) -> *const u32 {
    match &(*saver).engine {
        Some(e) => e.director.stage.surface.colour.as_ptr(),
        None => std::ptr::null(),
    }
}

/// # Safety
/// See `jc_error`; `length` can be written to.
#[no_mangle]
pub unsafe extern "C" fn jc_take_sound(saver: *mut JCSaver, length: *mut usize) -> *const u8 {
    let wave = (*saver).engine.as_mut().and_then(|e| {
        let id = e.sound.take()?;
        e.sounds.as_ref()?.wave(id)
    });
    *length = wave.map_or(0, <[u8]>::len);
    wave.map_or(std::ptr::null(), <[u8]>::as_ptr)
}

/// # Safety
/// `config` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn jc_load_options(config: *const c_char) -> JCOptions {
    let s = Settings::load(&path(config));
    JCOptions {
        sounds: s.sounds,
        clouds: s.clouds,
        waves: s.waves,
        start_time: s.start_time,
        speed: s.speed,
    }
}

/// # Safety
/// `config` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn jc_save_options(config: *const c_char, options: JCOptions) -> bool {
    let config = path(config);
    let mut s = Settings::load(&config);
    s.sounds = options.sounds;
    s.clouds = options.clouds;
    s.waves = options.waves;
    s.start_time = options.start_time;
    s.speed = options.speed.clamp(10, 400);
    s.save(&config).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings file of the test's own, gone when the test is.
    struct Ini(PathBuf);

    impl Ini {
        fn new(name: &str) -> Ini {
            let file = format!("johnny_saver_{}_{name}.ini", std::process::id());
            Ini(std::env::temp_dir().join(file))
        }

        fn c(&self) -> CString {
            CString::new(self.0.as_os_str().as_bytes()).unwrap()
        }
    }

    impl Drop for Ini {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// Run `pace` off a timer that fires every `every` ms for `ms`, and count
    /// the passes and the ticks.
    fn run(pace: &mut Pace, every: usize, ms: u64) -> (u64, u64) {
        let (mut passes, mut ticks) = (0, 0);
        for now in (1000..=1000 + ms).step_by(every) {
            if let Some(fires) = pace.due(now) {
                passes += 1;
                ticks += fires as u64;
            }
        }
        (passes, ticks)
    }

    #[test]
    fn a_coarse_timer_does_not_slow_the_engine() {
        for every in [1, 7, 13, 16, 40] {
            let (passes, ticks) = run(&mut Pace::new(100), every, 55_000);
            assert!((999..=1000).contains(&passes), "{every}ms: {passes} passes");
            assert!((3430..=3437).contains(&ticks), "{every}ms: {ticks} ticks");
        }
    }

    #[test]
    fn speed_scales_both_clocks() {
        let (passes, ticks) = run(&mut Pace::new(200), 5, 55_000);
        assert!((1998..=2000).contains(&passes), "{passes}");
        assert!((6870..=6875).contains(&ticks), "{ticks}");
    }

    #[test]
    fn a_long_gap_owes_one_pass_and_a_bounded_catch_up() {
        let mut pace = Pace::new(100);
        assert_eq!(pace.due(0), None);
        assert_eq!(pace.due(54), None);
        assert_eq!(pace.due(55), Some(3));
        // The displays slept for an hour.
        assert_eq!(pace.due(3_600_000), Some(16));
        assert_eq!(pace.due(3_600_001), None);
        assert_eq!(pace.due(3_600_055), Some(3));
    }

    #[test]
    fn options_and_the_story_do_not_overwrite_each_other() {
        let ini = Ini::new("options");
        let story = Settings {
            story_offered: 5,
            story_reached: 4,
            story_date: (2026, 12, 25),
            ..Settings::default()
        };
        story.save(&ini.0).unwrap();
        let options = JCOptions {
            sounds: false,
            clouds: true,
            waves: false,
            start_time: 730,
            speed: 50,
        };
        unsafe {
            assert!(jc_save_options(ini.c().as_ptr(), options));
            assert_eq!(jc_load_options(ini.c().as_ptr()), options);
        }
        let after = Settings::load(&ini.0);
        assert_eq!(
            (after.story_offered, after.story_reached, after.story_date),
            (5, 4, (2026, 12, 25))
        );
    }

    #[test]
    fn missing_data_is_a_message_and_not_a_crash() {
        let ini = Ini::new("missing");
        let now = JCLocalTime {
            year: 2026,
            month: 12,
            day: 26,
            hour: 12,
            minute: 0,
        };
        unsafe {
            let saver = jc_open(c"/nowhere/at/all".as_ptr(), ini.c().as_ptr(), 1, false);
            let error = CStr::from_ptr(jc_error(saver)).to_str().unwrap();
            assert!(error.contains("RESOURCE.001 in /nowhere/at/all"), "{error}");
            assert!(!jc_step(saver, 1000, now));
            assert!(jc_picture(saver).is_null());
            let mut length = 9;
            assert!(jc_take_sound(saver, &mut length).is_null());
            assert_eq!(length, 0);
            jc_close(saver);
        }
    }
}
