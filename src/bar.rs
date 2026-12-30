//! A small text on the taskbar, just left of the notification area (battery, sound, network).
use crate::log::{text, Log};
use crate::sensors::Sensors;
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

static EXIT: AtomicBool = AtomicBool::new(false);

type H = *mut c_void;
type Rect = [i32; 4]; // left, top, right, bottom

#[repr(C)]
struct WndClass {
    style: u32,
    wnd_proc: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    extra: [i32; 2],
    instance: H,
    icon: H,
    cursor: H,
    background: H,
    menu_name: *const u16,
    class_name: *const u16,
}

#[repr(C)]
struct Paint {
    head: [u64; 9], // PAINTSTRUCT (72 bytes), its content isn't used
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: H, owner: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHQueryUserNotificationState(state: *mut i32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> i32;
    fn GetDpiForSystem() -> u32;
    fn FindWindowW(class: *const u16, title: *const u16) -> H;
    fn FindWindowExW(parent: H, after: H, class: *const u16, title: *const u16) -> H;
    fn GetWindowRect(h: H, rect: *mut Rect) -> i32;
    fn RegisterClassW(class: *const WndClass) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32,
                       x: i32, y: i32, w: i32, h: i32, parent: H, menu: H,
                       instance: H, param: H) -> H;
    fn DefWindowProcW(h: H, msg: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(msg: *mut [u64; 6], h: H, min: u32, max: u32) -> i32;
    fn DispatchMessageW(msg: *const [u64; 6]) -> isize;
    fn PostQuitMessage(code: i32);
    fn SetTimer(h: H, id: usize, ms: u32, func: H) -> usize;
    fn InvalidateRect(h: H, rect: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: H, paint: *mut Paint) -> H;
    fn EndPaint(h: H, paint: *const Paint) -> i32;
    fn GetClientRect(h: H, rect: *mut Rect) -> i32;
    fn FillRect(dc: H, rect: *const Rect, brush: H) -> i32;
    fn DrawTextW(dc: H, text: *const u16, len: i32, rect: *mut Rect, format: u32) -> i32;
    fn SetWindowPos(h: H, after: isize, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn ShowWindow(h: H, command: i32) -> i32;
    fn GetCursorPos(point: *mut [i32; 2]) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(menu: H, flags: u32, x: i32, y: i32, reserved: i32, h: H,
                      rect: H) -> i32;
    fn DestroyMenu(menu: H) -> i32;
    fn DestroyWindow(h: H) -> i32;
    fn SendMessageW(h: H, msg: u32, w: usize, l: isize) -> isize;
    fn GetWindowLongPtrW(h: H, index: i32) -> isize;
    fn SetWindowLongPtrW(h: H, index: i32, value: isize) -> isize;
    fn MessageBoxW(h: H, text: *const u16, title: *const u16, kind: u32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> H;
    fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32,
                   underline: u32, strike: u32, charset: u32, precision: u32, clip: u32,
                   quality: u32, pitch: u32, face: *const u16) -> H;
    fn SelectObject(dc: H, object: H) -> H;
    fn SetBkMode(dc: H, mode: i32) -> i32;
    fn SetTextColor(dc: H, color: u32) -> u32;
}

#[repr(C)]
struct ToolInfo {
    size: u32,
    flags: u32,
    hwnd: H,
    id: usize,
    rect: Rect,
    instance: H,
    text: *const u16,
    param: isize,
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControls();
}

/// The window that appears when the pointer rests on the number
unsafe fn tooltip(owner: H) -> H {
    InitCommonControls();
    // TOPMOST; POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX
    let tip = CreateWindowExW(0x8, wide("tooltips_class32").as_ptr(), null(), 0x8000_0003,
                              0, 0, 0, 0, owner, null_mut(), null_mut(), null_mut());
    let text = wide("...");
    let info = tool_info(owner, &text);
    SendMessageW(tip, 0x432, 0, &info as *const _ as isize); // TTM_ADDTOOLW
    SendMessageW(tip, 0x418, 0, scale(360) as isize); // several lines
    SendMessageW(tip, 0x403, 2, 30000); // TTM_SETDELAYTIME: stay open for 30 s
    tip
}

fn tool_info(owner: H, text: &[u16]) -> ToolInfo {
    ToolInfo {
        size: std::mem::size_of::<ToolInfo>() as u32,
        flags: 0x1 | 0x10, // TTF_IDISHWND | TTF_SUBCLASS
        hwnd: owner,
        id: owner as usize,
        rect: [0; 4],
        instance: null_mut(),
        text: text.as_ptr(),
        param: 0,
    }
}

unsafe fn update_tooltip(owner: H, tip: H) {
    let text = STATE.with(|s| s.borrow().as_ref().map(|s| wide(&s.log.tip())));
    if let Some(text) = text {
        let info = tool_info(owner, &text);
        SendMessageW(tip, 0x439, 0, &info as *const _ as isize); // TTM_UPDATETIPTEXTW
    }
}

struct State {
    sensors: Sensors,
    log: Log,
    value: Vec<u16>,
    label: Vec<u16>,
    color: u32,
    big: H,
    small: H,
    brush: H,
}

thread_local!(static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn scale(v: i32) -> i32 {
    v * unsafe { GetDpiForSystem() } as i32 / 96
}

fn update(state: &mut State) {
    let r = state.sensors.read();
    state.log.add(r.watt, r.total);
    state.value = wide(&r.watt.map_or("- W".into(), |w| format!("{w:.0} W")));
    // green: the real total, orange: only the parts we can read (0x00BBGGRR)
    let (label, color) = match (r.total, r.cpu, r.gpu) {
        (true, _, _) => (text("total", "toplam"), 0x0070_E070),
        (_, Some(_), Some(_)) => ("CPU+GPU", 0x0040_C0FF),
        (_, Some(_), None) => ("CPU", 0x0040_C0FF),
        (_, None, Some(_)) => ("GPU", 0x0040_C0FF),
        _ => (text("no sensor", "sensör yok"), 0x00A0_A0A0),
    };
    state.label = wide(label);
    state.color = color;
}

/// Sit left of the notification area. Hide while an app is full screen.
unsafe fn place(hwnd: H) {
    let mut busy = 0;
    SHQueryUserNotificationState(&mut busy);
    if (2..=4).contains(&busy) {
        ShowWindow(hwnd, 0);
        return;
    }
    let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    let tray = FindWindowExW(bar, null_mut(), wide("TrayNotifyWnd").as_ptr(), null());
    let (mut b, mut t): (Rect, Rect) = ([0; 4], [0; 4]);
    if bar.is_null() || GetWindowRect(bar, &mut b) == 0 {
        return;
    }
    if tray.is_null() || GetWindowRect(tray, &mut t) == 0 {
        t[0] = b[2] - scale(200);
    }
    let width = scale(62);
    ShowWindow(hwnd, 4); // show without taking the focus
    // HWND_TOPMOST without activating, so a click on the taskbar doesn't cover it
    SetWindowPos(hwnd, -1, t[0] - width, b[1] + 1, width, b[3] - b[1] - 1, 0x10);
}

fn save() {
    STATE.with(|s| s.borrow_mut().as_mut().map(|s| s.log.save()));
}

unsafe extern "system" fn wnd_proc(hwnd: H, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        0x113 => {
            // WM_TIMER
            STATE.with(|s| s.borrow_mut().as_mut().map(update));
            place(hwnd);
            let tip = GetWindowLongPtrW(hwnd, -21) as H; // GWLP_USERDATA
            if !tip.is_null() {
                update_tooltip(hwnd, tip);
            }
            InvalidateRect(hwnd, null(), 0);
        }
        0x0F => {
            // WM_PAINT
            let mut paint: Paint = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut paint);
            STATE.with(|s| {
                if let Some(state) = s.borrow().as_ref() {
                    let mut all = [0; 4];
                    GetClientRect(hwnd, &mut all);
                    FillRect(dc, &all, state.brush);
                    SetBkMode(dc, 1);
                    let middle = all[3] / 2;
                    let mut top = [0, 0, all[2], middle + scale(3)];
                    let mut bottom = [0, middle + scale(3), all[2], all[3]];
                    SelectObject(dc, state.big);
                    SetTextColor(dc, state.color);
                    DrawTextW(dc, state.value.as_ptr(), -1, &mut top, 0x1 | 0x8 | 0x20);
                    SelectObject(dc, state.small);
                    SetTextColor(dc, 0x00B0_B0B0);
                    DrawTextW(dc, state.label.as_ptr(), -1, &mut bottom, 0x1 | 0x20);
                }
            });
            EndPaint(hwnd, &paint);
        }
        0x205 => {
            // right click
            let menu = CreatePopupMenu();
            AppendMenuW(menu, 0, 2, wide(text("Usage summary", "Tüketim özeti")).as_ptr());
            AppendMenuW(menu, 0, 1, wide(text("Exit", "Çıkış")).as_ptr());
            let mut at = [0; 2];
            GetCursorPos(&mut at);
            SetForegroundWindow(hwnd);
            let chosen = TrackPopupMenu(menu, 0x100, at[0], at[1], 0, hwnd, null_mut());
            DestroyMenu(menu);
            if chosen == 2 {
                // the timer runs while the box is open: let go of STATE first
                let summary = STATE.with(|s| s.borrow().as_ref().map(|s| s.log.summary()));
                if let Some(summary) = summary {
                    MessageBoxW(null_mut(), wide(&summary).as_ptr(), wide("Taskbar Watts").as_ptr(), 0x40000);
                }
            }
            if chosen == 1 {
                save();
                EXIT.store(true, Ordering::Relaxed);
                DestroyWindow(hwnd);
            }
        }
        // Exit was chosen, or Explorer restarted and took us down with the taskbar
        0x02 => PostQuitMessage(0),
        // signing out or shutting down
        0x16 if w != 0 => save(),
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

pub fn run(sensors: Sensors) {
    unsafe {
        CreateMutexW(null_mut(), 0, wide("TaskbarWatts").as_ptr());
        if GetLastError() == 183 {
            return; // already running
        }
        SetProcessDPIAware();
        let face = wide("Segoe UI");
        let font = |size, weight| CreateFontW(-scale(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0,
                                             5, 0, face.as_ptr());
        let mut state = State {
            sensors,
            // the log sits next to the program (Program Files: only administrators can write)
            log: Log::open(std::env::current_exe().ok()
                           .and_then(|p| p.parent().map(Into::into)).unwrap_or_default()),
            value: wide("..."),
            label: wide(""),
            color: 0x00A0_A0A0,
            big: font(15, 700),
            small: font(10, 400),
            brush: CreateSolidBrush(0x0020_2020),
        };
        update(&mut state);
        STATE.with(|s| *s.borrow_mut() = Some(state));

        let name = wide("TaskbarWatts");
        let class = WndClass {
            style: 0,
            wnd_proc,
            extra: [0; 2],
            instance: null_mut(),
            icon: null_mut(),
            cursor: null_mut(),
            background: null_mut(),
            menu_name: null(),
            class_name: name.as_ptr(),
        };
        RegisterClassW(&class);
        let mut msg = [0u64; 6];
        while !EXIT.load(Ordering::Relaxed) {
            // A window owned by the taskbar is always drawn above it
            let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
            // TOPMOST | TOOLWINDOW | NOACTIVATE; POPUP
            let hwnd = CreateWindowExW(0x0800_0088, name.as_ptr(), name.as_ptr(), 0x8000_0000,
                                       0, 0, 0, 0, bar, null_mut(), null_mut(), null_mut());
            if !bar.is_null() && !hwnd.is_null() {
                place(hwnd);
                let tip = tooltip(hwnd);
                SetWindowLongPtrW(hwnd, -21, tip as isize);
                update_tooltip(hwnd, tip);
                SetTimer(hwnd, 1, 2000, null_mut());
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&msg);
                }
            }
            if !EXIT.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        }
    }
}
