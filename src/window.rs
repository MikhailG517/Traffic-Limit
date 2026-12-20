use crate::monitor::{self, Action, Update};
use base64::{engine::general_purpose::STANDARD, Engine};
use raw_window_handle::{HasWindowHandle, Win32WindowHandle, WindowHandle};
use std::borrow::Cow;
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
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::ReleaseCapture, Shell::*, WindowsAndMessaging::*},
    },
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};
const LOAD_TIMER: usize = 0x544c;
const START_PAGE: &str = "trafficlimit://localhost/";
const WEBVIEW_PAGE: &str = "https://trafficlimit.localhost/";
const CLASS: *const u16 = w!("TrafficLimit.Rust.Window");
const TRAY: u32 = WM_APP + 10;
const UPDATE: u32 = WM_APP + 11;
// Installer protocol since 1.0.1. WM_CLOSE only hides the window.
const QUIT: u32 = WM_APP + 13;
const SHOW: u32 = WM_APP + 12;
const RULES: u32 = WM_APP + 15;
const FRAME: u32 = WM_APP + 14;
static TX: OnceLock<mpsc::Sender<Action>> = OnceLock::new();
thread_local! {
 static PAINTED:Cell<bool>=const{Cell::new(false)};
 static RETRIED:Cell<bool>=const{Cell::new(false)};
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
    if !PAINTED.get() {
        SetTimer(h, LOAD_TIMER, 12_000, None);
    }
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
                    if let Err(err) = v.evaluate_script(&format!("window.receive?.({})", u.payload))
                    {
                        monitor::log(&format!("ERROR WebView2 update: {err}"));
                    }
                }
            });
        }
    });
}
// A page load event alone is insufficient: wait for a rendered dashboard
// with real state. Never fail a hidden window whose animation frames are paused.
unsafe fn check_startup(h: HWND) {
    KillTimer(h, LOAD_TIMER);
    if PAINTED.get() || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        return;
    }
    monitor::log("WARN WebView2 did not confirm the first frame");
    if !RETRIED.replace(true) || MessageBoxW(h,
        w!("Интерфейс не загрузился. Повторить запуск? При повторной ошибке проверьте Microsoft Edge WebView2 Runtime. Кнопка «Отмена» откроет папку журнала."),
        w!("Traffic Limit"), MB_RETRYCANCEL|MB_ICONWARNING)==IDRETRY {
        VIEW.with_borrow(|v| {
            if let Some(view)=v {
                if let Err(err)=view.load_url(WEBVIEW_PAGE) {
                    monitor::log(&format!("ERROR WebView2 navigation: {err}"));
                }
            }
        });
        SetTimer(h,LOAD_TIMER,12_000,None);
    } else {
        logs();
        ShowWindow(h,SW_HIDE);
    }
}
// Keep the native resizable/maximizable window but let the embedded page
// draw the whole frame. A maximized Win32 window extends past the work area.
unsafe fn client_area(h: HWND, lp: LPARAM) {
    if IsZoomed(h) != 0 {
        // For both forms of WM_NCCALCSIZE, the proposed RECT is first.
        let rect = &mut *(lp as *mut RECT);
        let monitor = MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            *rect = info.rcWork;
        }
    }
}

