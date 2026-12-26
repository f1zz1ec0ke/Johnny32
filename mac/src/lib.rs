//! The engine behind a C interface, for the macOS screensaver.
//!
//! `johnny_scr` is one program that owns its window, its loop and its
//! exit. A macOS screensaver is a plug-in: the system loads it into a process
//! of its own, makes a view per display and decides when to stop. So the half
//! that knows Cocoa is `JohnnyCastawayView.m`, and this is the half that knows
//! the engine. `johnny_saver.h` documents the calls.

use johnny::clock::{Local, Pace};
use johnny::director::Director;
use johnny::enlarge::Enlarger;
use johnny::original::{folder, Original};
use johnny::render::{SCREEN_H, SCREEN_W};
use johnny::settings::{Settings, StoryKeeper};
use johnny::sound::Sounds;
use std::ffi::{c_char, CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

struct Engine {
    director: Director,
    original: Original,
    sounds: Option<Sounds>,
    /// The sound the last pass left to be played.
    sound: Option<u16>,
    pace: Pace,
    /// Keeps the story, but not a preview's.
    keeper: Option<StoryKeeper>,
}

impl Engine {
    fn open(dir: &Path, config: &Path, seed: u64, preview: bool) -> Result<Engine, String> {
        let settings = Settings::load(config).with_env();
        let original = Original::open(&folder(&settings, dir))?;
        let sounds = (settings.sounds && !preview).then(|| original.sounds()).flatten();
        let pace = Pace::new(settings.speed);
        let mut director = Director::new(seed);
        director.configure(settings);
        let keeper = (!preview)
            .then(|| StoryKeeper::new(config.to_path_buf(), None, director.story_snapshot()));
        Ok(Engine {
            director,
            original,
            sounds,
            sound: None,
            pace,
            keeper,
        })
    }

    fn step(&mut self, now: u64) -> bool {
        let Some(fires) = self.pace.due(now) else {
            return false;
        };
        let local = Local::now();
        self.director.hhmm = Some(local.hhmm());
        self.director.date = local.days();
        let drew = self.director.pass(&self.original.archive, fires);
        // The log is for the tools. A screensaver can be up all weekend.
        self.director.log.clear();
        // Each sound replaces the one before it, so of several in one pass
        // only the last that exists is ever heard.
        for id in self.director.take_sounds() {
            if self.sounds.as_ref().is_some_and(|s| s.wave(id).is_some()) {
                self.sound = Some(id);
            }
        }
        if let Some(keeper) = &mut self.keeper {
            keeper.keep(self.director.story_snapshot());
        }
        drew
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
    let pass_ms = (*saver).engine.as_ref().map_or(55.0, |e| e.pace.pass_ms());
    // Four looks at the clock a pass, so a pass is at most a quarter late.
    pass_ms / 1000.0 / 4.0
}

/// # Safety
/// See `jc_error`.
#[no_mangle]
pub unsafe extern "C" fn jc_step(saver: *mut JCSaver, now_ms: u64) -> bool {
    let saver = &mut *saver;
    let Some(engine) = saver.engine.as_mut() else {
        return false;
    };
    match catch_unwind(AssertUnwindSafe(|| engine.step(now_ms))) {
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

const PICTURE: (usize, usize) = (SCREEN_W as usize, SCREEN_H as usize);

pub struct JCEnlarger(Enlarger);

#[no_mangle]
pub extern "C" fn jc_enlarger_new(width: usize, height: usize) -> *mut JCEnlarger {
    Box::into_raw(Box::new(JCEnlarger(Enlarger::new(PICTURE, (width, height)))))
}

/// # Safety
/// `enlarger` came from `jc_enlarger_new` and is not used again.
#[no_mangle]
pub unsafe extern "C" fn jc_enlarger_free(enlarger: *mut JCEnlarger) {
    drop(Box::from_raw(enlarger));
}

/// # Safety
/// `enlarger` came from `jc_enlarger_new`, `picture` has as many pixels as what
/// `jc_picture` returns, and `first` and `lines` can be written to.
#[no_mangle]
pub unsafe extern "C" fn jc_enlarge(
    enlarger: *mut JCEnlarger,
    picture: *const u32,
    first: *mut usize,
    lines: *mut usize,
) -> *const u32 {
    let enlarger = &mut (*enlarger).0;
    let picture = std::slice::from_raw_parts(picture, PICTURE.0 * PICTURE.1);
    let changed = enlarger.draw(picture);
    (*first, *lines) = (changed.start, changed.len());
    enlarger.pixels.as_ptr()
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
    fn a_picture_can_be_enlarged_from_c() {
        const PIXELS: usize = 1440 * 1080;
        let mut picture = vec![0x12_3456; 640 * 480];
        let (mut first, mut lines) = (9, 9);
        unsafe {
            let enlarger = jc_enlarger_new(1440, 1080);
            jc_enlarge(enlarger, picture.as_ptr(), &mut first, &mut lines);
            assert_eq!((first, lines), (0, 1080));
            jc_enlarge(enlarger, picture.as_ptr(), &mut first, &mut lines);
            assert_eq!(lines, 0);
            // The last line of dots is the last two and a quarter of these.
            picture[640 * 480 - 1] = 0x65_4321;
            let big = jc_enlarge(enlarger, picture.as_ptr(), &mut first, &mut lines);
            assert_eq!((first, lines), (1077, 3));
            let big = std::slice::from_raw_parts(big, PIXELS);
            assert_eq!((big[0], big[PIXELS - 1]), (0x12_3456, 0x65_4321));
            jc_enlarger_free(enlarger);
        }
    }

    #[test]
    fn missing_data_is_a_message_and_not_a_crash() {
        let ini = Ini::new("missing");
        unsafe {
            let saver = jc_open(c"/nowhere/at/all".as_ptr(), ini.c().as_ptr(), 1, false);
            let error = CStr::from_ptr(jc_error(saver)).to_str().unwrap();
            assert!(error.contains("RESOURCE.001 in /nowhere/at/all"), "{error}");
            assert!(!jc_step(saver, 1000));
            assert!(jc_picture(saver).is_null());
            let mut length = 9;
            assert!(jc_take_sound(saver, &mut length).is_null());
            assert_eq!(length, 0);
            jc_close(saver);
        }
    }
}
