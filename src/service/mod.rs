mod divert;
mod owners;
mod wfp;
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};
use traffic_limit::{valid_rates, Command, Snapshot, PIPE};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Security::{Authorization::*, SECURITY_ATTRIBUTES},
        Storage::FileSystem::*,
        System::{Pipes::*, Services::*},
    },
};

static STOP: AtomicBool = AtomicBool::new(false);
const NAME: *const u16 = w!("TrafficLimitService");
pub fn start() {
    unsafe {
        let table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: NAME.cast_mut(),
                lpServiceProc: Some(run),
            },
            SERVICE_TABLE_ENTRYW::default(),
        ];
        if StartServiceCtrlDispatcherW(table.as_ptr()) == 0 {
            std::process::exit(1);
        }
    }
}
unsafe extern "system" fn control(code: u32) {
    if matches!(code, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN) {
        STOP.store(true, Ordering::Release);
    }
}
unsafe extern "system" fn run(_: u32, _: *mut *mut u16) {
    let handle = RegisterServiceCtrlHandlerW(NAME, Some(control));
    if handle.is_null() {
        return;
    }
    let mut status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: SERVICE_RUNNING,
        dwControlsAccepted: SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
        ..Default::default()
    };
    SetServiceStatus(handle, &status);
    status.dwWin32ExitCode = serve();
    status.dwCurrentState = SERVICE_STOPPED;
    status.dwControlsAccepted = 0;
    SetServiceStatus(handle, &status);
}

unsafe fn serve() -> u32 {
    let mut sd = null_mut();
    // Local interactive clients get read/write data only, never CREATE_PIPE_INSTANCE.
    if ConvertStringSecurityDescriptorToSecurityDescriptorW(
        w!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x120003;;;IU)"),
        SDDL_REVISION_1,
        &mut sd,
        null_mut(),
    ) == 0
    {
        return GetLastError();
    }
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let name: Vec<_> = PIPE.encode_utf16().chain([0]).collect();
    let pipe = CreateNamedPipeW(
        name.as_ptr(),
        PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
        PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
        1,
        4194304,
        1024,
        500,
        &attrs,
    );
    let err = GetLastError();
    LocalFree(sd);
    if pipe == INVALID_HANDLE_VALUE {
        return err;
    }
    let guard = wfp::Guard::start();
    let monitor = owners::Monitor::new();
    let mut snap = Snapshot {
        epoch: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64,
        ..Default::default()
    };
    let mut refreshed = None;
    let mut limiter: Option<divert::Limiter> = None;
    while !STOP.load(Ordering::Acquire) {
        if let Some(error) = limiter.as_mut().and_then(divert::Limiter::failure) {
            snap.limit_error = Some(error);
            limiter = None;
        }
        if ConnectNamedPipe(pipe, null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
            if GetLastError() == ERROR_NO_DATA {
                DisconnectNamedPipe(pipe);
            }
            sleep(Duration::from_millis(25));
            continue;
        }
        let mut data = [0u8; 256];
        let mut len = 0;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(1) && !STOP.load(Ordering::Acquire) {
            if ReadFile(pipe, data.as_mut_ptr(), 256, &mut len, null_mut()) != 0 {
                if let Ok(cmd) = serde_json::from_slice::<Command>(&data[..len as usize]) {
                    match cmd {
                        Command::RefreshBlocks => guard.refresh(),
                        Command::Disable => {
                            limiter = None;
                            snap.limit_error = None;
                        }
                        Command::Limit(r)
                            if valid_rates(r) && limiter.as_ref().map(|l| l.0) != Some(r) =>
                        {
                            drop(limiter.take());
                            match divert::Limiter::new(r) {
                                Ok(active) => {
                                    limiter = Some(active);
                                    snap.limit_error = None;
                                }
                                Err(error) => snap.limit_error = Some(error),
                            }
                        }
                        _ => {}
                    }
                    let refresh =
                        refreshed.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(2));
                    if refresh {
                        refreshed = Some(Instant::now())
                    }
                    monitor.prepare(&mut snap, refresh);
                    snap.firewall = guard.status();
                    snap.limits = limiter.as_ref().map(|l| l.0);
                    if let Ok(body) = serde_json::to_vec(&snap) {
                        let mut written = 0;
                        if body.len() < 4194304
                            && WriteFile(
                                pipe,
                                body.as_ptr(),
                                body.len() as u32,
                                &mut written,
                                null_mut(),
                            ) != 0
                        {
                            // A stalled client cannot hold service shutdown hostage.
                            while start.elapsed() < Duration::from_secs(2)
                                && !STOP.load(Ordering::Acquire)
                                && PeekNamedPipe(
                                    pipe,
                                    null_mut(),
                                    0,
                                    null_mut(),
                                    null_mut(),
                                    null_mut(),
                                ) != 0
                            {
                                sleep(Duration::from_millis(5));
                            }
                        }
                    }
                }
                break;
            }
            if GetLastError() != ERROR_NO_DATA {
                break;
            }
            sleep(Duration::from_millis(5));
        }
        DisconnectNamedPipe(pipe);
    }
    CloseHandle(pipe);
    0
}
