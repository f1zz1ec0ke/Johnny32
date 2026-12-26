# Johnny32

**Johnny Castaway**, the 1992 screensaver about a man stuck on a tiny desert
island, rebuilt to run on modern computers. It runs on Windows and on macOS.
On Linux it saves its pictures to files instead of opening a window.

| | | |
| :---: | :---: | :---: |
| ![Johnny climbing the palm](docs/screens/day.png) | ![the island at night](docs/screens/night.png) | ![a Christmas tree on the island](docs/screens/christmas.png) |
| Up the palm in the afternoon | The island at night | Christmas Day, and he has a tree |

This is a new program, written in Rust. It does not run the old one inside an
emulator. It reads the pictures, animations and sounds from the original
files, which belong to Sierra. You unpack those files on your own computer.

## Getting started

You build it yourself, using [Rust](https://rustup.rs), Python 3 and two
unpacking programs, `7z` and `upx`. The steps below show how to get them.

The original files are packed inside `johnnycastaway.exe`, which comes with
the code. `extract_original.py` unpacks them into a folder called `original`.

If you already have `RESOURCE.001`, `RESOURCE.MAP` and `SCRANTIC.EXE`, you can
put them in `original` yourself and skip that step. `SCRANTIC.EXE` holds the
sounds. Without it, everything still works but there is no sound.

### Windows

1. Install [Rust](https://rustup.rs), [Python](https://www.python.org),
   [7-Zip](https://www.7-zip.org) and [UPX](https://upx.github.io). Make sure
   the folders holding `7z.exe` and `upx.exe` are on your `PATH`.
2. Download the code from GitHub (**Code**, then **Download ZIP**) and unzip
   it. Open a terminal in that folder and run:

   ```sh
   py tools\extract_original.py
   cargo build --release --manifest-path johnny\Cargo.toml --bin johnny_scr
   ```

3. Find `johnny\target\release\johnny_scr.exe` and rename it to `Johnny.scr`.
4. Put it in a folder you want to keep, with `RESOURCE.001`, `RESOURCE.MAP`
   and `SCRANTIC.EXE` from `original` next to it.
5. Right-click `Johnny.scr` and choose **Install**.

If you have more than one screen, each one gets its own island.

### macOS

You need macOS 11 or later, and [Homebrew](https://brew.sh) for the unpacking
programs.

```sh
xcode-select --install
brew install p7zip upx python3
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"

git clone https://github.com/f1zz1ec0ke/Johnny32 && cd Johnny32
python3 tools/extract_original.py
bash mac/build.sh --install
```

Then open System Settings, find the screen savers and choose **Johnny
Castaway**. It may be at the end of the list, under Other. On macOS 26, screen
savers are under Wallpaper.

* **Options** lets you change the sound, clouds, waves, speed and the time his
  day starts.
* All your screens show the same island.
* The finished screensaver has the original files inside it, so please don't
  pass it on to other people.
* To remove it, delete `Johnny Castaway.saver` from `Library/Screen Savers` in
  your home folder.

### Linux

There is no Linux screensaver yet. This makes a series of pictures, which you
can turn into a video.

```sh
sudo apt install build-essential git curl p7zip-full upx-ucl python3
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"

git clone https://github.com/f1zz1ec0ke/Johnny32 && cd Johnny32
python3 tools/extract_original.py
cargo build --release --manifest-path johnny/Cargo.toml
./johnny/target/release/jcisland 600
```

The pictures go into a folder called `frames`. The `600` is how long to run:
18 is about one second. If you have `ffmpeg`, this makes the video:

```sh
ffmpeg -framerate 200/11 -i frames/island_%04d.png -pix_fmt yuv420p johnny.mp4
```

## Johnny's story

The story lasts eleven days, and they are real days. It moves on at most once
a day, after you have seen that day's part. If you miss a day, it waits for
you. After day eleven it starts again. Johnny also marks Halloween,
Christmas, New Year and St Patrick's Day.

His day is shorter than ours. Every eight hours it goes from morning to night
and back to morning. If his day starts at 9:00, it gets dark at 15:00 and
light again at 17:00.

Dates and times come from your computer's clock, in your own time zone.

## Settings

You can change the sound, clouds, waves, speed and the time his day starts.

* **On a Mac**, click **Options** next to the screen saver in System Settings.
* **On Windows**, click **Settings** in the Screen Saver window.

On Windows, you can also edit the settings by hand. They are in a text file
called `johnny.ini`, next to the screensaver:

```ini
[ScreenSaver.ScreenAntics]
StartTime=900     ; when his day starts: 900 is 9:00, 1330 is 13:30
Sounds=1          ; 1 is on, 0 is off
Background=1      ; the sea and sky. Off, the island is on black
Clouds=1
Waves=1
Speed=100         ; 50 is half speed, 200 is double
```

If Windows does not let the screensaver write in its own folder, it uses
`%APPDATA%\Johnny Castaway\johnny.ini` instead. Once that file exists, it is
the one to edit.

The same file remembers the story, in `Introduction`, `NumDays` and the three
`Current` lines. You can leave those alone.

If you still have `SCRANTIC.INI` from the original screensaver, copy it and
name the copy `johnny.ini`. Your settings and your place in the story will
carry over.

## Differences from the original

The aim is to do exactly what the 1992 program did. Three things are different
on purpose:

* **Clouds move.** The original has code to move them, but never runs it.
* **Johnny can walk one more route.** A mistake in the original means he never
  takes it.
* **There are no shells on the beach.** The original draws a starfish and two
  shells, but its own finished picture of the island does not have them.

To get the original behaviour back, set `JC_FAITHFUL=1` before you run it.

## Drawing your own artwork

The original pictures have 16 colours. You can replace any of them with your
own, in full colour.

1. Run `python3 tools/export_assets.py --art -o original/art`. This saves every
   picture as a PNG file.
2. Paint over the ones you want to change. Keep each picture the same size.
3. Delete the ones you did not change, if you like. The originals are used for
   anything missing.
4. Check your work:

   ```sh
   cargo run --release --manifest-path johnny/Cargo.toml --bin jcart
   ```

`jcisland` picks up the new pictures straight away. On a Mac, run
`mac/build.sh --install` again. On Windows, put the `art` folder next to the
screensaver.

## For programmers

The engine was written by reading the original program's machine code, and is
tested by running the original's own code and comparing the answers. The
details are in these notes:

* [docs/CHECKING.md](docs/CHECKING.md): how the port is tested, and what
  cannot be.
* [docs/ANALYSIS.md](docs/ANALYSIS.md): what is inside the download.
* [docs/FILE_FORMATS.md](docs/FILE_FORMATS.md): the original's file formats.
* [docs/SCHEDULER.md](docs/SCHEDULER.md): how it picks scenes, and how the
  story, the walking and the clock work.
* [docs/PRIOR_ART.md](docs/PRIOR_ART.md): other people's versions.

The code has no dependencies.

### Where things are

| | |
| --- | --- |
| `johnny/` | the engine, the command-line programs and the Windows screensaver |
| `mac/` | the macOS screensaver |
| `tools/` | Python and shell scripts to unpack, explore and test |
| `docs/` | the technical notes |
| `original/` | the unpacked original files. Not in git: they are Sierra's |

### Running parts of it

These are in `johnny/target/release/` once built. Add `--help` to see what a
program takes.

| | |
| --- | --- |
| `jcisland 600` | run the whole screensaver and save the pictures |
| `jcplay MISCGAG.ADS 1` | play one scene |
| `jcrender MJRAFT.TTM` | play one animation from a scene |
| `jcart` | check your own artwork |

These settings change how `jcisland` runs. Put them in front of the command,
as in `JC_DATE=1992-12-25 ./johnny/target/release/jcisland 600`.

| | |
| --- | --- |
| `JC_DATE=1992-12-25` | pretend it is this date |
| `JC_HHMM=1430` | pretend it is this time. Without it, the time moves on after every few scenes, so a short run shows a whole day |
| `JC_DAWN=900` | when his day starts. Only used with `JC_HHMM` |
| `JC_DAY=5` | start on this day of the story, 1 to 11 |
| `JC_SPEED=200` | run at this speed, in percent |
| `JC_INTRO=0` | how long the title stays up. 62 is about one second |
| `JC_FROM=1000`, `JC_TO=2000` | only save pictures between these times. 62 is about one second |
| `JC_NOWRITE=1` | do not save any pictures |
| `JC_CHECK=1` | check the drawing code as it runs |
| `JC_FAITHFUL=1` | behave exactly like the original |
| `JC_DATA=folder` | where the original files are |
| `JC_ART=folder` | where your own artwork is |
| `JC_CONFIG=file` | which settings file to use |

The Windows screensaver takes the usual options: `/s` runs it, `/c` opens
the settings window, and `/p` draws the small preview.

### Exploring the original

```sh
python3 tools/export_assets.py --sheets   # save every picture and script
python3 tools/scheduler.py                # list the scenes, story and holidays
python3 tools/scheduler.py --walk         # list the walking routes
python3 tools/art_manifest.py             # list the pictures by how often they appear
python3 tools/ne_info.py original/scrantic.exe
```

`ne_info.py` can also show the original's machine code with `--disasm`, which
needs `pip install capstone`.

### Testing

```sh
bash tools/check.sh       # everything, in about half an hour
bash mac/check.sh         # the finished Mac screensaver, on a Mac
```

On Windows, this runs the finished screensaver and checks it. It uses the
screen and keyboard for about half a minute:

```sh
powershell -ExecutionPolicy Bypass -File tools\check_windows.ps1
```

GitHub runs the quick Linux checks each time you push. The Mac and Windows
checks cost more, so they wait for you: open the **Actions** page, choose
**ci**, and press **Run workflow**. They also run for pull requests.

To build the Windows screensaver on Linux:

```sh
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
cargo build --release --manifest-path johnny/Cargo.toml --target x86_64-pc-windows-gnu --bin johnny_scr
```

It ends up in `johnny/target/x86_64-pc-windows-gnu/release/`.
