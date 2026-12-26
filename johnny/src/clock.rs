//! The clock on the wall, and keeping the engine in step with one.

use crate::director::{days_from_civil, MS_PER_TICK, PASS_MS};

/// The date and time where the user is.
///
/// Not UTC's, which is what `std` offers: the time of day is counted from a
/// dawn the user set and the holidays are days on their calendar, so west of
/// Greenwich UTC has Christmas arrive on Christmas Eve.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl Local {
    pub fn now() -> Local {
        platform::now().unwrap_or_else(Local::utc)
    }

    /// `hour * 100 + minute`, which is how the engine counts.
    pub fn hhmm(&self) -> u16 {
        (self.hour * 100 + self.minute) as u16
    }

    /// The date as days since 1970.
    pub fn days(&self) -> u32 {
        days_from_civil(self.year as i64, self.month, self.day)
    }

    /// For a system that will not say where it is.
    fn utc() -> Local {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (year, month, day) = crate::director::civil_from_days((secs / 86_400) as u32);
        Local {
            year: year as i32,
            month: month as u32,
            day: day as u32,
            hour: (secs % 86_400 / 3600) as u32,
            minute: (secs % 3600 / 60) as u32,
        }
    }
}

/// `localtime_r` out of the C library, which `std` links anyway.
#[cfg(unix)]
mod platform {
    use core::ffi::{c_int, c_long};

    /// The nine fields every Unix has, in the order every Unix has them. Some
    /// keep a zone after them, so there is room for that and more.
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        rest: [usize; 16],
    }

    extern "C" {
        fn time(out: *mut c_long) -> c_long;
        fn localtime_r(time: *const c_long, out: *mut Tm) -> *mut Tm;
    }

    pub fn now() -> Option<super::Local> {
        // SAFETY: `Tm` is plain numbers, so zeroes are a value of it, and it
        // is at least as big as the system's own.
        let tm = unsafe {
            let mut tm: Tm = core::mem::zeroed();
            let secs = time(core::ptr::null_mut());
            if localtime_r(&secs, &mut tm).is_null() {
                return None;
            }
            tm
        };
        Some(super::Local {
            year: tm.year + 1900,
            month: tm.mon as u32 + 1,
            day: tm.mday as u32,
            hour: tm.hour as u32,
            minute: tm.min as u32,
        })
    }
}

#[cfg(windows)]
mod platform {
    // `SYSTEMTIME`: year, month, day of the week, day, hour, minute, second
    // and milliseconds.
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }

    pub fn now() -> Option<super::Local> {
        let mut t = [0u16; 8];
        // SAFETY: it writes eight 16-bit words, and that is what `t` is.
        unsafe { GetLocalTime(&mut t) };
        let [year, month, _, day, hour, minute, _, _] = t;
        Some(super::Local {
            year: year as i32,
            month: month as u32,
            day: day as u32,
            hour: hour as u32,
            minute: minute as u32,
        })
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    pub fn now() -> Option<super::Local> {
        None
    }
}

/// When the next dispatcher pass is due, for a host with a clock in
/// milliseconds and a timer or a sleep that is late by some of them.
///
/// Counting the next pass from the moment the last one ran would add that
/// lateness to every pass: on Windows, where a sleep is good to 16 ms, 55
/// becomes 62. So it is counted from when the last was due. A pass more than
/// one late is dropped rather than owed, which is how Windows coalesced the
/// timer messages the original ran on.
pub struct Pace {
    speed: u64,
    started: Option<u64>,
    last_pass: u64,
    fired: u64,
}

impl Pace {
    /// `speed` is the `Speed` setting, a percentage. It scales both clocks.
    pub fn new(speed: u32) -> Pace {
        Pace {
            speed: speed.clamp(10, 400) as u64,
            started: None,
            last_pass: 0,
            fired: 0,
        }
    }

    /// Milliseconds from one pass to the next.
    pub fn pass_ms(&self) -> f64 {
        PASS_MS as f64 * 100.0 / self.speed as f64
    }

    /// The ticks of the software clock to run in front of the pass due at
    /// `now`, or `None` if it is not time yet. `now` can count from anywhere.
    pub fn due(&mut self, now: u64) -> Option<u32> {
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
