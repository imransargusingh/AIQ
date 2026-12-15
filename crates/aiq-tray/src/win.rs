//! The Win32 side: a hidden window owns the icon (`Shell_NotifyIconW`, version 4), a timer asks for the view every
//! [`TICK_MS`], a left click opens Home, a right click shows the menu. Runs on its own thread until the process ends.
//!
//! Imports: shell32 and gdi32 are loaded by name when the icon starts (`Dyn`), never linked. `aiq.exe` is also every
//! hook, and a DLL in its import table loads at every hook start; shell32 is one of the slowest to load (Windows CI
//! on PR 361: the core-down Stop hook p95 went from under 200 ms to 257 ms when they were linked; Inferred cause).
//! The test `win_links_no_shell32_or_gdi32_function` keeps it that way.
//!
//! Re-entrancy: `TrackPopupMenu` runs its own message loop, so the window procedure can be entered again (the timer)
//! while the menu is open. The state is borrowed only for short stretches and never across the menu, and a busy
//! borrow skips that message rather than panicking (the core's release build aborts on panic).
use crate::{Action, Item, Look, Note, View};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP, HDC};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, HICON, ICONINFO, IDOK, KillTimer,
    MB_ICONINFORMATION, MB_OKCANCEL, MB_SETFOREGROUND, MB_TOPMOST, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    MessageBoxW, PostMessageW, RegisterClassW, RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow,
    SetMenuDefaultItem, SetTimer, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    WM_APP, WM_CONTEXTMENU, WM_NULL, WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};

/// How often the icon asks for its view. The source keeps its own slower cache; this only bounds how late a
/// check's notification or a click's effect shows.
const TICK_MS: u32 = 2_000;
const CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
/// Enter or Space on the focused icon (shellapi.h: NIN_SELECT | NINF_KEY).
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

type Proc = unsafe extern "system" fn() -> isize;
type NotifyFn = unsafe extern "system" fn(u32, *const NOTIFYICONDATAW) -> i32;
type CreateDibFn = unsafe extern "system" fn(
    HDC,
    *const BITMAPINFO,
    u32,
    *mut *mut core::ffi::c_void,
    *mut core::ffi::c_void,
    u32,
) -> HBITMAP;
type CreateBitmapFn = unsafe extern "system" fn(i32, i32, u32, u32, *const core::ffi::c_void) -> HBITMAP;
type DeleteObjectFn = unsafe extern "system" fn(*mut core::ffi::c_void) -> i32;

/// The shell32 and gdi32 functions the icon uses, found by name once (see the module note on imports).
struct Dyn {
    notify: NotifyFn,
    create_dib: CreateDibFn,
    create_bitmap: CreateBitmapFn,
    delete_object: DeleteObjectFn,
}

static DYN: std::sync::OnceLock<Option<Dyn>> = std::sync::OnceLock::new();

/// None when a DLL or function can't be found: then there is no icon, and nothing else changes.
fn dyn_fns() -> Option<&'static Dyn> {
    DYN.get_or_init(|| unsafe {
        let shell = LoadLibraryW(wide("shell32.dll").as_ptr());
        let gdi = LoadLibraryW(wide("gdi32.dll").as_ptr());
        if shell.is_null() || gdi.is_null() {
            return None;
        }
        let f = |m, name: &str| GetProcAddress(m, format!("{name}\0").as_ptr());
        Some(Dyn {
            notify: std::mem::transmute::<Proc, NotifyFn>(f(shell, "Shell_NotifyIconW")?),
            create_dib: std::mem::transmute::<Proc, CreateDibFn>(f(gdi, "CreateDIBSection")?),
            create_bitmap: std::mem::transmute::<Proc, CreateBitmapFn>(f(gdi, "CreateBitmap")?),
            delete_object: std::mem::transmute::<Proc, DeleteObjectFn>(f(gdi, "DeleteObject")?),
        })
    })
    .as_ref()
}

#[allow(non_snake_case)]
unsafe fn Shell_NotifyIconW(msg: u32, data: *const NOTIFYICONDATAW) -> i32 {
    dyn_fns().map_or(0, |d| unsafe { (d.notify)(msg, data) })
}

type Source = Box<dyn FnMut() -> (View, Option<Note>)>;
type Act = Box<dyn FnMut(Action)>;

