//! Windows Firewall is independent of the capture service. The UI can only
//! choose an index in a native snapshot. Changes require a separate UAC launch.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, mem::size_of, path::Path, sync::mpsc};
use traffic_limit::block::*;
use windows::{
    core::{Error, Result, BSTR},
    Win32::{
        Foundation::{E_FAIL, VARIANT_TRUE},
        NetworkManagement::WindowsFirewall::*,
        System::Com::*,
    },
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_CANCELLED, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
        },
        System::{Diagnostics::ToolHelp::*, Threading::*},
        UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::SW_HIDE},
    },
};

use traffic_limit::rules::*;

fn fail() -> Error {
    Error::from_hresult(E_FAIL)
}
unsafe fn lookup(rules: &INetFwRules, path: &str, out: bool) -> Result<Option<INetFwRule>> {
    let name = rule_name(path, out);
    let r = match rules.Item(&BSTR::from(&name)) {
        Ok(r) => r,
        Err(e) if e.code().0 as u32 == 0x80070002 => return Ok(None), // file not found
        Err(e) => return Err(e),
    };
    if r.ApplicationName()?.to_string().to_lowercase() != path.to_lowercase()
        || !owned(
            path,
            out,
            &r.Name()?.to_string(),
            &r.Description()?.to_string(),
        )
    {
        return Err(fail());
    }
    Ok(Some(r))
}
unsafe fn remove(rules: &INetFwRules, path: &str, out: bool) -> Result<()> {
    if lookup(rules, path, out)?.is_some() {
        rules.Remove(&BSTR::from(rule_name(path, out)))?;
        if lookup(rules, path, out)?.is_some() {
            return Err(fail());
        }
    }
    Ok(())
}
unsafe fn add(rules: &INetFwRules, path: &str, out: bool) -> Result<()> {
    let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
    r.SetName(&BSTR::from(rule_name(path, out)))?;
    r.SetDescription(&BSTR::from(OWNER))?;
    r.SetApplicationName(&BSTR::from(path))?;
    r.SetProtocol(NET_FW_IP_PROTOCOL_ANY.0)?;
    r.SetDirection(direction(out))?;
    r.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
    r.SetAction(NET_FW_ACTION_BLOCK)?;
    r.SetEnabled(VARIANT_TRUE)?;
    rules.Add(&r)?;
    let checked = lookup(rules, path, out).and_then(|rule| active(&rule.ok_or_else(fail)?, out));
    if !matches!(checked, Ok(true)) {
        let _ = remove(rules, path, out);
        return Err(checked.err().unwrap_or_else(fail));
    }
    Ok(())
}
unsafe fn apply(cmd: &str, path: &str) -> Result<i32> {
    let _apartment = Apartment::open()?;
    let policy = policy()?;
    let rules = policy.Rules()?;
    if cmd == "--remove-firewall-rules" {
        for target in list(&rules)?.keys() {
            remove(&rules, target, false)?;
            remove(&rules, target, true)?;
        }
        return Ok(0);
    }
    if !valid_path(path) {
        return Ok(2);
    }
    if cmd == "--unblock-exe" {
        remove(&rules, path, false)?;
        remove(&rules, path, true)?;
        return Ok(0);
    }
    if !Path::new(path).is_file() {
        return Ok(2);
    }
    if !enabled(&policy)? {
        return Ok(3);
    }
    let mut existing = [false; 2];
    for out in [false, true] {
        if let Some(r) = lookup(&rules, path, out)? {
            if !active(&r, out)? {
                return Ok(4);
            }
            existing[out as usize] = true;
        }
    }
    install_pair(
        existing,
        |out| add(&rules, path, out),
        |out| {
            let _ = remove(&rules, path, out);
        },
    )?;
    Ok(0)
}

// Enter before the desktop single-instance check. No privileged webview or
// privileged IPC commands are needed for a normal firewall operation.
pub fn helper() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args.next()?.into_string().ok()?;
    let path = match cmd.as_str() {
        "--remove-firewall-rules" => String::new(),
        "--block-exe" | "--unblock-exe" => match args.next().and_then(|p| p.into_string().ok()) {
            Some(s) => s,
            None => return Some(2),
        },
        _ => return None,
    };
    if args.next().is_some() {
        return Some(2);
    }
    Some(unsafe { apply(&cmd, &path) }.unwrap_or_else(|e| e.code().0))
}

unsafe fn elevate(path: &str, block: bool, hwnd: isize) -> Result<u32> {
    use std::os::windows::ffi::OsStrExt;
    if !valid_path(path) {
        return Ok(2);
    }
    let exe = std::env::current_exe().map_err(|_| fail())?;
    let file: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let verb = if block {
        "--block-exe"
    } else {
        "--unblock-exe"
    };
    let args: Vec<_> = format!("{verb} \"{path}\"\0").encode_utf16().collect();
    let mut exec = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: hwnd as _,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    if ShellExecuteExW(&mut exec) == 0 {
        if GetLastError() == ERROR_CANCELLED {
            return Ok(1);
        }
        return Err(Error::from_win32());
    }
    let mut code = 0;
    let ok = WaitForSingleObject(exec.hProcess, INFINITE) == WAIT_OBJECT_0
        && GetExitCodeProcess(exec.hProcess, &mut code) != 0;
    CloseHandle(exec.hProcess);
    if !ok {
        return Err(fail());
    }
    Ok(code)
}

