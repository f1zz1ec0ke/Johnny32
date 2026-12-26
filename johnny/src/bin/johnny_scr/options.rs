//! The settings window, which Windows opens for the Settings button.
//!
//! The same five options as on macOS. The rest of `johnny.ini` belongs to the
//! story, or to people who edit it by hand.

use crate::win::*;
use johnny::settings::Settings;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};

const IDOK: u16 = 1;
const IDCANCEL: u16 = 2;
const SOUNDS: u16 = 101;
const CLOUDS: u16 = 102;
const WAVES: u16 = 103;
const DAWN: u16 = 104;
const SPEED: u16 = 105;
const LABEL: u16 = 0xFFFF;

const WM_INITDIALOG: u32 = 0x0110;
const WM_COMMAND: u32 = 0x0111;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETITEMDATA: u32 = 0x0150;
const CB_SETITEMDATA: u32 = 0x0151;
const DTM_GETSYSTEMTIME: u32 = 0x1001;
const DTM_SETSYSTEMTIME: u32 = 0x1002;
const DTM_SETFORMATW: u32 = 0x1032;

const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const DS_MODALFRAME: u32 = 0x80;
const DS_SETFONT: u32 = 0x40;
const DS_CENTER: u32 = 0x0800;
const BS_DEFPUSHBUTTON: u32 = 1;
const BS_AUTOCHECKBOX: u32 = 3;
const CBS_DROPDOWNLIST: u32 = 3;
const DTS_TIMEFORMAT: u32 = 9;

/// The classes a template can name by number.
const BUTTON: u16 = 0x0080;
const STATIC: u16 = 0x0082;
const COMBOBOX: u16 = 0x0085;

const LOCALE_USER_DEFAULT: u32 = 0x0400;
const LOCALE_SSHORTTIME: u32 = 0x0079;

const ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID: u32 = 0x04;
const ACTCTX_FLAG_RESOURCE_NAME_VALID: u32 = 0x08;

#[repr(C)]
struct ACTCTXW {
    cbSize: u32,
    dwFlags: u32,
    lpSource: *const u16,
    wProcessorArchitecture: u16,
    wLangId: u16,
    lpAssemblyDirectory: *const u16,
    lpResourceName: *const u16,
    lpApplicationName: *const u16,
    hModule: HINSTANCE,
}

#[repr(C)]
#[derive(Default)]
struct SYSTEMTIME {
    wYear: u16,
    wMonth: u16,
    wDayOfWeek: u16,
    wDay: u16,
    wHour: u16,
    wMinute: u16,
    wSecond: u16,
    wMilliseconds: u16,
}

#[repr(C)]
struct INITCOMMONCONTROLSEX {
    dwSize: u32,
    dwICC: u32,
}
const ICC_DATE_CLASSES: u32 = 0x0100;

type DLGPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize;

#[link(name = "user32")]
extern "system" {
    fn DialogBoxIndirectParamW(
        instance: HINSTANCE,
        template: *const u32,
        parent: HWND,
        proc: DLGPROC,
        param: LPARAM,
    ) -> isize;
    fn EndDialog(dialog: HWND, result: isize) -> i32;
    fn SendDlgItemMessageW(dialog: HWND, id: i32, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateActCtxW(context: *const ACTCTXW) -> HANDLE;
    fn ActivateActCtx(context: HANDLE, cookie: *mut usize) -> i32;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn GetLocaleInfoW(locale: u32, kind: u32, buffer: *mut u16, size: i32) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(what: *const INITCOMMONCONTROLSEX) -> i32;
}

struct Window<'a> {
    settings: Settings,
    config: &'a Path,
}

/// The one window, for its procedure to find.
static WINDOW: AtomicPtr<Window> = AtomicPtr::new(std::ptr::null_mut());

/// Show the window and wait for it. `parent` may be null.
pub fn show(parent: HWND, config: &Path) {
    let mut window = Window {
        settings: Settings::load(config),
        config,
    };
    WINDOW.store((&mut window as *mut Window).cast(), Ordering::Relaxed);
    unsafe {
        use_todays_controls();
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: core::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_DATE_CLASSES,
        });
        DialogBoxIndirectParamW(
            GetModuleHandleW(std::ptr::null()),
            template().as_ptr(),
            parent,
            procedure,
            0,
        );
    }
}

