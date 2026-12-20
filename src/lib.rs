pub mod block;
#[cfg(windows)]
pub mod rules;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PIPE: &str = r"\\.\pipe\TrafficLimit.v2";
pub const GIB: f64 = 1073741824.;
pub type Counters = HashMap<String, Bytes>;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bytes(pub u64, pub u64);
impl Bytes {
    pub fn total(self) -> u64 {
        self.0.saturating_add(self.1)
    }
    pub fn delta(self, old: Self) -> Self {
        Self(self.0.saturating_sub(old.0), self.1.saturating_sub(old.1))
    }
    pub fn rate(self, seconds: f64) -> [f64; 2] {
        let factor = 8e-6 / seconds.max(0.001);
        [self.0 as f64 * factor, self.1 as f64 * factor]
    }
}
impl std::ops::AddAssign for Bytes {
    fn add_assign(&mut self, b: Self) {
        self.0 = self.0.saturating_add(b.0);
        self.1 = self.1.saturating_add(b.1)
    }
}
impl std::iter::Sum for Bytes {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::default(), |mut a, b| {
            a += b;
            a
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Application {
    pub all: Bytes,
    days: BTreeMap<NaiveDate, Bytes>,
    // UTC seconds avoid double counting the repeated local hour at DST transitions.
    recent: BTreeMap<i64, Bytes>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    limit_offsets: BTreeMap<NaiveDate, Bytes>,
    pub apps: BTreeMap<String, Application>,
    pub days: BTreeMap<NaiveDate, Bytes>,
    pub hours: BTreeMap<String, Bytes>,
}
fn day(map: &BTreeMap<NaiveDate, Bytes>, d: NaiveDate) -> Bytes {
    map.get(&d).copied().unwrap_or_default()
}
fn sum(map: &BTreeMap<NaiveDate, Bytes>, from: NaiveDate, to: NaiveDate) -> Bytes {
    map.range(from..=to).map(|(_, b)| *b).sum()
}
impl Application {
    pub fn record<T: TimeZone>(&mut self, t: &DateTime<T>, b: Bytes) {
        if b.total() == 0 {
            return;
        }
        self.all += b;
        *self.days.entry(t.date_naive()).or_default() += b;
        *self.recent.entry(t.timestamp()).or_default() += b;
    }
    pub fn periods<T: TimeZone>(&self, t: &DateTime<T>) -> [Bytes; 5] {
        let d = t.date_naive();
        [
            self.recent
                .range(t.timestamp() - 3599..=t.timestamp())
                .map(|(_, b)| *b)
                .sum(),
            day(&self.days, d),
            day(&self.days, d - Duration::days(1)),
            sum(&self.days, d.with_day(1).unwrap(), d),
            self.all,
        ]
    }
}
impl Ledger {
    pub fn record<T: TimeZone>(&mut self, t: &DateTime<T>, b: Bytes) {
        if b.total() == 0 {
            return;
        }
        let d = t.date_naive();
        *self.days.entry(d).or_default() += b;
        *self
            .hours
            .entry(format!("{d}T{:02}", t.hour()))
            .or_default() += b;
    }
    pub fn prune<T: TimeZone>(&mut self, t: &DateTime<T>) {
        let d = t.date_naive();
        self.limit_offsets
            .retain(|date, _| *date >= d.with_day(1).unwrap());
        self.days.retain(|k, _| *k >= d - Duration::days(400));
        let min = (d - Duration::days(8)).to_string();
        self.hours.retain(|k, _| k >= &min);
        for app in self.apps.values_mut() {
            app.days.retain(|k, _| *k >= d - Duration::days(32));
            app.recent
                .retain(|k, _| *k > t.timestamp() - 3600 && *k <= t.timestamp());
        }
    }
    pub fn summary(&self, d: NaiveDate) -> [Bytes; 4] {
        [
            day(&self.days, d),
            day(&self.days, d - Duration::days(1)),
            sum(
                &self.days,
                d - Duration::days(d.weekday().num_days_from_monday().into()),
                d,
            ),
            sum(&self.days, d.with_day(1).unwrap(), d),
        ]
    }
    pub fn charts(&self, d: NaiveDate) -> [Vec<Bytes>; 5] {
        let hours = |date| {
            (0..24)
                .map(|h| {
                    self.hours
                        .get(&format!("{date}T{h:02}"))
                        .copied()
                        .unwrap_or_default()
                })
                .collect()
        };
        let mon = d - Duration::days(d.weekday().num_days_from_monday().into());
        let mut year = vec![Bytes::default(); 12];
        for (date, b) in self.days.range(d.with_ordinal(1).unwrap()..=d) {
            year[date.month0() as usize] += *b;
        }
        [
            hours(d),
            hours(d - Duration::days(1)),
            (0..7)
                .map(|i| day(&self.days, mon + Duration::days(i)))
                .collect(),
            (1..=31)
                .filter_map(|i| d.with_day(i).map(|date| day(&self.days, date)))
                .collect(),
            year,
        ]
    }
}

#[derive(Default)]
pub struct Baseline {
    previous: Option<(u64, Counters)>,
}
impl Baseline {
    // An adapter that just appeared may already contain the entire OS session.
    // New applications on an unchanged service start at zero instead.
    pub fn sample(&mut self, epoch: u64, current: Counters, apps: bool) -> Counters {
        let mut result = Counters::new();
        if let Some((id, old)) = &self.previous {
            if *id == epoch {
                for (key, b) in &current {
                    if let Some(prev) = old
                        .get(key)
                        .copied()
                        .or_else(|| apps.then_some(Bytes::default()))
                    {
                        let delta = b.delta(prev);
                        if delta.total() > 0 {
                            result.insert(key.clone(), delta);
                        }
                    }
                }
            }
        }
        self.previous = Some((epoch, current));
        result
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Direction {
    Download,
    Upload,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DivertFailure {
    Filter(u32),
    Open(u32),
    Receive(u32),
    Send(u32),
    Worker,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LimitError {
    pub direction: Direction,
    pub failure: DivertFailure,
}

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let direction = match self.direction {
            Direction::Download => "загрузка",
            Direction::Upload => "отдача",
        };
        write!(f, "WinDivert, {direction} — ")?;
        match self.failure {
            DivertFailure::Filter(pos) => write!(f, "ошибка фильтра в позиции {pos}"),
            DivertFailure::Open(code) => write!(f, "ошибка открытия, код Windows {code}"),
            DivertFailure::Receive(code) => write!(f, "ошибка приёма, код Windows {code}"),
            DivertFailure::Send(code) => write!(f, "ошибка отправки, код Windows {code}"),
            DivertFailure::Worker => write!(f, "сбой потока обработки"),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub epoch: u64,
    pub driver: bool,
    pub limits: Option<[u64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_error: Option<LimitError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firewall: Option<block::Report>,
    pub apps: Counters,
    pub active: HashMap<String, (u32, u32)>,
}
impl Snapshot {
    pub fn limit_mismatch(&self, desired: &Settings) -> Option<String> {
        if self.limits == desired.limits_enabled.then(|| desired.rates()) {
            return None;
        }
        Some(match (self.limits, self.limit_error) {
            (None, Some(error)) => format!("Лимит не действует. {error}"),
            (None, None) => {
                "Служба не включила лимит. Проверьте, что приложение и служба обновлены".to_string()
            }
            (Some(_), _) if desired.limits_enabled => {
                "Служба не применила запрошенные скорости".to_string()
            }
            _ => "Служба не отключила ограничение".to_string(),
        })
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub enum Command {
    // No target or rule data can be supplied by an IPC client.
    RefreshBlocks,
    Read,
    Disable,
    Limit([u64; 2]),
}
pub fn valid_rates(r: [u64; 2]) -> bool {
    r.iter().all(|v| (100_000..=500_000_000_000).contains(v))
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub autostart: bool,
    pub tray_speed: bool,
    pub limit_notifications: bool,
    pub limits_enabled: bool,
    pub auto_pause_at_limit: bool,
    pub theme_mode: String,
    pub diagnostics: bool,
    pub download_limit: f64,
    pub upload_limit: f64,
    pub daily_limit: f64,
    pub monthly_limit: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            autostart: false,
            tray_speed: true,
            limit_notifications: false,
            limits_enabled: false,
            auto_pause_at_limit: true,
            theme_mode: "dark".into(),
            diagnostics: false,
            download_limit: 10.,
            upload_limit: 10.,
            daily_limit: 10.,
            monthly_limit: 10.,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        [self.download_limit, self.upload_limit]
            .iter()
            .all(|x| (0.1..=500000.).contains(x))
            && [self.daily_limit, self.monthly_limit]
                .iter()
                .all(|x| (0.001..=1e9).contains(x))
            && matches!(self.theme_mode.as_str(), "dark" | "light")
    }
    pub fn rates(&self) -> [u64; 2] {
        [self.download_limit, self.upload_limit].map(|v| (v * 1e6).round() as u64)
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct State {
    pub settings: Settings,
    pub ledger: Ledger,
}
impl State {
    pub fn import(data: &[u8]) -> Option<Self> {
        use serde_json::Value;
        let input: Value = serde_json::from_slice(data).ok()?;
        let fields = input
            .as_object()?
            .iter()
            .map(|(k, v)| (k.trim_start_matches("flutter.").to_owned(), v.clone()))
            .collect();
        let json = Value::Object(fields);
        let mut state = Self::default();
        let options: Settings = serde_json::from_value(json.clone()).unwrap_or_default();
        if options.valid() {
            state.settings = options;
        }
        let to_bytes = |n: &Value| (n.as_f64().unwrap_or_default() * 1048576.).round() as u64;
        for key in ["trafficLedger", "dailyTotals"] {
            if let Some(old) = json[key]
                .as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
            {
                let usage = |b: &Value| Bytes(to_bytes(&b["d"]), to_bytes(&b["u"]));
                if let Some(days) = old.get("days").unwrap_or(&old).as_object() {
                    for (k, v) in days {
                        if let Ok(d) = k.parse() {
                            state.ledger.days.insert(
                                d,
                                if v.is_number() {
                                    Bytes(to_bytes(v), 0)
                                } else {
                                    usage(v)
                                },
                            );
                        }
                    }
                }
                if let Some(hours) = old["hours"].as_object() {
                    for (k, v) in hours {
                        state.ledger.hours.insert(k.clone(), usage(v));
                    }
                }
                break;
            }
        }
        Some(state)
    }
}

/// Counters are offsets from the calendar ledger. Resetting the same range
/// twice replaces those offsets, without subtracting any traffic twice.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(tag = "scope", rename_all = "lowercase", deny_unknown_fields)]
pub enum LimitReset {
    All { settings: bool },
    Period { from: NaiveDate, to: NaiveDate },
}
impl LimitReset {
    pub fn defaults(self) -> bool {
        matches!(self, Self::All { settings: true })
    }
}
#[derive(Serialize, Debug, PartialEq)]
pub struct LimitUsage {
    pub today: NaiveDate,
    pub daily: u64,
    pub monthly: u64,
    pub days: BTreeMap<NaiveDate, u64>,
}
impl Ledger {
    pub fn limit_usage(&self, today: NaiveDate) -> LimitUsage {
        let days: BTreeMap<_, _> = self
            .days
            .range(today.with_day(1).unwrap()..=today)
            .map(|(&date, &volume)| {
                let counted = volume.delta(day(&self.limit_offsets, date));
                (date, counted.total())
            })
            .collect();
        LimitUsage {
            today,
            daily: days.get(&today).copied().unwrap_or_default(),
            monthly: days.values().copied().fold(0, u64::saturating_add),
            days,
        }
    }
}
impl State {
    // When resetting settings, only commit the reset after Disable was acknowledged.
    pub fn reset_limits(
        &mut self,
        request: LimitReset,
        today: NaiveDate,
        reply: Option<&Snapshot>,
    ) -> Result<(), &'static str> {
        let first = today.with_day(1).unwrap();
        let (from, to) = match request {
            LimitReset::Period { from, to } if from <= to && from >= first && to <= today => {
                (from, to)
            }
            LimitReset::Period { .. } => return Err("Проверьте даты текущего месяца"),
            LimitReset::All { settings } => {
                if settings {
                    match reply {
                        None => return Err("Служба недоступна. Лимиты не сброшены"),
                        Some(s) if s.limits.is_some() => {
                            return Err("Служба не отключила ограничение. Лимиты не сброшены")
                        }
                        _ => {}
                    }
                    let defaults = Settings::default();
                    self.settings.limits_enabled = false;
                    self.settings.download_limit = defaults.download_limit;
                    self.settings.upload_limit = defaults.upload_limit;
                    self.settings.daily_limit = defaults.daily_limit;
                    self.settings.monthly_limit = defaults.monthly_limit;
                }
                (first, today)
            }
        };
        for (&date, &volume) in self.ledger.days.range(from..=to) {
            self.ledger.limit_offsets.insert(date, volume);
        }
        Ok(())
    }
}

// One independent deadline per direction. Preserve fractional sleep credit.
#[derive(Default)]
pub struct Pacer {
    next: u64,
    rate: u64,
}
impl Pacer {
    pub fn wait_ns(&mut self, now: u64, len: u32, rate: u64) -> u64 {
        if rate == 0 || len <= 256 {
            return 0;
        }
        if self.rate != rate {
            self.next = now;
            self.rate = rate
        }
        let elapsed = (u64::from(len) * 8_000_000_000) / rate;
        let wait = self.next.saturating_sub(now);
        self.next = self
            .next
            .max(now.saturating_sub(2_000_000))
            .saturating_add(elapsed);
        wait
    }
}