struct Ctx {
    hwnd: HWND,
    source: Source,
    act: Act,
    view: Option<View>,
    shown: bool,
    icon: HICON,
    taskbar_created: u32,
    /// Quit AIQ was confirmed: the icon is gone for good and nothing may add it back while the core stops.
    quitting: bool,
    /// What a click on the last notification shown does.
    note_click: Option<Action>,
}

thread_local! {
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_into(dst: &mut [u16], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
    dst[..w.len()].copy_from_slice(&w);
    dst[w.len()] = 0;
}

/// An HICON for the look at the small-icon size Windows uses now (it follows the display scale).
unsafe fn make_icon(look: Look) -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as u32;
    let px = crate::pixels(look, size);
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: size as i32,
        biHeight: -(size as i32), // top-down rows, as `pixels` gives them
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..unsafe { std::mem::zeroed() }
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let Some(d) = dyn_fns() else { return std::ptr::null_mut() };
    let color: HBITMAP =
        unsafe { (d.create_dib)(std::ptr::null_mut(), &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0) };
    if color.is_null() || bits.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len()) };
    let mask_bits = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
    let mask = unsafe { (d.create_bitmap)(size as i32, size as i32, 1, 1, mask_bits.as_ptr() as *const _) };
    let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
    let icon = unsafe { CreateIconIndirect(&info) };
    unsafe {
        (d.delete_object)(color as _);
        (d.delete_object)(mask as _);
    }
    icon
}

unsafe fn notify_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = ICON_ID;
    nid
}

/// Add, update or remove the icon so it matches `view`. `force_add` after Explorer restarted (TaskbarCreated).
unsafe fn apply(ctx: &mut Ctx, view: View, force_add: bool) {
    let changed = ctx.view.as_ref() != Some(&view);
    if !view.visible {
        if ctx.shown {
            let nid = unsafe { notify_data(ctx.hwnd) };
            unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            ctx.shown = false;
        }
        ctx.view = Some(view);
        return;
    }
    if !changed && ctx.shown && !force_add {
        return;
    }
    let look_changed = ctx.view.as_ref().map(|v| v.look) != Some(view.look);
    if look_changed || ctx.icon.is_null() || force_add {
        let fresh = unsafe { make_icon(view.look) };
        if !fresh.is_null() {
            if !ctx.icon.is_null() {
                unsafe { DestroyIcon(ctx.icon) };
            }
            ctx.icon = fresh;
        }
    }
    let mut nid = unsafe { notify_data(ctx.hwnd) };
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    nid.uCallbackMessage = CALLBACK;
    nid.hIcon = ctx.icon;
    copy_into(&mut nid.szTip, &view.tip);
    if ctx.shown && !force_add {
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    } else if unsafe { Shell_NotifyIconW(NIM_ADD, &nid) } != 0 {
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        unsafe { Shell_NotifyIconW(NIM_SETVERSION, &nid) };
        ctx.shown = true;
    }
    ctx.view = Some(view);
}

unsafe fn show_note(hwnd: HWND, note: &Note) {
    let mut nid = unsafe { notify_data(hwnd) };
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_into(&mut nid.szInfoTitle, &note.title);
    copy_into(&mut nid.szInfo, &note.body);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
}

/// Ask the source and apply what it says. Skipped when the state is busy (re-entered from the menu's loop).
fn refresh(force_add: bool) {
    CTX.with(|c| {
        let Ok(mut g) = c.try_borrow_mut() else { return };
        let Some(ctx) = g.as_mut() else { return };
        if ctx.quitting {
            return;
        }
        let (view, note) = (ctx.source)();
        unsafe { apply(ctx, view, force_add) };
        if let (Some(n), true) = (note, ctx.shown) {
            unsafe { show_note(ctx.hwnd, &n) };
            ctx.note_click = n.click;
        }
    });
}

fn act(a: Action) {
    CTX.with(|c| {
        if let Ok(mut g) = c.try_borrow_mut()
            && let Some(ctx) = g.as_mut()
        {
            (ctx.act)(a);
        }
    });
    refresh(false);
}

/// Ask before Quit AIQ (`quit_confirm`); true on OK. Modal: the timer keeps running behind it.
unsafe fn confirm_quit(hwnd: HWND) -> bool {
    let q = crate::quit_confirm();
    let (title, body) = (wide(&q.title), wide(&q.body));
    let flags = MB_OKCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST;
    unsafe { MessageBoxW(hwnd, body.as_ptr(), title.as_ptr(), flags) == IDOK }
}

