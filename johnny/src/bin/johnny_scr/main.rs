//! The Windows screensaver shell.
//!
//! Build a `.scr` and Windows will run it with one of the standard arguments:
//!
//! * `/s` — full screen, the actual screensaver
//! * `/p <HWND>` — draw into the little preview pane in the settings dialog
//! * `/c[:<HWND>]` — show the settings window, see `options`
//!
//! Rename the resulting `johnny_scr.exe` to `Johnny.scr`, drop it in
//! `C:\Windows\System32`, and put `RESOURCE.001` and `RESOURCE.MAP` from your
//! own copy of the original beside it (or point `JC_DATA` at them). Put
//! `SCRANTIC.EXE` there too and you get the sound effects, which live in its
//! resource table rather than in the archive.
//!
//! Everything below the shell is platform independent; this file is the only
//! Windows-specific part of the port.

// A screensaver has no console. Without this a window flashes up behind it
// every time Windows starts one.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "johnny_scr is the Windows screensaver shell.\n\
         Build it with: cargo build --release --target x86_64-pc-windows-gnu\n\
         On other platforms use jcisland, which renders frames to PNG."
    );
}

#[cfg(windows)]
fn main() {
    windows_main();
}

#[cfg(windows)]
#[allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]
mod options;

#[cfg(windows)]
mod win {
    // The names are the SDK's, deliberately, so that this file can be read
    // next to the Win32 documentation.
    #![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

    pub type HANDLE = *mut core::ffi::c_void;
    pub type HWND = HANDLE;
    pub type HDC = HANDLE;
    pub type HINSTANCE = HANDLE;
    pub type LRESULT = isize;
    pub type LPARAM = isize;
    pub type WPARAM = usize;

    pub const WS_POPUP: u32 = 0x8000_0000;
    pub const WS_VISIBLE: u32 = 0x1000_0000;
    pub const WS_CHILD: u32 = 0x4000_0000;
    pub const WS_EX_TOPMOST: u32 = 0x0000_0008;

    pub const WM_DESTROY: u32 = 0x0002;
    pub const WM_CLOSE: u32 = 0x0010;
    pub const WM_ERASEBKGND: u32 = 0x0014;
    pub const WM_PAINT: u32 = 0x000F;
    pub const WM_KEYDOWN: u32 = 0x0100;
    pub const WM_SYSKEYDOWN: u32 = 0x0104;
    pub const WM_MOUSEMOVE: u32 = 0x0200;
    pub const WM_LBUTTONDOWN: u32 = 0x0201;
    pub const WM_RBUTTONDOWN: u32 = 0x0204;
    pub const WM_MBUTTONDOWN: u32 = 0x0207;
    pub const WM_MOUSEWHEEL: u32 = 0x020A;

    pub const PM_REMOVE: u32 = 0x0001;
    pub const SM_XVIRTUALSCREEN: i32 = 76;
    pub const SM_YVIRTUALSCREEN: i32 = 77;
    pub const SM_CXVIRTUALSCREEN: i32 = 78;
    pub const SM_CYVIRTUALSCREEN: i32 = 79;

    pub const DIB_RGB_COLORS: u32 = 0;
    pub const SRCCOPY: u32 = 0x00CC_0020;
    pub const BLACKNESS: u32 = 0x0000_0042;
    pub const LOGPIXELSX: i32 = 88;

    /// `MAKEINTRESOURCE(32512)`.
    pub const IDC_ARROW: usize = 32512;

    pub const MB_OK: u32 = 0x0000_0000;
    pub const MB_ICONWARNING: u32 = 0x0000_0030;
    pub const MB_ICONINFORMATION: u32 = 0x0000_0040;

    #[repr(C)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    pub struct MSG {
        pub hwnd: HWND,
        pub message: u32,
        pub wParam: WPARAM,
        pub lParam: LPARAM,
        pub time: u32,
        pub pt: POINT,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    pub struct WNDCLASSW {
        pub style: u32,
        pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
        pub cbClsExtra: i32,
        pub cbWndExtra: i32,
        pub hInstance: HINSTANCE,
        pub hIcon: HANDLE,
        pub hCursor: HANDLE,
        pub hbrBackground: HANDLE,
        pub lpszMenuName: *const u16,
        pub lpszClassName: *const u16,
    }

