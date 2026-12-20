#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "../service/mod.rs"]
mod service;
fn main() {
    #[cfg(windows)]
    service::start();
}
