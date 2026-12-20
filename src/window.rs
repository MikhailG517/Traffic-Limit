use crate::monitor::{self, Action, Update};
use base64::{engine::general_purpose::STANDARD, Engine};
use raw_window_handle::{HasWindowHandle, Win32WindowHandle, WindowHandle};
use std::{
    cell::{Cell, RefCell},
    num::NonZeroIsize,
    ptr::{null, null_mut},
    sync::{mpsc, OnceLock},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};
use wry::{WebContext, WebView, WebViewBuilder};
const CLASS: *const u16 = w!("TrafficLimit.Rust.Window");
const TRAY: u32 = WM_APP + 10;
const UPDATE: u32 = WM_APP + 11;
const QUIT: u32 = WM_APP + 13;
const SHOW: u32 = WM_APP + 12;
static TX: OnceLock<mpsc::Sender<Action>> = OnceLock::new();
thread_local! {
 static VIEW:RefCell<Option<WebView>>=const{RefCell::new(None)};
 static LAST:RefCell<Option<Update>>=const{RefCell::new(None)};
 static RESTART:Cell<u32>=const{Cell::new(0)};
}
struct Parent(HWND);
impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
        let raw = Win32WindowHandle::new(NonZeroIsize::new(self.0 as isize).unwrap());
        Ok(unsafe { WindowHandle::borrow_raw(raw.into()) })
    }
}
fn send(a: Action) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(a);
    }
}
fn text(buf: &mut [u16], s: &str) {
    for (dst, c) in buf.iter_mut().zip(s.encode_utf16()) {
        *dst = c;
    }
}
unsafe fn tray(h: HWND, op: u32, update: Option<&Update>) -> bool {
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
        ..Default::default()
    };
    text(&mut icon.szTip, update.map_or("Traffic Limit", |s| &s.tip));
    if let Some(u) = update.filter(|u| !u.alert.is_empty()) {
        icon.uFlags |= NIF_INFO;
        icon.dwInfoFlags = NIIF_INFO;
        text(&mut icon.szInfoTitle, "Traffic Limit");
        text(&mut icon.szInfo, &u.alert);
    }
    Shell_NotifyIconW(op, &icon) != 0
}
unsafe fn menu(h: HWND) {
    let m = CreatePopupMenu();
    let (limited, debug) = LAST.with_borrow(|x| {
        x.as_ref()
            .map(|u| (u.limited, u.diagnostics))
            .unwrap_or_default()
    });
    AppendMenuW(m, MF_STRING, 1, w!("Открыть Traffic Limit"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(
        m,
        MF_STRING,
        2,
        if limited {
            w!("Отключить ограничение скорости")
        } else {
            w!("Включить ограничение скорости")
        },
    );
    AppendMenuW(
        m,
        if debug { MF_CHECKED } else { MF_STRING },
        3,
        w!("Диагностика"),
    );
    AppendMenuW(m, MF_STRING, 4, w!("Открыть журнал"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 5, w!("Завершить приложение"));
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    SetForegroundWindow(h);
    let item = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    match item {
        1 => show(h),
        2 => send(Action::Toggle),
        3 => send(Action::Diagnostics),
        4 => logs(),
        5 => PostQuitMessage(0),
        _ => (),
    }
}
fn logs() {
    let _ = std::process::Command::new("explorer.exe")
        .arg(monitor::folder())
        .spawn();
}
unsafe fn show(h: HWND) {
    ShowWindow(
        h,
        if IsIconic(h) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(h);
    VIEW.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.set_visible(true);
            let _ = v.focus();
        }
    });
    render(h);
    send(Action::Refresh);
}
unsafe fn render(h: HWND) {
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        return;
    }
    LAST.with_borrow(|u| {
        if let Some(u) = u.as_ref().filter(|u| !u.payload.is_null()) {
            VIEW.with_borrow(|v| {
                if let Some(v) = v {
                    let _ = v.evaluate_script(&format!("window.receive?.({})", u.payload));
                }
            });
        }
    });
}
unsafe fn bounds(h: HWND) -> wry::Rect {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
        size: wry::dpi::PhysicalSize::new(r.right.max(1) as u32, r.bottom.max(1) as u32).into(),
    }
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_SIZE => VIEW.with_borrow(|v| {
            if let Some(v) = v {
                let _ = v.set_bounds(bounds(h));
            }
        }),
        WM_DPICHANGED => {
            let r = *(lp as *const RECT);
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        WM_GETMINMAXINFO => {
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (800 * GetDpiForWindow(h) as i32 / 96).max(800),
                y: (560 * GetDpiForWindow(h) as i32 / 96).max(560),
            };
        }
        TRAY => match lp as u32 {
            WM_LBUTTONUP => show(h),
            WM_RBUTTONUP => menu(h),
            _ => (),
        },
        SHOW => show(h),
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
            VIEW.with_borrow(|v| {
                if let Some(v) = v {
                    let _ = v.set_visible(false);
                }
            });
        }
        WM_ENDSESSION if wp != 0 => {
            send(Action::Quit);
            PostQuitMessage(0);
        }
        WM_DESTROY | QUIT => PostQuitMessage(0),
        _ if msg != 0 && msg == RESTART.get() => {
            tray(h, NIM_ADD, None);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
fn html() -> String {
    include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*SCRIPT*/", include_str!("../ui/app.js"))
        .replace(
            "<!--BRAND-->",
            include_str!("../assets/brand/traffic_limit.svg"),
        )
        .replace(
            "__FONT__",
            &STANDARD.encode(include_bytes!("../assets/fonts/Manrope-Medium.ttf")),
        )
        .replace(
            "__BOLD__",
            &STANDARD.encode(include_bytes!("../assets/fonts/Manrope-ExtraBold.ttf")),
        )
}
pub fn run() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let lock = CreateMutexW(null(), 0, w!("Local\\TrafficLimit.Desktop"));
        if !lock.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(CLASS, null());
            if !h.is_null() {
                PostMessageW(h, SHOW, 0, 0);
            }
            CloseHandle(lock);
            return;
        }
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let module = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module,
            lpszClassName: CLASS,
            hIcon: LoadIconW(module, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        RESTART.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let width = (1220 * GetDpiForSystem() as i32 / 96).min(work.right - work.left);
        let height = (804 * GetDpiForSystem() as i32 / 96).min(work.bottom - work.top);
        let h = CreateWindowExW(
            0,
            CLASS,
            w!("Traffic Limit"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (work.left + work.right - width) / 2,
            (work.top + work.bottom - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if h.is_null() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let _ = TX.set(tx);
        let (updates, inbox) = mpsc::channel();
        let id = h as isize;
        let _ = std::fs::create_dir_all(monitor::folder());
        let mut ctx = WebContext::new(Some(monitor::folder().join("WebView2")));
        let view = WebViewBuilder::new_with_web_context(&mut ctx)
            .with_html(html())
            .with_bounds(bounds(h))
            .with_devtools(false)
            .with_navigation_handler(|s| s == "about:blank")
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_ipc_handler(move |req| match req.body().as_str() {
                "quit" => {
                    PostMessageW(id as HWND, QUIT, 0, 0);
                }
                "reset" => send(Action::Reset),
                "export" => send(Action::Export),
                "logs" => logs(),
                "toggle" => send(Action::Toggle),
                "ready" => send(Action::Refresh),
                s => {
                    if let Ok(opts) = serde_json::from_str(s) {
                        send(Action::Change(opts))
                    }
                }
            })
            .build_as_child(&Parent(h));
        let Ok(v) = view else {
            MessageBoxW(h,w!("Не удалось открыть интерфейс. Проверьте установку Microsoft Edge WebView2 Runtime."),w!("Traffic Limit"),MB_ICONERROR);
            return;
        };
        VIEW.set(Some(v));
        if !tray(h, NIM_ADD, None) || std::env::args().any(|a| a == "--show") {
            show(h);
        }
        let worker = std::thread::spawn(move || {
            monitor::run(
                rx,
                || IsWindowVisible(id as HWND) != 0 && IsIconic(id as HWND) == 0,
                |u| {
                    if updates.send(u).is_ok() {
                        PostMessageW(id as HWND, UPDATE, 0, 0);
                    }
                },
            )
        });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == UPDATE && msg.hwnd == h {
                if let Ok(u) = inbox.try_recv() {
                    if !tray(h, NIM_MODIFY, Some(&u)) {
                        tray(h, NIM_ADD, Some(&u));
                    }
                    LAST.set(Some(u));
                    render(h);
                }
            } else {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        send(Action::Quit);
        tray(h, NIM_DELETE, None);
        let _ = worker.join();
        VIEW.set(None);
        DestroyWindow(h);
        CloseHandle(lock);
        CoUninitialize();
    }
}