/// A program gets the look of Windows 95 unless a manifest in it says
/// otherwise, and putting one in takes a resource compiler. `shell32.dll` has
/// one that says it (resource 124), and any program may borrow it. If that
/// ever stops working, the window is old-fashioned and works the same.
unsafe fn use_todays_controls() {
    let mut folder = [0u16; 260];
    if GetSystemDirectoryW(folder.as_mut_ptr(), folder.len() as u32) == 0 {
        return;
    }
    let source = wide("shell32.dll");
    let context = CreateActCtxW(&ACTCTXW {
        cbSize: core::mem::size_of::<ACTCTXW>() as u32,
        dwFlags: ACTCTX_FLAG_RESOURCE_NAME_VALID | ACTCTX_FLAG_ASSEMBLY_DIRECTORY_VALID,
        lpSource: source.as_ptr(),
        wProcessorArchitecture: 0,
        wLangId: 0,
        lpAssemblyDirectory: folder.as_ptr(),
        lpResourceName: 124 as *const u16,
        lpApplicationName: std::ptr::null(),
        hModule: std::ptr::null_mut(),
    });
    if context as isize != -1 {
        let mut cookie = 0;
        ActivateActCtx(context, &mut cookie);
    }
}

/// The window as a `DLGTEMPLATE`, in dialog units: about a quarter of a
/// letter across and an eighth down, so it grows with the font.
fn template() -> Vec<u32> {
    let mut t = Template::new("Johnny Castaway", 200, 134);
    let (check, tab) = (BS_AUTOCHECKBOX | WS_TABSTOP, WS_TABSTOP);
    t.add(BUTTON, "&Sound effects", check, SOUNDS, [92, 10, 100, 10]);
    t.add(BUTTON, "&Clouds", check, CLOUDS, [92, 24, 100, 10]);
    t.add(BUTTON, "&Waves", check, WAVES, [92, 38, 100, 10]);
    t.add(STATIC, "&Johnny's day begins at:", 0, LABEL, [8, 56, 82, 8]);
    t.add_named("SysDateTimePick32", DTS_TIMEFORMAT | tab, DAWN, [92, 54, 60, 13]);
    let note = "His day is eight hours long, and the last two are night.";
    t.add(STATIC, note, 0, LABEL, [8, 72, 186, 8]);
    t.add(STATIC, "S&peed:", 0, LABEL, [8, 90, 82, 8]);
    // The height is the list's, dropped down.
    let list = CBS_DROPDOWNLIST | WS_VSCROLL | tab;
    t.add(COMBOBOX, "", list, SPEED, [92, 88, 60, 120]);
    t.add(BUTTON, "OK", BS_DEFPUSHBUTTON | tab, IDOK, [88, 113, 50, 14]);
    t.add(BUTTON, "Cancel", tab, IDCANCEL, [142, 113, 50, 14]);
    t.finish()
}

struct Template {
    words: Vec<u16>,
    count: u16,
}

impl Template {
    fn new(title: &str, w: u16, h: u16) -> Template {
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME | DS_SETFONT | DS_CENTER;
        let mut t = Template {
            words: Vec::new(),
            count: 0,
        };
        t.long(style);
        t.long(0);
        // How many controls, filled in at the end; the place and the size; no
        // menu; the ordinary class.
        t.words.extend([0, 0, 0, w, h, 0, 0]);
        t.words.extend(wide(title));
        t.words.push(9);
        t.words.extend(wide("Segoe UI"));
        t
    }

    fn long(&mut self, value: u32) {
        self.words.extend([value as u16, (value >> 16) as u16]);
    }

    fn add(&mut self, class: u16, text: &str, style: u32, id: u16, place: [u16; 4]) {
        self.control(&[0xFFFF, class], text, style, id, place);
    }

    fn add_named(&mut self, class: &str, style: u32, id: u16, place: [u16; 4]) {
        self.control(&wide(class), "", style, id, place);
    }

    fn control(&mut self, class: &[u16], text: &str, style: u32, id: u16, place: [u16; 4]) {
        self.align();
        self.long(style | WS_CHILD | WS_VISIBLE);
        self.long(0);
        self.words.extend(place);
        self.words.push(id);
        self.words.extend(class);
        self.words.extend(wide(text));
        self.words.push(0);
        self.count += 1;
    }

