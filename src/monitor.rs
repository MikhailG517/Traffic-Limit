use chrono::Local;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use traffic_limit::*;
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*, Storage::FileSystem::*, System::Pipes::PeekNamedPipe,
};
use winreg::{enums::*, RegKey};

pub fn folder() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap()).join("Traffic Limit")
}
fn adapters() -> io::Result<(Counters, Vec<String>)> {
    unsafe {
        let mut table = null_mut();
        let err = GetIfTable2(&mut table);
        if err != 0 {
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        let mut result = Counters::new();
        let mut names = vec![];
        for row in std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
        {
            if row.InterfaceAndOperStatusFlags._bitfield & 1 == 0
                || row.OperStatus != 1
                || matches!(row.Type, 24 | 131)
            {
                continue;
            }
            result.insert(
                row.InterfaceLuid.Value.to_string(),
                Bytes(row.InOctets, row.OutOctets),
            );
            names.push(String::from_utf16_lossy(
                &row.Alias[..row
                    .Alias
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(row.Alias.len())],
            ));
        }
        FreeMibTable(table.cast());
        Ok((result, names))
    }
}
pub(crate) fn request(cmd: &Command) -> io::Result<Snapshot> {
    // The rules worker and the sampling loop share a single-instance pipe.
    static IO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _io = IO.lock().unwrap_or_else(|e| e.into_inner());
    // A previous connection may still be closing when settings or window
    // events arrive back-to-back. Only retry before writing the command.
    let opening = Instant::now();
    let mut pipe = loop {
        match OpenOptions::new()
            .access_mode(FILE_READ_DATA | FILE_WRITE_DATA)
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_ANONYMOUS)
            .open(PIPE)
        {
            Ok(pipe) => break pipe,
            Err(e)
                if e.raw_os_error()
                    == Some(windows_sys::Win32::Foundation::ERROR_PIPE_BUSY as i32)
                    && opening.elapsed() < Duration::from_millis(250) =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    };
    pipe.write_all(&serde_json::to_vec(cmd)?)?;
    let start = Instant::now();
    loop {
        let mut count = 0;
        if unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                &mut count,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        if count > 0 && count <= 4194304 {
            let mut data = vec![0; count as usize];
            pipe.read_exact(&mut data)?;
            return Ok(serde_json::from_slice(&data)?);
        }
        if start.elapsed() > Duration::from_secs(2) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn startup(enable: Option<bool>) -> io::Result<bool> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?
        .0;
    if let Some(value) = enable {
        if value {
            key.set_value(
                "TrafficLimit",
                &format!("\"{}\" --autostart", env::current_exe()?.display()),
            )?
        } else if let Err(e) = key.delete_value("TrafficLimit") {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    Ok(key.get_value::<String, _>("TrafficLimit").is_ok())
}
pub(crate) fn log(text: &str) {
    let path = folder().join("traffic-limit.log");
    if fs::metadata(&path).is_ok_and(|v| v.len() > 2_000_000) {
        let _ = fs::rename(&path, path.with_extension("old"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {text}", Local::now().format("%F %T"));
    }
}
fn export() -> io::Result<()> {
    let path = PathBuf::from(env::var_os("USERPROFILE").unwrap()).join("Downloads");
    fs::create_dir_all(&path)?;
    fs::copy(
        folder().join("traffic-limit.log"),
        path.join(format!(
            "TrafficLimit-{}.log",
            Local::now().format("%Y%m%d-%H%M%S")
        )),
    )?;
    Ok(())
}
fn load(path: &Path) -> State {
    if path.exists() {
        if let Ok(s) = fs::read(path).and_then(|b| Ok(serde_json::from_slice::<State>(&b)?)) {
            return s;
        }
        log("ERROR Повреждён файл состояния");
        let _ = fs::copy(path, path.with_extension("damaged"));
        return fs::read(path.with_extension("bak"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    }
    for dir in [
        "com.example/traffic_limit",
        "com.example/Traffic Limit",
        "traffic_limit",
        "Traffic Limit",
    ] {
        let old = folder()
            .parent()
            .unwrap()
            .join(dir)
            .join("shared_preferences.json");
        if let Some(s) = fs::read(old).ok().and_then(|b| State::import(&b)) {
            log("INFO Импорт данных версии 1.0.0");
            return s;
        }
    }
    State::default()
}
fn save(path: &Path, state: &State) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&serde_json::to_vec(state)?)?;
    file.sync_all()?;
    drop(file);
    if path.exists() {
        fs::copy(path, path.with_extension("bak"))?;
    }
    fs::rename(tmp, path)
}

pub enum Action {
    Quit,
    Reset,
    ResetLimits(LimitReset),
    Export,
    Diagnostics,
    Toggle,
    Change(Settings),
    Refresh,
}
pub struct Update {
    pub payload: Value,
    pub tip: String,
    pub alert: String,
    pub limited: bool,
    pub diagnostics: bool,
}
pub fn run(rx: Receiver<Action>, visible: impl Fn() -> bool, notify: impl Fn(Update)) {
    let path = folder().join("state.json");
    let _ = fs::create_dir_all(folder());
    log(&format!("INFO Traffic Limit {VERSION}"));
    let mut state = load(&path);
    if !state.settings.valid() {
        state.settings = Settings::default()
    }
    state.settings.autostart = startup(None).unwrap_or_default();
    if env::args().any(|a| a == "--diagnostics") {
        state.settings.diagnostics = true;
    }
    let (mut net, mut apps) = (Baseline::default(), Baseline::default());
    let mut history = VecDeque::new();
    let mut session = Bytes::default();
    let mut since = Local::now();
    let mut last_save = Instant::now();
    let mut action = Action::Refresh;
    let mut last = Instant::now();
    let mut last_service = last;
    let mut restore = state.settings.limits_enabled;
    let mut epoch = None;
    let mut previous_alerts = [String::new(), String::new()];
    let mut online = false;
    let mut last_firewall = None;
    loop {
        let mut dirty = false;
        let mut notice = String::new();
        let mut desired = state.settings.clone();
        let mut set = false;
        let mut clear = false;
        let mut reset_limits = None;
        let mut disabled = None;
        match action {
            Action::Quit => {
                let _ = save(&path, &state);
                log("INFO Выход");
                break;
            }
            Action::ResetLimits(req) => reset_limits = Some(req),
            Action::Reset => {
                clear = true;
                state.ledger = Ledger::default();
                session = Bytes::default();
                history.clear();
                since = Local::now();
                net = Baseline::default();
                apps = Baseline::default();
                previous_alerts = Default::default();
                dirty = true;
                notice = "Статистика сброшена".into();
            }
            Action::Export => {
                notice = if export().is_ok() {
                    "Журнал сохранён в «Загрузки»"
                } else {
                    "Не удалось сохранить журнал"
                }
                .into()
            }
            Action::Diagnostics => desired.diagnostics ^= true,
            Action::Toggle => {
                desired.limits_enabled ^= true;
                set = true;
            }
            Action::Change(s) if s.valid() => {
                set = s.limits_enabled != desired.limits_enabled
                    || s.limits_enabled && s.rates() != desired.rates();
                desired = s;
            }
            Action::Change(_) => notice = "Проверьте значения лимитов".into(),
            Action::Refresh => {}
        }
        if desired.autostart != state.settings.autostart
            && startup(Some(desired.autostart)).is_err()
        {
            desired.autostart = state.settings.autostart;
            notice = "Не удалось изменить автозапуск".into();
        }
        let now = Local::now();
        let date = now.date_naive();
        let elapsed = last.elapsed().as_secs_f64();
        last = Instant::now();
        let (delta, names, net_ok) = match adapters() {
            Ok((current, names)) => (
                net.sample(0, current, false).into_values().sum::<Bytes>(),
                names,
                true,
            ),
            Err(_) => {
                net = Baseline::default();
                (Bytes::default(), vec![], false)
            }
        };
        state.ledger.record(&now, delta);
        session += delta;
        let speed = delta.rate(elapsed);
        history.push_back((now.timestamp_millis(), speed));
        while history
            .front()
            .is_some_and(|(t, _)| *t < now.timestamp_millis() - 3600000)
            || history.len() > 4000
        {
            history.pop_front();
        }
        if let Some(req) = reset_limits {
            if req.defaults() {
                disabled = Some(request(&Command::Disable));
                // Never restore a previous rate if the disable response was lost.
                restore = false;
            }
            let confirmation = disabled.as_ref().and_then(|r| r.as_ref().ok());
            match state.reset_limits(req, date, confirmation) {
                Ok(()) => {
                    dirty = true;
                    desired = state.settings.clone();
                    notice = match req {
                        LimitReset::Period { from, to } => format!(
                            "Расход сброшен за {} – {}",
                            from.format("%d.%m.%Y"),
                            to.format("%d.%m.%Y")
                        ),
                        LimitReset::All { settings: true } => {
                            "Лимиты и их настройки сброшены".into()
                        }
                        LimitReset::All { settings: false } => "Расход по лимитам сброшен".into(),
                    };
                    log(&format!("INFO {notice}"));
                }
                Err(reason) => {
                    notice = reason.into();
                    log(&format!("WARN {notice}"));
                }
            }
        }
        let usage = state.ledger.limit_usage(date);
        let volumes = state.ledger.summary(date);
        let mut alert = String::new();
        let over = [
            usage.daily as f64 >= desired.daily_limit * GIB,
            usage.monthly as f64 >= desired.monthly_limit * GIB,
        ];
        for (i, key) in [date.to_string(), now.format("%Y-%m").to_string()]
            .into_iter()
            .enumerate()
        {
            if reset_limits.is_some() && !over[i] {
                previous_alerts[i].clear();
            }
            if desired.limit_notifications && over[i] && previous_alerts[i] != key {
                alert = if i == 0 {
                    "Достигнут дневной лимит"
                } else {
                    "Достигнут месячный лимит"
                }
                .into();
                previous_alerts[i] = key;
            }
        }
        if over[1] && desired.auto_pause_at_limit && desired.limits_enabled {
            desired.limits_enabled = false;
            set = true;
            notice = "Месячный лимит исчерпан. Запрошена автопауза".into();
        }
        let mut command = if set || restore {
            if desired.limits_enabled {
                Command::Limit(desired.rates())
            } else {
                Command::Disable
            }
        } else {
            Command::Read
        };
        let mut reply = disabled.unwrap_or_else(|| request(&command));
        // Restore only on an actual service restart. A failed limiter must not retry forever.
        if let Ok(ref value) = reply {
            if command == Command::Read
                && !reset_limits.is_some_and(LimitReset::defaults)
                && desired.limits_enabled
                && epoch.is_some_and(|e| e != value.epoch)
            {
                command = Command::Limit(desired.rates());
                reply = request(&command);
            }
        }
        if online != reply.is_ok() {
            online = reply.is_ok();
            if online {
                log("INFO Служба подключена");
            } else if let Err(e) = &reply {
                log(&format!("WARN Нет связи со службой — {e}"));
            }
        }
        let snap = reply.unwrap_or_default();
        if online && last_firewall != snap.firewall {
            if let Some(report) = &snap.firewall {
                log(&format!(
                    "INFO WFP активные фильтры IPv4/IPv6: {:?}, ошибки: {:?}, состояние: {:?}",
                    report.verified, report.errors, report.error
                ));
            }
            last_firewall = snap.firewall.clone();
        }
        let mut live = std::collections::HashMap::new();
        if online {
            restore = false;
            epoch = Some(snap.epoch);
            if command != Command::Read || (desired.limits_enabled && snap.limits.is_none()) {
                if let Some(reason) = snap.limit_mismatch(&desired) {
                    notice = reason;
                    log(&format!(
                        "ERROR {notice}, запрос {command:?}, ответ {:?}",
                        snap.limits
                    ));
                } else {
                    if notice.is_empty() {
                        notice = "Настройки скорости применены".into();
                    }
                    match snap.limits {
                        Some([down, up]) => log(&format!(
                            "INFO Лимит включён, загрузка {down} бит/с, отдача {up} бит/с"
                        )),
                        None => log("INFO Лимит выключен"),
                    }
                }
            }
            desired.limits_enabled = snap.limits.is_some();
            if let Some([down, up]) = snap.limits {
                desired.download_limit = down as f64 / 1e6;
                desired.upload_limit = up as f64 / 1e6;
            }
            let seconds = last_service.elapsed().as_secs_f64();
            last_service = Instant::now();
            for (name, b) in apps.sample(snap.epoch, snap.apps, true) {
                state
                    .ledger
                    .apps
                    .entry(name.clone())
                    .or_default()
                    .record(&now, b);
                live.insert(name, b.rate(seconds));
            }
        } else if set {
            desired.limits_enabled = state.settings.limits_enabled;
            notice = "Служба недоступна. Лимит не подтверждён".into();
        }
        if desired != state.settings {
            if notice.is_empty()
                && (desired.rates() != state.settings.rates()
                    || desired.daily_limit != state.settings.daily_limit
                    || desired.monthly_limit != state.settings.monthly_limit)
            {
                notice = "Лимиты сохранены".into();
            }
            state.settings = desired;
            dirty = true;
        }
        if dirty || last_save.elapsed().as_secs() >= 30 {
            state.ledger.prune(&now);
            if save(&path, &state).is_err() {
                notice = "Ошибка сохранения статистики".into();
                log("ERROR Сохранение");
            } else if clear {
                let _ = fs::remove_file(path.with_extension("bak"));
            }
            last_save = Instant::now();
        }
        let settings = &state.settings;
        if settings.diagnostics {
            log(&format!(
                "DEBUG ↓{:.3} ↑{:.3} Мбит/с, приложений {}",
                speed[0],
                speed[1],
                live.len()
            ));
        }
        let tip = if settings.tray_speed {
            format!(
                "Traffic Limit   ↓ {:.2}   ↑ {:.2} Мбит/с",
                speed[0], speed[1]
            )
        } else {
            "Traffic Limit".to_owned()
        };
        let payload = if visible() {
            let mut rows = vec![];
            for (name, a) in &state.ledger.apps {
                rows.push(json!([
                    name,
                    a.periods(&now),
                    live.get(name),
                    snap.active.get(name)
                ]));
            }
            for (name, meta) in snap.active {
                if !state.ledger.apps.contains_key(&name) {
                    rows.push(json!([name, ([[0, 0]; 5]), null, meta]));
                }
            }
            json!({
               "version": VERSION, "settings": settings, "summary": volumes, "usage": usage,
               "charts": state.ledger.charts(date), "session": session,
               "since": since.format("%H:%M").to_string(), "speed": speed,
               "history": history, "apps": rows, "notice": notice,
               "firewall": snap.firewall, "online": online, "driver": snap.driver, "adapters": names, "net": net_ok
            })
        } else {
            Value::Null
        };
        notify(Update {
            payload,
            tip,
            alert,
            limited: online && settings.limits_enabled,
            diagnostics: settings.diagnostics,
        });
        action = match rx.recv_timeout(Duration::from_secs(1).saturating_sub(last.elapsed())) {
            Ok(a) => a,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Action::Quit,
            _ => Action::Refresh,
        };
    }
}