/// Remove the icon first, so none is left behind when the core ends, then hand Quit to the core.
fn quit() {
    CTX.with(|c| {
        if let Ok(mut g) = c.try_borrow_mut()
            && let Some(ctx) = g.as_mut()
        {
            ctx.quitting = true;
            unsafe { KillTimer(ctx.hwnd, 1) };
            if ctx.shown {
                let nid = unsafe { notify_data(ctx.hwnd) };
                unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
                ctx.shown = false;
            }
            (ctx.act)(Action::Quit);
        }
    });
}

/// Build and show the menu at the cursor; returns the chosen action. The state is not borrowed while it is open.
unsafe fn menu(hwnd: HWND) -> Option<Action> {
    let items = CTX.with(|c| c.try_borrow().ok().and_then(|g| g.as_ref().and_then(|x| x.view.clone())))?.menu;
    let m = unsafe { CreatePopupMenu() };
    if m.is_null() {
        return None;
    }
    for it in &items {
        match it {
            Item::Note(s) => unsafe { AppendMenuW(m, MF_STRING | MF_GRAYED, 0, wide(s).as_ptr()) },
            Item::Separator => unsafe { AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null()) },
            Item::Act { label, action, default } => {
                let r = unsafe { AppendMenuW(m, MF_STRING, action.id() as usize, wide(label).as_ptr()) };
                if *default {
                    unsafe { SetMenuDefaultItem(m, action.id() as u32, 0) };
                }
                r
            }
        };
    }
    let mut pt = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut pt) };
    // Without the foreground window the menu would not close on a click elsewhere (KB135788).
    unsafe { SetForegroundWindow(hwnd) };
    let id = unsafe {
        TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null())
    };
    unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
    unsafe { DestroyMenu(m) };
    Action::from_id(id as u16)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let taskbar_created = CTX.with(|c| c.try_borrow().ok().and_then(|g| g.as_ref().map(|x| x.taskbar_created)));
    match msg {
        WM_TIMER => refresh(false),
        CALLBACK => match (lp & 0xFFFF) as u32 {
            NIN_SELECT | NIN_KEYSELECT => act(Action::OpenHome),
            NIN_BALLOONUSERCLICK => {
                let click = CTX.with(|c| c.try_borrow().ok().and_then(|g| g.as_ref().and_then(|x| x.note_click)));
                if let Some(a) = click {
                    act(a);
                }
            }
            WM_CONTEXTMENU => match unsafe { menu(hwnd) } {
                Some(Action::Quit) => {
                    if unsafe { confirm_quit(hwnd) } {
                        quit();
                    }
                }
                Some(a) => act(a),
                None => {}
            },
            _ => {}
        },
        m if Some(m) == taskbar_created && m != 0 => refresh(true),
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

/// Show the icon and serve it until the process ends. `source` gives the current view and, once, a notification;
/// `act` runs a menu choice (it should return quickly: hand slow work to a thread and report through `source`).
pub fn run(source: impl FnMut() -> (View, Option<Note>) + 'static, act: impl FnMut(Action) + 'static) {
    if dyn_fns().is_none() {
        return;
    }
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let class = wide("AIQTrayWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        // A hidden top-level window, not a message-only one: only top-level windows hear TaskbarCreated.
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("AIQ").as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        CTX.with(|c| {
            *c.borrow_mut() = Some(Ctx {
                hwnd,
                source: Box::new(source),
                act: Box::new(act),
                view: None,
                shown: false,
                icon: std::ptr::null_mut(),
                taskbar_created,
                quitting: false,
                note_click: None,
            })
        });
        refresh(false);
        SetTimer(hwnd, 1, TICK_MS, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Every hook is `aiq.exe`: a shell32 or gdi32 function named in a `use` would be linked and load at each hook.
    #[test]
    fn win_links_no_shell32_or_gdi32_function() {
        let src = include_str!("win.rs");
        for module in ["Win32::Graphics::Gdi::{", "Win32::UI::Shell::{"] {
            let start = src.find(module).expect(module) + module.len();
            let list = &src[start..start + src[start..].find('}').unwrap()];
            for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                assert!(
                    name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
                    "{name} is a function: load it in Dyn"
                );
            }
        }
    }
}