    /// Every control starts on a multiple of four bytes, as the template does.
    fn align(&mut self) {
        if self.words.len() % 2 == 1 {
            self.words.push(0);
        }
    }

    fn finish(mut self) -> Vec<u32> {
        self.align();
        self.words[4] = self.count;
        self.words
            .chunks(2)
            .map(|w| w[0] as u32 | (w[1] as u32) << 16)
            .collect()
    }
}

unsafe extern "system" fn procedure(dialog: HWND, msg: u32, w: WPARAM, _: LPARAM) -> isize {
    let window = &mut *WINDOW.load(Ordering::Relaxed);
    match (msg, w as u16) {
        (WM_INITDIALOG, _) => {
            fill(dialog, &window.settings);
            SetForegroundWindow(dialog);
            1
        }
        (WM_COMMAND, IDOK) => {
            read(dialog, &mut window.settings);
            let spare = Settings::own_path();
            if let Err(e) = window.settings.save_or(window.config, spare.as_deref()) {
                let at = window.config.display();
                let text = format!("The settings could not be saved in {at}.\r\n\r\n{e}");
                MessageBoxW(
                    dialog,
                    wide(&text).as_ptr(),
                    wide("Johnny Castaway").as_ptr(),
                    MB_OK | MB_ICONWARNING,
                );
                return 1;
            }
            EndDialog(dialog, 1);
            1
        }
        // Escape and the cross in the corner come here as well.
        (WM_COMMAND, IDCANCEL) => {
            EndDialog(dialog, 0);
            1
        }
        _ => 0,
    }
}

unsafe fn fill(dialog: HWND, s: &Settings) {
    let send = |id: u16, msg, w, l| SendDlgItemMessageW(dialog, id as i32, msg, w, l);
    for (id, on) in [(SOUNDS, s.sounds), (CLOUDS, s.clouds), (WAVES, s.waves)] {
        send(id, BM_SETCHECK, on as WPARAM, 0);
    }

    // The way this user writes the time, without the seconds.
    let mut format = [0u16; 80];
    let size = format.len() as i32;
    if GetLocaleInfoW(LOCALE_USER_DEFAULT, LOCALE_SSHORTTIME, format.as_mut_ptr(), size) > 0 {
        send(DAWN, DTM_SETFORMATW, 0, format.as_ptr() as LPARAM);
    }
    // It wants a whole date; any will do.
    let dawn = SYSTEMTIME {
        wYear: 2001,
        wMonth: 1,
        wDay: 1,
        wHour: (s.start_time / 100).min(23),
        wMinute: (s.start_time % 100).min(59),
        ..Default::default()
    };
    send(DAWN, DTM_SETSYSTEMTIME, 0, &dawn as *const _ as LPARAM);

    // The usual speeds, and whatever the file has if it is not one of them.
    let mut speeds = vec![25, 50, 75, 100, 125, 150, 200, s.speed];
    speeds.sort_unstable();
    speeds.dedup();
    for speed in speeds {
        let text = wide(&format!("{speed}%"));
        let at = send(SPEED, CB_ADDSTRING, 0, text.as_ptr() as LPARAM) as WPARAM;
        send(SPEED, CB_SETITEMDATA, at, speed as LPARAM);
        if speed == s.speed {
            send(SPEED, CB_SETCURSEL, at, 0);
        }
    }
}

unsafe fn read(dialog: HWND, s: &mut Settings) {
    let send = |id: u16, msg, w, l| SendDlgItemMessageW(dialog, id as i32, msg, w, l);
    s.sounds = send(SOUNDS, BM_GETCHECK, 0, 0) == 1;
    s.clouds = send(CLOUDS, BM_GETCHECK, 0, 0) == 1;
    s.waves = send(WAVES, BM_GETCHECK, 0, 0) == 1;
    let mut dawn = SYSTEMTIME::default();
    if send(DAWN, DTM_GETSYSTEMTIME, 0, &mut dawn as *mut _ as LPARAM) == 0 {
        s.start_time = dawn.wHour * 100 + dawn.wMinute;
    }
    let at = send(SPEED, CB_GETCURSEL, 0, 0);
    if at >= 0 {
        s.speed = send(SPEED, CB_GETITEMDATA, at as WPARAM, 0) as u32;
    }
}
