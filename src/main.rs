#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod firewall;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod window;
#[cfg(windows)]
fn main() {
    if let Some(code) = firewall::helper() {
        std::process::exit(code);
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--launch-desktop")
    {
        std::process::exit(i32::from(desktop::launch().is_err()));
    }
    window::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Traffic Limit требует Windows 11 x64");
}
