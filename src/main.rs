#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod window;
#[cfg(windows)]
fn main() {
    window::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Traffic Limit требует Windows 11 x64");
}
