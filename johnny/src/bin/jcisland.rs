//! Let Johnny live on his island: the scheduler picking scenes, walking him
//! to them, and running them.
//!
//!     cargo run --release --bin jcisland -- 300
//!
//! Arguments: how many passes to run, eighteen to the second, and an optional
//! RNG seed.
//!
//! Settings come from `johnny.ini` (or `JC_CONFIG`), the same file the
//! screensaver reads. The rest are switches this tool needs and the
//! screensaver has no use for: `JC_NOWRITE=1` skips the PNG output,
//! `JC_FAITHFUL=1` restores the 1992 walk-router bug, `JC_HHMM=hhmm` pins the
//! wall clock instead of stepping a phase per queue (and `StartTime` or
//! `JC_DAWN` then says when the day begins), `JC_FROM`/`JC_TO` bound which
//! ticks of the 16ms clock get written, and `JC_DATE=YYYY-MM-DD` pins the
//! calendar so a holiday decoration can be seen without waiting for October.

use johnny::{director::Director, png, settings::Settings, tool};
use std::process::ExitCode;

const USAGE: &str = "usage: jcisland [passes] [seed]";

fn main() -> ExitCode {
    tool::help(USAGE);
    let mut args = std::env::args().skip(1);
    let passes: u32 = tool::number(args.next(), 300, USAGE);
    let seed: u64 = tool::number(args.next(), 0x15_1A2D, USAGE);

    let settings = Settings::load(&Settings::path()).with_env();
    if std::env::var_os("JC_DAY").is_some() && !(1..=11).contains(&settings.story_offered) {
        tool::stop("JC_DAY is a day of the story, 1 to 11");
    }
    let original = tool::original(&settings);
    let (archive, pack) = (&original.archive, &original.art);

    // Write only part of a long run: `JC_FROM`/`JC_TO` are tick numbers.
    let from: u32 = tool::number(std::env::var("JC_FROM").ok(), 0, "JC_FROM is a tick");
    let to: u32 = tool::number(std::env::var("JC_TO").ok(), u32::MAX, "JC_TO is a tick");
    let out = std::env::var_os("JC_NOWRITE").is_none().then(|| tool::frames("island"));
    if !pack.is_empty() {
        println!("art: {} frames from {}", pack.loaded, pack.root().display());
        for line in pack.rejected.iter().take(10) {
            println!("  rejected {line}");
        }
    }

    let mut d = Director::new(seed);
    d.configure(settings.clone());
    // `JC_DAY` starts on a given story day, to see the island as it is by
    // then -- mostly, to watch the raft get built. It has to be read here
    // rather than inferred from the settings: a real settings file sets the
    // story too, and taking that as "the user asked for a day" would clear
    // the calendar it came with.
    if std::env::var_os("JC_DAY").is_some() {
        d.date = 0;
    }
    // `JC_DATE=YYYY-MM-DD` pins the calendar, which is how you get a holiday
    // decoration without waiting for October.
    if let Ok(date) = std::env::var("JC_DATE") {
        let parts: Vec<i64> = date.split('-').filter_map(|p| p.parse().ok()).collect();
        let [y @ 1970..=9999, m @ 1..=12, dd @ 1..=31] = parts[..] else {
            tool::stop(&format!("JC_DATE={date} is not a date like 1992-12-25"));
        };
        d.date = johnny::director::days_from_civil(y, m as u32, dd as u32);
        d.story_date_reset();
    }
    // The shipped clock is the wall clock: half hours since the dawn the user
    // set. A test run is minutes long, so step the phase per queue instead and
    // let a long one walk through a whole day.
    d.clock = match std::env::var("JC_HHMM") {
        Ok(text) => {
            let hhmm = text.parse().ok().filter(|t: &u16| t / 100 < 24 && t % 100 < 60);
            let Some(hhmm) = hhmm else {
                tool::stop(&format!("JC_HHMM={text} is not a time like 1430"));
            };
            d.hhmm = Some(hhmm);
            johnny::director::Clock::Wall {
                dawn: settings.start_time,
            }
        }
        Err(_) => johnny::director::Clock::PerQueue,
    };
    let sounds = original.sounds();
    match sounds.as_ref() {
        Some(s) => println!("sounds: {} of {} found", s.count(), johnny::sound::LAST),
        None => println!("sounds: no SCRANTIC.EXE in {}", original.dir.display()),
    }
    let mut heard: std::collections::BTreeMap<u16, usize> = Default::default();
    let mut frame = 0usize;
    let mut written = 0usize;
    let mut logged = 0usize;
    let mut waves_max = 0usize;
    let mut waves_total = 0usize;
    let mut clouds_max = 0usize;
    let mut glints_max = 0usize;
    let mut active_max = 0usize;

    for _ in 0..passes {
        let drew = d.tick(archive);
        for id in d.take_sounds() {
            *heard.entry(id).or_insert(0) += 1;
        }
        waves_max = waves_max.max(d.wave_count());
        waves_total += d.wave_count();
        clouds_max = clouds_max.max(d.cloud_count());
        glints_max = glints_max.max(d.glint_count());
        active_max = active_max.max(d.active_count());
        while logged < d.log.len() {
            // Ticks and wall clock, so pacing can be read off the log.
            let t = d.ticks();
            let secs = johnny::director::seconds_at(t, settings.speed);
            println!("[{t:6} {secs:7.1}s] {}", d.log[logged]);
            logged += 1;
        }
        if let Some(out) = out.as_ref().filter(|_| drew && (from..=to).contains(&d.ticks())) {
            let path = out.join(format!("island_{written:04}.png"));
            written += 1;
            // Once artwork with its own colours is on screen the indexed
            // buffer is only an approximation of it, so dump what the screen
            // actually shows.
            let wrote = if pack.is_empty() {
                png::write_indexed(
                    &path,
                    d.stage.surface.width,
                    d.stage.surface.height,
                    &d.stage.surface.pixels,
                    d.stage.palette(),
                    None,
                )
            } else {
                png::write_rgb(
                    &path,
                    d.stage.surface.width,
                    d.stage.surface.height,
                    &d.stage.surface.colour,
                )
            };
            if let Err(e) = wrote {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
        if drew {
            frame += 1;
        }
    }

    println!(
        "\nwaves: {waves_max} at most, {:.1} on average; clouds: {clouds_max}, glints: {glints_max}, scenes at once: {active_max}",
        waves_total as f32 / passes.max(1) as f32
    );
    let played: usize = heard.values().sum();
    let silent: Vec<u16> = heard
        .keys()
        .copied()
        .filter(|id| sounds.as_ref().is_none_or(|s| s.wave(*id).is_none()))
        .collect();
    println!(
        "sounds: {played} played, {} distinct{}",
        heard.len(),
        if silent.is_empty() {
            String::new()
        } else {
            format!(" ({silent:?} have no resource)")
        }
    );
    println!(
        "{frame} frames in {:.1}s, day {}, phase {} ({}), Johnny at {:?}",
        johnny::director::seconds_at(d.ticks(), settings.speed),
        d.day,
        d.phase,
        if d.is_night() { "night" } else { "day" },
        d.position
    );
    let mut ok = true;
    if std::env::var_os("JC_CHECK").is_some() {
        if d.complaints.is_empty() {
            println!("repaint check: clean");
        } else {
            println!("repaint check: {} complaints", d.complaints.len());
            for line in d.complaints.iter().take(20) {
                println!("  {line}");
            }
            ok = false;
        }
    }
    if !d.ads_todo.is_empty() {
        println!("ADS opcodes not implemented:");
        for (op, n) in &d.ads_todo {
            println!("  {op:04X}  x{n}");
        }
    }
    if !d.stage.todo_seen.is_empty() {
        println!("TTM opcodes not implemented:");
        for (op, n) in &d.stage.todo_seen {
            println!("  {op:04X}  x{n}");
        }
    }
    // A check that cannot fail the run is not a check: `tools/check.sh` reads
    // the exit status.
    if ok && d.ads_todo.is_empty() && d.stage.todo_seen.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