unsafe fn window_command(h: HWND, cmd: &str) {
    let code = match cmd {
        "hide" => {
            PostMessageW(h, WM_CLOSE, 0, 0);
            return;
        }
        "minimize" => SC_MINIMIZE,
        "maximize" if IsZoomed(h) != 0 => SC_RESTORE,
        "maximize" => SC_MAXIMIZE,
        "drag" => {
            ReleaseCapture();
            SC_MOVE | HTCAPTION
        }
        _ => {
            // Ordered like the eight WMSZ_* constants. Never accept arbitrary messages.
            let Some(edge) = [
                "left",
                "right",
                "top",
                "topLeft",
                "topRight",
                "bottom",
                "bottomLeft",
                "bottomRight",
            ]
            .iter()
            .position(|&e| e == cmd) else {
                return;
            };
            if IsZoomed(h) != 0 {
                return;
            }
            ReleaseCapture();
            SC_SIZE | (edge as u32 + 1)
        }
    };
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let xy = (pt.x as u16 as usize) | ((pt.y as u16 as usize) << 16);
    PostMessageW(h, WM_SYSCOMMAND, code as usize, xy as isize);
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_TIMER if wp == LOAD_TIMER => check_startup(h),
        WM_NCCALCSIZE => client_area(h, lp),
        WM_SIZE if wp != SIZE_MINIMIZED as usize => {
            PostMessageW(h, FRAME, 0, 0);
            if !PAINTED.get() && IsWindowVisible(h) != 0 {
                SetTimer(h, LOAD_TIMER, 12_000, None);
            }
        }
        FRAME => VIEW.with_borrow(|v| {
            if let Some(view) = v {
                let _ = view.evaluate_script(if IsZoomed(h) != 0 {
                    "window.setMaximized?.(true)"
                } else {
                    "window.setMaximized?.(false)"
                });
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
                x: (980 * GetDpiForWindow(h) as i32 / 96).max(980),
                y: (680 * GetDpiForWindow(h) as i32 / 96).max(680),
            };
        }
        TRAY => match lp as u32 {
            WM_LBUTTONUP => show(h),
            WM_RBUTTONUP => menu(h),
            _ => (),
        },
        SHOW => show(h),
        WM_CLOSE => {
            KillTimer(h, LOAD_TIMER);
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
            include_str!("../assets/brand/traffic_limit_animated.svg"),
        )
        .replace(
            "__REGULAR__",
            &STANDARD.encode(include_bytes!("../assets/fonts/Manrope-Regular.ttf")),
        )
        .replace(
            "__SEMI__",
            &STANDARD.encode(include_bytes!("../assets/fonts/Manrope-SemiBold.ttf")),
        )
        .replace(
            "__STRONG__",
            &STANDARD.encode(include_bytes!("../assets/fonts/Manrope-Bold.ttf")),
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
        let width = (1280 * GetDpiForSystem() as i32 / 96).min(work.right - work.left);
        let height = (820 * GetDpiForSystem() as i32 / 96).min(work.bottom - work.top);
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
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let (tx, rx) = mpsc::channel();
        let _ = TX.set(tx);
        let (updates, inbox) = mpsc::channel();
        let id = h as isize;
        let (responses, replies) = mpsc::channel();
        let firewall = crate::firewall::start(id, move |payload| {
            if responses.send(payload).is_ok() {
                PostMessageW(id as HWND, RULES, 0, 0);
            }
        });
        let _ = std::fs::create_dir_all(monitor::folder());
        let data = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .map(|dir| dir.join("Traffic Limit"))
            .unwrap_or_else(monitor::folder);
        let mut ctx = WebContext::new(Some(data.join("WebView2-LocalUI")));
        monitor::log("INFO Starting embedded WebView2 UI");
        let page = html().into_bytes();
        let view = WebViewBuilder::new_with_web_context(&mut ctx)
            // Avoid NavigateToString and its runtime-dependent navigation URI.
            // Wry maps this custom scheme to a virtual HTTPS host on Windows.
            .with_https_scheme(true)
            .with_custom_protocol("trafficlimit".into(), move |_, req| {
                let mut response =
                    wry::http::Response::builder().header("Cache-Control", "no-store");
                if req.uri().path() != "/" || req.method() != wry::http::Method::GET {
                    return response.status(404).body(Cow::Borrowed(&[][..])).unwrap();
                }
                monitor::log("INFO WebView2 requested the embedded page");
                response = response.header("Content-Type", "text/html; charset=utf-8");
                response.body(Cow::Owned(page.clone())).unwrap()
            })
            .with_url(START_PAGE)
            .with_background_color((8, 13, 23, 255))
            .with_additional_browser_args("--disable-gpu")
            .with_devtools(false)
            .with_navigation_handler(|s| {
                let allow = s == WEBVIEW_PAGE || s == START_PAGE;
                if !allow {
                    monitor::log("WARN Blocked unexpected WebView2 navigation");
                }
                allow
            })
            .with_on_page_load_handler(move |event, _| match event {
                wry::PageLoadEvent::Started => {
                    PAINTED.set(false);
                    if IsWindowVisible(id as HWND) != 0 {
                        SetTimer(id as HWND, LOAD_TIMER, 12_000, None);
                    }
                }
                wry::PageLoadEvent::Finished => monitor::log("INFO WebView2 navigation finished"),
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_ipc_handler(move |req| match req.body().as_str() {
                cmd if cmd.starts_with("frame:") => window_command(id as HWND, &cmd[6..]),
                "quit" => {
                    PostMessageW(id as HWND, QUIT, 0, 0);
                }
                cmd if cmd.starts_with("firewall:") => {
                    let _ = firewall.try_send(cmd[9..].to_string());
                }
                "reset" => send(Action::Reset),
                cmd if cmd.starts_with("resetLimits:") => {
                    if let Ok(request) = serde_json::from_str(&cmd["resetLimits:".len()..]) {
                        send(Action::ResetLimits(request));
                    }
                }
                "export" => send(Action::Export),
                "logs" => logs(),
                "toggle" => send(Action::Toggle),
                "ready" => {
                    monitor::log("INFO WebView2 script ready");
                    PostMessageW(id as HWND, FRAME, 0, 0);
                    send(Action::Refresh)
                }
                "painted" => {
                    if !PAINTED.replace(true) {
                        KillTimer(id as HWND, LOAD_TIMER);
                        RETRIED.set(false);
                        monitor::log("INFO WebView2 first frame confirmed");
                    }
                }
                "ui-error" => monitor::log("ERROR WebView2 script failed"),
                s => {
                    if let Ok(opts) = serde_json::from_str(s) {
                        send(Action::Change(opts))
                    }
                }
            })
            .build(&Parent(h));
        let v = match view {
            Ok(view) => view,
            Err(error) => {
                monitor::log(&format!("ERROR WebView2 creation: {error}"));
                MessageBoxW(h,w!("Не удалось открыть интерфейс. Проверьте установку Microsoft Edge WebView2 Runtime."),w!("Traffic Limit"),MB_ICONERROR);
                return;
            }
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
            if msg.message == RULES && msg.hwnd == h {
                if let Ok(data) = replies.try_recv() {
                    VIEW.with_borrow(|v| {
                        if let Some(view) = v {
                            let _ =
                                view.evaluate_script(&format!("window.firewallResult?.({data})"));
                        }
                    });
                }
            } else if msg.message == UPDATE && msg.hwnd == h {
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