    #[repr(C)]
    pub struct BITMAPINFOHEADER {
        pub biSize: u32,
        pub biWidth: i32,
        pub biHeight: i32,
        pub biPlanes: u16,
        pub biBitCount: u16,
        pub biCompression: u32,
        pub biSizeImage: u32,
        pub biXPelsPerMeter: i32,
        pub biYPelsPerMeter: i32,
        pub biClrUsed: u32,
        pub biClrImportant: u32,
    }

    /// A BITMAPINFO with its 256-entry palette inline.
    #[repr(C)]
    pub struct BITMAPINFO256 {
        pub header: BITMAPINFOHEADER,
        pub colors: [u32; 256],
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn RegisterClassW(class: *const WNDCLASSW) -> u16;
        pub fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            window: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: HWND,
            menu: HANDLE,
            instance: HINSTANCE,
            param: *mut core::ffi::c_void,
        ) -> HWND;
        pub fn DefWindowProcW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
        pub fn PostQuitMessage(code: i32);
        pub fn DestroyWindow(hwnd: HWND) -> i32;
        pub fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32, remove: u32) -> i32;
        pub fn TranslateMessage(msg: *const MSG) -> i32;
        pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
        pub fn GetDC(hwnd: HWND) -> HDC;
        pub fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
        pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> i32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn ShowCursor(show: i32) -> i32;
        pub fn GetCursorPos(p: *mut POINT) -> i32;
        pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: u32) -> i32;
        pub fn LoadCursorW(instance: HINSTANCE, name: *const u16) -> HANDLE;
        pub fn SetForegroundWindow(hwnd: HWND) -> i32;
        pub fn SetFocus(hwnd: HWND) -> HWND;
        pub fn IsWindow(hwnd: HWND) -> i32;
        pub fn EnumDisplayMonitors(
            dc: HDC,
            clip: *const RECT,
            proc: MonitorEnumProc,
            data: isize,
        ) -> i32;
    }

    /// `SND_ASYNC | SND_NODEFAULT | SND_MEMORY`, which is the 7 the original
    /// passes at `seg5:0x00F7`.
    pub const SND_FLAGS: u32 = 0x0001 | 0x0002 | 0x0004;

    #[link(name = "winmm")]
    extern "system" {
        pub fn sndPlaySoundW(sound: *const core::ffi::c_void, flags: u32) -> i32;
    }

    pub type HMONITOR = *mut core::ffi::c_void;
    pub type MonitorEnumProc =
        unsafe extern "system" fn(HMONITOR, HDC, *mut RECT, isize) -> i32;

    #[link(name = "gdi32")]
    extern "system" {
        pub fn StretchDIBits(
            dc: HDC,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            bits: *const core::ffi::c_void,
            info: *const BITMAPINFO256,
            usage: u32,
            rop: u32,
        ) -> i32;
        pub fn GetDeviceCaps(dc: HDC, index: i32) -> i32;
        pub fn PatBlt(dc: HDC, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
        pub fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *mut core::ffi::c_void;
        pub fn GetTickCount64() -> u64;
        pub fn Sleep(ms: u32);
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
fn windows_main() {
    use johnny::clock::{Local, Pace};
    use johnny::settings::{Settings, StoryKeeper};
    use std::path::Path;
    use johnny::director::Director;
    use johnny::enlarge::Enlarger;
    use johnny::original::{folder, Original};
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
    use win::*;

    /// Ask for the real pixels of the screen. A program that does not is told
    /// that a high-resolution one is smaller than it is, and Windows then
    /// stretches what it draws, which blurs it. This has to come before any
    /// window.
    ///
    /// The newer functions are looked up, because Windows 7 and 8 do not have
    /// them.
    unsafe fn use_real_pixels(preview: Option<HWND>) {
        type OfWindow = unsafe extern "system" fn(HWND) -> HANDLE;
        type SetThread = unsafe extern "system" fn(HANDLE) -> HANDLE;
        type SetProcess = unsafe extern "system" fn(HANDLE) -> i32;
        type SetOld = unsafe extern "system" fn() -> i32;
        /// `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`.
        const EVERY_MONITOR: HANDLE = -4isize as HANDLE;

        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        let find = |name: &core::ffi::CStr| GetProcAddress(user32, name.as_ptr().cast());

        if let Some(parent) = preview {
            // The little window goes inside another program's, and the two
            // have to measure the same way.
            let of = find(c"GetWindowDpiAwarenessContext");
            let set = find(c"SetThreadDpiAwarenessContext");
            if !of.is_null() && !set.is_null() {
                let of: OfWindow = core::mem::transmute(of);
                let set: SetThread = core::mem::transmute(set);
                set(of(parent));
                return;
            }
        } else {
            let set = find(c"SetProcessDpiAwarenessContext");
            if !set.is_null() {
                let set: SetProcess = core::mem::transmute(set);
                if set(EVERY_MONITOR) != 0 {
                    return;
                }
            }
        }
        let set = find(c"SetProcessDPIAware");
        if !set.is_null() {
            let set: SetOld = core::mem::transmute(set);
            set();
        }
    }

    /// Collect one monitor's rectangle. `EnumDisplayMonitors` hands the callback
    /// an `LPARAM` of our choosing, which is where the `Vec` comes from.
    unsafe extern "system" fn collect_monitor(
        _monitor: HMONITOR,
        _dc: HDC,
        rect: *mut RECT,
        data: isize,
    ) -> i32 {
        if !rect.is_null() && data != 0 {
            let out = &mut *(data as *mut Vec<RECT>);
            out.push(*rect);
        }
        1
    }

    /// The largest `sw` x `sh` rectangle that fits inside `dst`, centred, with the
    /// proportions kept. Three monitors then get three islands rather than one
    /// island smeared across all three.
    fn fit(dst: RECT, sw: i32, sh: i32) -> (i32, i32, i32, i32) {
        let (w, h) = (dst.right - dst.left, dst.bottom - dst.top);
        if w <= 0 || h <= 0 || sw <= 0 || sh <= 0 {
            return (dst.left, dst.top, w.max(0), h.max(0));
        }
        // Widest first: if the full width is too tall to fit, go by height.
        let by_width = w as i64 * sh as i64 / sw as i64;
        if by_width <= h as i64 {
            let fh = by_width as i32;
            (dst.left, dst.top + (h - fh) / 2, w, fh)
        } else {
            let fw = (h as i64 * sw as i64 / sh as i64) as i32;
            (dst.left + (w - fw) / 2, dst.top, fw, h)
        }
    }

    /// Set by the window procedure when the user wants out.
    static QUIT: AtomicBool = AtomicBool::new(false);
    /// Where the cursor was when we started, so that the spurious
    /// WM_MOUSEMOVE Windows sends as the window appears under the pointer
    /// does not dismiss the saver instantly.
    static START_X: AtomicI32 = AtomicI32::new(0);
    static START_Y: AtomicI32 = AtomicI32::new(0);
    /// How far it may stray from there, in pixels: four, or as many as look
    /// like four on a high-resolution screen.
    static SLACK: AtomicI32 = AtomicI32::new(4);
    static IS_PREVIEW: AtomicBool = AtomicBool::new(false);
    /// The letterbox around each island needs painting. Only when something
    /// has damaged it: painting it every frame would flicker, since the blit
    /// that follows covers the island but not the bars.
    static LETTERBOX: AtomicBool = AtomicBool::new(true);

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1, // we paint every frame; do not flicker
            WM_PAINT => {
                // Something uncovered us. The picture may be a still one, and
                // the bars around it are otherwise painted only once.
                LETTERBOX.store(true, Ordering::Relaxed);
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_CLOSE => {
                QUIT.store(true, Ordering::Relaxed);
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
            | WM_MOUSEWHEEL => {
                if !IS_PREVIEW.load(Ordering::Relaxed) {
                    QUIT.store(true, Ordering::Relaxed);
                }
                0
            }
            WM_MOUSEMOVE => {
                if !IS_PREVIEW.load(Ordering::Relaxed) {
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    let dx = p.x - START_X.load(Ordering::Relaxed);
                    let dy = p.y - START_Y.load(Ordering::Relaxed);
                    let slack = SLACK.load(Ordering::Relaxed);
                    if dx * dx + dy * dy > slack * slack {
                        QUIT.store(true, Ordering::Relaxed);
                    }
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }

    // ---- arguments -------------------------------------------------------
    #[derive(PartialEq)]
    enum Mode {
        Saver,
        Preview(HWND),
        Config(HWND),
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = args
        .first()
        .map(|a| a.trim_start_matches(['/', '-']).to_ascii_lowercase())
        .unwrap_or_default();
    let parent_hwnd = |s: &str| -> HWND {
        // The handle may arrive as "/p 12345", "/p:12345" or in hex.
        let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
        digits.parse::<usize>().unwrap_or(0) as HWND
    };
    let parent = match flag.get(1..) {
        Some(rest) if !rest.is_empty() => parent_hwnd(rest),
        _ => parent_hwnd(args.get(1).map_or("", |a| a)),
    };
    let mode = if flag.starts_with('p') {
        if parent.is_null() {
            // A preview request we cannot honour. Falling through to the
            // full-screen arm here would blank the whole desktop from the
            // settings dialog, which is a memorable way to fail.
            return;
        }
        Mode::Preview(parent)
    } else if flag.starts_with('c') || flag.is_empty() {
        // The dialog Settings was pressed in, which the window belongs over.
        let parent = if unsafe { IsWindow(parent) } != 0 { parent } else { std::ptr::null_mut() };
        Mode::Config(parent)
    } else {
        Mode::Saver
    };
    unsafe {
        use_real_pixels(match mode {
            Mode::Preview(parent) => Some(parent),
            _ => None,
        });
    }

    let say = |text: &str| unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("Johnny Castaway").as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    };

    let config = Settings::path();
    if let Mode::Config(parent) = mode {
        options::show(parent, &config);
        return;
    }

    // ---- data ------------------------------------------------------------
    // Look beside the executable, not in the working directory. Windows runs
    // a .scr from System32 with a working directory of its own choosing, so
    // "put the data files next to it" only means anything if we resolve
    // against the binary's own path.
    let settings = Settings::load(&config).with_env();
    let beside = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| ".".into());
    let original = match Original::open(&folder(&settings, &beside)) {
        Ok(o) => o,
        Err(e) => {
            say(&format!(
                "{e}\r\n\r\n\
                 Copy RESOURCE.001 and RESOURCE.MAP from your own copy of \
                 Johnny Castaway next to this screensaver, or set JC_DATA."
            ));
            return;
        }
    };
    // `seg5:0x000F` checks the `Sounds` setting before the loader runs at
    // all, so off means the WAVs are never even looked for. The preview pane
    // is silent too: nobody picking a screensaver asked to hear it.
    let sounds = (settings.sounds && mode == Mode::Saver)
        .then(|| original.sounds())
        .flatten();

    // ---- window ----------------------------------------------------------
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class_name = wide("JohnnyCastawaySaver");
        // IDC_ARROW is MAKEINTRESOURCE(32512): the integer cast to a
        // pointer, not a string containing that code point.
        let arrow = IDC_ARROW as *const u16;
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), arrow),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&class);

        let (hwnd, preview) = match mode {
            Mode::Preview(parent) => {
                IS_PREVIEW.store(true, Ordering::Relaxed);
                let mut r = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(parent, &mut r);
                let h = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    r.right - r.left,
                    r.bottom - r.top,
                    parent,
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null_mut(),
                );
                (h, true)
            }
            _ => {
                // Cover the whole virtual desktop, so multiple monitors are
                // one continuous island rather than one saver per screen.
                let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
                let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
                let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                let mut start = POINT { x: 0, y: 0 };
                GetCursorPos(&mut start);
                START_X.store(start.x, Ordering::Relaxed);
                START_Y.store(start.y, Ordering::Relaxed);
                ShowCursor(0);
                let h = CreateWindowExW(
                    WS_EX_TOPMOST,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    WS_POPUP | WS_VISIBLE,
                    x,
                    y,
                    w,
                    h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null_mut(),
                );
                (h, false)
            }
        };
        if hwnd.is_null() {
            return;
        }
        if !preview {
            // Without the foreground, a top-most popup receives no keyboard
            // input and a key press would not dismiss the saver.
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }

        // Where to draw. The window spans the whole virtual desktop, so
        // stretching one surface across it distorts the island and splits it
        // over the bezels. Draw one copy per monitor instead, in that
        // monitor's own client-relative rectangle.
        let mut panes: Vec<RECT> = Vec::new();
        if !preview {
            let origin = (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
            );
            let mut screens: Vec<RECT> = Vec::new();
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                collect_monitor,
                &mut screens as *mut _ as isize,
            );
            panes = screens
                .into_iter()
                .map(|m| RECT {
                    left: m.left - origin.0,
                    top: m.top - origin.1,
                    right: m.right - origin.0,
                    bottom: m.bottom - origin.1,
                })
                .collect();
            // Black it out now rather than on the first drawn frame, so the
            // desktop does not show through the moment the window appears.
            let dc = GetDC(hwnd);
            SLACK.store(4 * GetDeviceCaps(dc, LOGPIXELSX).max(96) / 96, Ordering::Relaxed);
            PatBlt(
                dc,
                0,
                0,
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
                BLACKNESS,
            );
            ReleaseDC(hwnd, dc);
        }
        if panes.is_empty() {
            // A preview pane, or no monitors enumerated.
            let mut client = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(hwnd, &mut client);
            panes.push(client);
        }
        let (sw, sh) = (
            johnny::render::SCREEN_W as usize,
            johnny::render::SCREEN_H as usize,
        );
        let mut islands: Vec<(i32, i32, Enlarger)> = panes
            .iter()
            .map(|pane| {
                let (x, y, w, h) = fit(*pane, sw as i32, sh as i32);
                (x, y, Enlarger::new((sw, sh), (w as usize, h as usize)))
            })
            .collect();

        // ---- engine ------------------------------------------------------
        let mut director = Director::new(GetTickCount64());
        let mut pace = Pace::new(settings.speed);
        director.configure(settings);
        // An eleven-day story is only eleven days long if it survives the
        // screen coming back on. Not the preview's: it is not being watched.
        let mut keeper = (!preview).then(|| {
            StoryKeeper::new(config, Settings::own_path(), director.story_snapshot())
        });
        let mut info = BITMAPINFO256 {
            header: BITMAPINFOHEADER {
                biSize: core::mem::size_of::<BITMAPINFOHEADER>() as u32,
                // Filled in for each blit.
                biWidth: 0,
                biHeight: 0,
                biPlanes: 1,
                // 32bpp, so artwork that has more than sixteen colours can
                // reach the screen. `Surface::colour` holds `0x00RRGGBB`,
                // which is B, G, R, 0 in memory -- what BI_RGB wants.
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 256,
                biClrImportant: 256,
            },
            colors: [0; 256],
        };

        let mut msg: MSG = core::mem::zeroed();

        while !QUIT.load(Ordering::Relaxed) {
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if QUIT.load(Ordering::Relaxed) {
                break;
            }
            // The settings dialog closes without telling us; if the parent
            // pane has gone, so should we, or preview processes pile up.
            if let Mode::Preview(parent) = mode {
                if IsWindow(parent) == 0 {
                    break;
                }
            }

            // The engine's two clocks, on the one wall clock: a dispatcher
            // pass every `PASS_MS`, and the software clock caught up on.
            let Some(fires) = pace.due(GetTickCount64()) else {
                Sleep(1);
                continue;
            };
            // The user's time and date, and asked every pass: a screensaver
            // is often still up at midnight, when the story moves on.
            let local = Local::now();
            director.hhmm = Some(local.hhmm());
            director.date = local.days();
            let drew = director.pass(&original.archive, fires);
            // The log is for the tools, and would only grow.
            director.log.clear();
            if let Some(keeper) = &mut keeper {
                keeper.keep(director.story_snapshot());
            }
            // `seg5:0x00BA`, with the flags it passes: asynchronous, from
            // memory, and no fallback beep for an id that has no resource.
            // `sndPlaySound` stops whatever is playing, so the island makes
            // one noise at a time the way it always did.
            for id in director.take_sounds() {
                if let Some(wave) = sounds.as_ref().and_then(|s| s.wave(id)) {
                    sndPlaySoundW(wave.as_ptr() as *const _, SND_FLAGS);
                }
            }

            if !drew && !LETTERBOX.load(Ordering::Relaxed) {
                continue;
            }

            let dc = GetDC(hwnd);
            let everything = LETTERBOX.swap(false, Ordering::Relaxed);
            if everything {
                let mut client = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut client);
                PatBlt(
                    dc,
                    0,
                    0,
                    client.right - client.left,
                    client.bottom - client.top,
                    BLACKNESS,
                );
            }
            for (x, y, island) in &mut islands {
                let mut lines = island.draw(&director.stage.surface.colour);
                if everything {
                    lines = 0..island.height;
                }
                if lines.is_empty() {
                    continue;
                }
                let (w, h) = (island.width as i32, lines.len() as i32);
                info.header.biWidth = w;
                // Negative height: the picture is top-down.
                info.header.biHeight = -h;
                StretchDIBits(
                    dc,
                    *x,
                    *y + lines.start as i32,
                    w,
                    h,
                    0,
                    0,
                    w,
                    h,
                    island.pixels[lines.start * island.width..].as_ptr() as *const _,
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
            ReleaseDC(hwnd, dc);
        }

        // Stop whatever is playing before the buffers go out of scope:
        // `SND_MEMORY` means Windows is still reading them.
        sndPlaySoundW(std::ptr::null(), 0);

        if !preview {
            ShowCursor(1);
        }
        DestroyWindow(hwnd);
    }
}
