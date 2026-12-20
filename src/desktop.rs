//! Installer entry point. Ask the interactive desktop shell to open our
//! own executable so the normal window doesn't inherit setup's admin rights.
use windows::{
    core::{Interface, Result, BSTR},
    Win32::{
        System::{Com::*, Variant::VARIANT},
        UI::Shell::*,
    },
};

pub struct Apartment;
impl Apartment {
    pub fn open() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

pub fn launch() -> Result<()> {
    let path = std::env::current_exe()?;
    let _apartment = Apartment::open()?;
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let empty = VARIANT::default();
        let mut hwnd = 0;
        let desktop =
            windows.FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let provider: IServiceProvider = desktop.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        let view: IShellFolderViewDual = browser
            .QueryActiveShellView()?
            .GetItemObject(SVGIO_BACKGROUND)?;
        let shell: IShellDispatch2 = view.Application()?.cast()?;
        shell.ShellExecute(
            &BSTR::from(path.to_string_lossy().as_ref()),
            &VARIANT::from("--show"),
            &empty,
            &empty,
            &VARIANT::from(1i32),
        )
    }
}