fn decode(s: &[u16]) -> Option<String> {
    String::from_utf16(&s[..s.iter().position(|&x| x == 0).unwrap_or(s.len())]).ok()
}
unsafe fn running(name: &str) -> Vec<String> {
    let mut paths = BTreeMap::new();
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if snap == INVALID_HANDLE_VALUE {
        return vec![];
    }
    let mut proc = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = Process32FirstW(snap, &mut proc);
    while ok != 0 {
        if decode(&proc.szExeFile).is_some_and(|s| s.to_lowercase() == name.to_lowercase()) {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, proc.th32ProcessID);
            if !h.is_null() {
                let mut buf = vec![0u16; 32768];
                let mut n = buf.len() as u32;
                let read = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
                CloseHandle(h);
                if read != 0 {
                    if let Some(path) = decode(&buf[..n as usize]).filter(|s| same_name(s, name)) {
                        paths.insert(path.to_lowercase(), path);
                    }
                }
            }
        }
        ok = Process32NextW(snap, &mut proc);
    }
    CloseHandle(snap);
    paths.into_values().collect()
}
unsafe fn browse(hwnd: isize) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut open = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd as _,
        lpstrFilter: w!("Программы (*.exe)\0*.exe\0"),
        lpstrTitle: w!("Выберите файл программы"),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if GetOpenFileNameW(&mut open) != 0 {
        decode(&buf)
    } else {
        None
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    List,
    Select { name: String },
    Browse,
    Block { index: usize },
    Unblock { index: usize },
}

#[derive(Default)]
struct Selection {
    name: String,
    paths: Vec<String>,
    rules: Blocks,
}

impl Selection {
    unsafe fn handle(&mut self, req: Request, hwnd: isize) -> Result<String> {
        let mut message = String::new();
        let refresh = !matches!(req, Request::Browse);
        match req {
            Request::List => {
                self.paths.clear();
                self.name.clear();
            }
            Request::Select { name } => {
                if !executable(&name) {
                    return Err(fail());
                }
                self.paths = running(&name);
                self.name = name;
            }
            Request::Browse if !self.name.is_empty() => {
                if let Some(path) = browse(hwnd) {
                    if !same_name(&path, &self.name) {
                        message = format!("Выберите локальный файл с именем {}", self.name);
                    } else if !self.paths.contains(&path) {
                        self.paths.push(path);
                    }
                }
            }
            Request::Browse => return Err(fail()),
            Request::Block { index } | Request::Unblock { index } => {
                let block = matches!(req, Request::Block { .. });
                let path = if block {
                    self.paths.get(index)
                } else {
                    self.rules.keys().nth(index)
                }
                .ok_or_else(fail)?;
                let action = if block {
                    "блокировка"
                } else {
                    "разблокировка"
                };
                let exe = path.rsplit('\\').next().unwrap_or_default();
                let id = rule_name(path, true);
                let result = elevate(path, block, hwnd);
                let code = result
                    .as_ref()
                    .copied()
                    .unwrap_or_else(|e| e.code().0 as u32);
                crate::monitor::log(&format!("INFO {action} {exe} {id}, результат 0x{code:08X}"));
                message = match result? {
                    0 if block => "Правила блокировки добавлены".into(),
                    0 => "Правила блокировки удалены".into(),
                    1 => "Запрос прав администратора отменён".into(),
                    2 => "Файл недоступен. Проверьте путь".into(),
                    3 => "Брандмауэр выключен или локальные правила запрещены политикой Windows"
                        .into(),
                    4 => "Правило изменено. Снимите блокировку и повторите попытку".into(),
                    code => format!("Ошибка брандмауэра Windows 0x{code:08X}"),
                }
            }
        }
        let fw = policy()?;
        self.rules = list(&fw.Rules()?)?;
        if refresh {
            if let Err(e) = crate::monitor::request(&traffic_limit::Command::RefreshBlocks) {
                crate::monitor::log(&format!("WARN Запрос проверки WFP: {e}"));
            }
            let live_paths = if self.name.is_empty() {
                vec![]
            } else {
                running(&self.name)
            };
            for (path, pair) in &self.rules {
                let exe = path.rsplit('\\').next().unwrap_or_default();
                if self.name.is_empty() || same_name(path, &self.name) {
                    let matched = live_paths
                        .iter()
                        .any(|p| p.to_lowercase() == path.to_lowercase());
                    let live = if self.name.is_empty() {
                        "не проверялся"
                    } else if matched {
                        "совпадает"
                    } else {
                        "не найден"
                    };
                    crate::monitor::log(&format!(
                        "INFO Правила {exe} {} IN={} OUT={}, путь процесса {live}",
                        rule_name(path, true),
                        pair[0],
                        pair[1]
                    ));
                }
            }
        }
        Ok(message)
    }
}

pub fn start(hwnd: isize, notify: impl Fn(Value) + Send + 'static) -> mpsc::SyncSender<String> {
    let (tx, rx) = mpsc::sync_channel::<String>(1);
    std::thread::spawn(move || {
        let apartment = Apartment::open();
        let mut state = Selection::default();
        for input in rx {
            let result = serde_json::from_str(&input)
                .map_err(|_| fail())
                .and_then(|req| {
                    if apartment.is_err() {
                        return Err(fail());
                    }
                    unsafe { state.handle(req, hwnd) }
                });
            match result {
                Ok(message) => notify(
                    json!({"name":state.name,"paths":state.paths,"rules":state.rules.iter().map(|(path,pair)| (path,pair==&[true,true],rule_name(path,true))).collect::<Vec<_>>(),"message":message}),
                ),
                Err(e) => {
                    crate::monitor::log(&format!("ERROR Правила Windows 0x{:08X}", e.code().0));
                    state = Selection::default();
                    notify(
                        json!({"error":format!("Не удалось проверить правила брандмауэра Windows (0x{:08X})",e.code().0)}),
                    );
                }
            }
        }
    });
    tx
}
