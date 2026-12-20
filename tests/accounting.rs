use chrono::{DateTime, Duration, FixedOffset};
use traffic_limit::*;
fn time() -> DateTime<FixedOffset> {
    "2026-03-01T00:15:00+03:00".parse().unwrap()
}
fn read(name: &str, n: u64) -> Counters {
    [(name.to_owned(), Bytes(n, n * 2))].into()
}
#[test]
fn five_periods_across_month_end() {
    let t = time();
    let mut app = Application::default();
    for (age, n) in [
        (0, 1),
        (899, 2),
        (900, 4),
        (901, 8),
        (3599, 16),
        (3600, 32),
        (86400, 64),
        (87400, 128),
    ] {
        app.record(&(t - Duration::seconds(age)), Bytes(n, n * 2));
    }
    assert_eq!(
        app.periods(&t),
        [31, 7, 120, 7, 255].map(|n| Bytes(n, n * 2))
    );
}
#[test]
fn second_at_midnight_belongs_to_new_day() {
    let t = time() - Duration::minutes(15);
    let mut a = Application::default();
    a.record(&t, Bytes(0, 7));
    a.record(&(t - Duration::seconds(1)), Bytes(3, 0));
    assert_eq!(
        a.periods(&t),
        [
            Bytes(3, 7),
            Bytes(0, 7),
            Bytes(3, 0),
            Bytes(0, 7),
            Bytes(3, 7)
        ]
    );
}
#[test]
fn whole_month_includes_first_day_excludes_previous() {
    let t = time() + Duration::days(30);
    let mut a = Application::default();
    a.record(&time(), Bytes(4, 5));
    a.record(&(time() - Duration::days(1)), Bytes(0, 6));
    a.record(&t, Bytes(1, 1));
    assert_eq!(a.periods(&t)[3], Bytes(5, 6));
}
#[test]
fn dst_repeated_hour() {
    let t: DateTime<FixedOffset> = "2026-10-25T02:05:00+01:00".parse().unwrap();
    let mut a = Application::default();
    a.record(
        &"2026-10-25T02:10:00+02:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap(),
        Bytes(0, 1),
    );
    assert_eq!(a.periods(&t)[0], Bytes(0, 1));
}
#[test]
fn closed_apps_and_all_time_survive_pruning_and_restart() {
    let mut s = State::default();
    let t = time();
    s.ledger
        .apps
        .entry("редактор.exe".into())
        .or_default()
        .record(&t, Bytes(18, 9));
    s.ledger.record(&t, Bytes(18, 9));
    let future = t + Duration::days(405);
    s.ledger.prune(&future);
    let loaded: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert!(loaded.ledger.days.is_empty() && loaded.ledger.hours.is_empty());
    let p = loaded.ledger.apps["редактор.exe"].periods(&future);
    assert_eq!(p[..4], [Bytes(0, 0); 4]);
    assert_eq!(p[4], Bytes(18, 9));
}
#[test]
fn migration_preserves_ledger_and_preferences() {
    let s=State::import(br#"{"flutter.trafficLedger":"{\"hours\":{\"2026-03-01T00\":{\"d\":0.5,\"u\":1}},\"days\":{\"2026-03-01\":{\"d\":0.5,\"u\":1}}}","flutter.monthlyLimit":300,"flutter.diagnostics":true}"#).unwrap();
    let d = time().date_naive();
    assert_eq!(s.ledger.summary(d)[3], Bytes(524288, 1048576));
    assert_eq!(s.ledger.charts(d)[0][0], Bytes(524288, 1048576));
    assert_eq!(s.settings.monthly_limit, 300.);
    assert!(s.settings.diagnostics);
    assert!(s.ledger.apps.is_empty());
}
#[test]
fn legacy_daily_and_corrupt_input() {
    assert!(State::import(b"bad json").is_none());
    let s = State::import(br#"{"dailyTotals":"{\"2026-03-01\":2}"}"#).unwrap();
    assert_eq!(s.ledger.summary(time().date_naive())[0], Bytes(2097152, 0));
}
#[test]
fn adapters_do_not_book_first_read_or_negative_delta() {
    let mut b = Baseline::default();
    assert!(b.sample(0, read("A", 88888), false).is_empty());
    assert!(b.sample(0, read("A", 1), false).is_empty());
    assert_eq!(b.sample(0, read("A", 4), false), read("A", 3));
    assert!(b.sample(0, read("B", 8888), false).is_empty());
    assert!(b.sample(0, read("A", 5555), false).is_empty());
}
#[test]
fn new_process_and_service_restart() {
    let mut b = Baseline::default();
    assert!(b.sample(1, read("a", 80), true).is_empty());
    assert_eq!(b.sample(1, read("b", 123), true), read("b", 123));
    assert!(b.sample(2, read("b", 200), true).is_empty());
    assert_eq!(b.sample(2, read("b", 210), true), read("b", 10));
}
#[test]
fn week_starts_monday_and_leap_month_has_29_days() {
    let t: DateTime<FixedOffset> = "2024-02-26T08:30:00+03:00".parse().unwrap();
    let d = t.date_naive();
    let mut l = Ledger::default();
    l.record(&t, Bytes(1, 1));
    l.record(&(t - Duration::days(1)), Bytes(1, 3));
    assert_eq!(l.summary(d)[2], Bytes(1, 1));
    assert_eq!(l.charts(d).map(|v| v.len()), [24, 24, 7, 29, 12]);
    assert_eq!(l.charts(d)[4][1], Bytes(2, 4));
}
#[test]
fn decimal_rates_and_input_limits() {
    assert_eq!(Bytes(125000, 250000).rate(1.), [1., 2.]);
    assert!(valid_rates([100000, 500000000000]));
    assert!(!valid_rates([99999, 0]));
    let mut s = Settings {
        download_limit: f64::NAN,
        ..Default::default()
    };
    assert!(!s.valid());
    s.download_limit = 0.1;
    assert!(s.valid());
    assert_eq!(s.rates()[0], 100000);
}
#[test]
fn direction_pacing_and_small_control_packets() {
    let mut down = Pacer::default();
    let mut up = Pacer::default();
    assert_eq!(down.wait_ns(0, 1000, 1_000_000), 0);
    assert_eq!(down.wait_ns(100, 256, 1_000_000), 0);
    assert_eq!(up.wait_ns(1000, 1000, 1_000_000), 0);
    assert_eq!(down.wait_ns(2000, 1000, 1_000_000), 7_998_000);
    assert_eq!(down.wait_ns(3000, 1000, 2_000_000), 0);
}
#[test]
fn version_and_protocol() {
    let parts: Vec<u8> = VERSION.split('.').map(|s| s.parse().unwrap()).collect();
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|n| *n <= 99));
    assert!(serde_json::from_str::<Command>("--disable anything").is_err());
    assert_eq!(
        serde_json::from_slice::<Command>(&serde_json::to_vec(&Command::Read).unwrap()).unwrap(),
        Command::Read
    );
}

#[test]
fn limit_failure_reports_direction_operation_and_code() {
    let desired = Settings {
        limits_enabled: true,
        ..Default::default()
    };
    for (direction, label) in [
        (Direction::Download, "загрузка"),
        (Direction::Upload, "отдача"),
    ] {
        for (failure, detail) in [
            (DivertFailure::Filter(61), "61"),
            (DivertFailure::Open(577), "577"),
            (DivertFailure::Receive(232), "232"),
            (DivertFailure::Send(1232), "1232"),
            (DivertFailure::Worker, "потока"),
        ] {
            let original = Snapshot {
                limit_error: Some(LimitError { direction, failure }),
                ..Default::default()
            };
            let reply: Snapshot =
                serde_json::from_slice(&serde_json::to_vec(&original).unwrap()).unwrap();
            let reason = reply.limit_mismatch(&desired).unwrap();
            assert!(
                reason.contains(label) && reason.contains(detail),
                "{reason}"
            );
            assert!(reply.limit_mismatch(&Settings::default()).is_none());
        }
    }
}

#[test]
fn limit_confirmation_requires_both_requested_rates() {
    let desired = Settings {
        limits_enabled: true,
        download_limit: 6.25,
        upload_limit: 1.75,
        ..Default::default()
    };
    let mut reply = Snapshot::default();
    assert!(reply.limit_mismatch(&desired).is_some());
    reply.limits = Some([6_250_000, 1_750_000]);
    assert!(reply.limit_mismatch(&desired).is_none());
    assert!(reply.limit_mismatch(&Settings::default()).is_some());
    reply.limits = Some([6_250_000, 1_000_000]);
    assert!(reply.limit_mismatch(&desired).is_some());
}

#[test]
fn older_service_reply_without_error_remains_readable() {
    let reply: Snapshot =
        serde_json::from_str(r#"{"epoch":4,"driver":true,"limits":null,"active":{},"apps":{}}"#)
            .unwrap();
    assert_eq!(reply.limit_error, None);
    assert!(reply
        .limit_mismatch(&Settings {
            limits_enabled: true,
            ..Default::default()
        })
        .is_some());
}

#[test]
fn network_block_requires_literal_local_executable() {
    for s in [
        r"foo.exe",
        r"C:\a\..\foo.exe",
        r"\\remote\app.exe",
        r"C:\a\*.exe",
        r"C:\%TEMP%\foo.exe",
        r"C:\a.exe:other.exe",
        r"C:\a\bar.sys",
        r#"C:\a" --other.exe"#,
        "C:\\\n.exe",
        "C:\\\u{202e}foo.exe",
        "System",
    ] {
        assert!(!block::valid_path(s), "{s}");
    }
    assert!(block::same_name(
        r"C:\Мои файлы & (x86)\Клиент.EXE",
        "клиент.exe"
    ));
    assert!(!block::same_name(r"C:\a\Клиент.exe", "other.exe"));
}

#[test]
fn firewall_ownership_distinguishes_copies_and_directions() {
    let path = r"C:\one\App.exe";
    let rule = block::rule_name(path, true);
    assert!(block::owned(r"c:\ONE\app.exe", true, &rule, block::OWNER));
    assert!(!block::owned(r"C:\two\App.exe", true, &rule, block::OWNER));
    assert!(!block::owned(path, false, &rule, block::OWNER));
    assert!(!block::owned(path, true, &rule, "someone else"));
}

#[test]
fn firewall_aborted_pair_keeps_preexisting_rules() {
    for first in [false, true] {
        let mut removed = vec![];
        let result = block::install_pair(
            [first, false],
            |out| if out { Err("failed") } else { Ok(()) },
            |out| removed.push(out),
        );
        assert_eq!(result, Err("failed"));
        assert_eq!(removed, if first { vec![] } else { vec![false] });
    }
}
#[test]
fn firewall_pair_is_idempotent() {
    for existing in [[false, false], [true, true], [false, true], [true, false]] {
        let mut after = existing;
        block::install_pair(
            existing,
            |out| {
                assert!(!after[out as usize]);
                after[out as usize] = true;
                Ok::<_, ()>(())
            },
            |_| panic!(),
        )
        .unwrap();
        assert_eq!(after, [true, true]);
    }
}

#[test]
fn existing_edge_pair_restored_without_blocking_webview_or_other_copy() {
    use std::collections::BTreeMap;
    let edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    let view = r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\msedgewebview2.exe";
    let beta = r"D:\Edge Beta\msedge.exe";
    let mut sessions = BTreeMap::new();
    let pairs = BTreeMap::from([(edge.to_string(), [true, true])]);
    let report = block::reconcile(
        &mut sessions,
        &pairs,
        |x| *x == 4,
        |p| {
            assert_eq!(p, edge);
            Ok(4)
        },
    );
    assert_eq!(report.verified, [block::rule_name(edge, true)]);
    assert!(!sessions.contains_key(view));
    assert!(!sessions.contains_key(beta));
    let wire = serde_json::to_string(&report).unwrap();
    assert!(!wire.contains("Program Files"));
    assert_eq!(report, serde_json::from_str(&wire).unwrap());
    assert_eq!(
        report,
        block::reconcile(
            &mut sessions,
            &pairs,
            |x| *x == 4,
            |_| panic!("reinstalled active filters")
        )
    );
}

#[test]
fn wfp_unconfirmed_is_not_success_and_retry_recovers() {
    use std::collections::BTreeMap;
    let path = r"C:\Edge\msedge.exe";
    let pairs = BTreeMap::from([(path.into(), [true, true])]);
    let mut sessions = BTreeMap::new();
    for count in 0..4 {
        let r = block::reconcile(&mut sessions, &pairs, |v| *v == 4, |_| Ok(count));
        assert!(r.verified.is_empty());
        assert_eq!(r.errors.len(), 1);
        assert!(sessions.is_empty());
    }
    let r = block::reconcile(
        &mut sessions,
        &pairs,
        |_| true,
        |_| Err("WFP Add 0x00000005".into()),
    );
    assert_eq!(
        r.errors[&block::rule_name(path, true)],
        "WFP Add 0x00000005"
    );
    assert!(r.verified.is_empty());
    sessions.insert(path.into(), 2);
    let r = block::reconcile(&mut sessions, &pairs, |v| *v == 4, |_| Ok(4));
    assert!(r.errors.is_empty());
    assert_eq!(r.verified.len(), 1);
}

#[test]
fn unblock_or_disabled_rule_releases_only_its_session() {
    use std::collections::BTreeMap;
    let edge = r"C:\Edge\msedge.exe";
    let other = r"C:\Other\test.exe";
    for pair in [[false, false], [false, true], [true, false]] {
        let pairs = BTreeMap::from([(edge.into(), pair), (other.into(), [true, true])]);
        let mut sessions = BTreeMap::from([(edge.into(), 1), (other.into(), 2)]);
        let r = block::reconcile(&mut sessions, &pairs, |_| true, |_| panic!());
        assert_eq!(r.verified, [block::rule_name(other, true)]);
        assert_eq!(sessions, BTreeMap::from([(other.into(), 2)]));
        block::reconcile(&mut sessions, &BTreeMap::new(), |_| true, |_| panic!());
        assert!(sessions.is_empty());
    }
}

#[test]
fn refresh_ipc_cannot_specify_a_target() {
    assert_eq!(
        serde_json::to_string(&Command::RefreshBlocks).unwrap(),
        r#""RefreshBlocks""#
    );
    assert!(serde_json::from_str::<Command>(r#"{"RefreshBlocks":"C:\\bad.exe"}"#).is_err());
    let mut sessions = std::collections::BTreeMap::<String, usize>::new();
    let invalid = [
        (r"\\remote\edge.exe".into(), [true, true]),
        ("*.exe".into(), [true, true]),
    ]
    .into();
    let r = block::reconcile(&mut sessions, &invalid, |_| true, |_| panic!());
    assert_eq!(r, block::Report::default());
}

fn reset_fixture() -> (State, DateTime<FixedOffset>) {
    let now = time() + Duration::days(19);
    let mut state = State::default();
    state.settings.monthly_limit = 300.;
    state.settings.download_limit = 50.;
    state.settings.theme_mode = "light".into();
    state.settings.auto_pause_at_limit = false;
    state.settings.limit_notifications = true;
    for days in 0..4 {
        let at = now - Duration::days(days);
        let b = Bytes(100, 50);
        state.ledger.record(&at, b);
        state
            .ledger
            .apps
            .entry("msedge.exe".into())
            .or_default()
            .record(&at, b);
    }
    (state, now)
}
#[test]
fn reset_inclusive_dates_without_erasing_history() {
    let (mut state, now) = reset_fixture();
    let date = now.date_naive();
    let totals = state.ledger.summary(date);
    let charts = state.ledger.charts(date);
    let app = state.ledger.apps["msedge.exe"].periods(&now);
    let settings = state.settings.clone();
    let req: LimitReset =
        serde_json::from_str(r#"{"scope":"period","from":"2026-03-18","to":"2026-03-19"}"#)
            .unwrap();
    state.reset_limits(req, date, None).unwrap();
    let usage = state.ledger.limit_usage(date);
    assert_eq!((usage.daily, usage.monthly), (150, 300));
    assert_eq!(state.settings, settings);
    assert_eq!(state.ledger.summary(date), totals);
    assert_eq!(state.ledger.charts(date), charts);
    assert_eq!(state.ledger.apps["msedge.exe"].periods(&now), app);
    state.reset_limits(req, date, None).unwrap();
    assert_eq!(state.ledger.limit_usage(date), usage);
    state
        .reset_limits(
            LimitReset::Period {
                from: date - Duration::days(1),
                to: date,
            },
            date,
            None,
        )
        .unwrap();
    let usage = state.ledger.limit_usage(date);
    assert_eq!((usage.daily, usage.monthly), (0, 150));
}
#[test]
fn quota_reset_persists_and_new_bytes_count_immediately() {
    let (mut state, now) = reset_fixture();
    let today = now.date_naive();
    state.settings.limits_enabled = true;
    let settings = state.settings.clone();
    let req = LimitReset::All { settings: false };
    state.reset_limits(req, today, None).unwrap();
    let mut state: State = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
    assert_eq!(state.settings, settings);
    assert_eq!(state.ledger.limit_usage(today).monthly, 0);
    state.ledger.record(&now, Bytes(7, 11));
    let usage = state.ledger.limit_usage(today);
    assert_eq!((usage.daily, usage.monthly), (18, 18));
    assert_eq!(state.ledger.summary(today)[3].total(), 618);
    let next = now + Duration::days(1);
    state.ledger.record(&next, Bytes(2, 1));
    let usage = state.ledger.limit_usage(next.date_naive());
    assert_eq!((usage.daily, usage.monthly), (3, 21));
    let april = now + Duration::days(12);
    state.ledger.record(&april, Bytes(1, 1));
    state.ledger.prune(&april);
    let usage = state.ledger.limit_usage(april.date_naive());
    assert_eq!((usage.daily, usage.monthly), (2, 2));
    assert_eq!(state.ledger.summary(today)[3].total(), 618);
}
#[test]
fn reject_invalid_limit_reset_without_mutating_usage() {
    let (mut state, now) = reset_fixture();
    let today = now.date_naive();
    let before = state.ledger.limit_usage(today);
    for (a, b) in [(-1, -2), (-2, 1), (-20, 0)] {
        assert!(state
            .reset_limits(
                LimitReset::Period {
                    from: today + Duration::days(a),
                    to: today + Duration::days(b)
                },
                today,
                None
            )
            .is_err());
    }
    assert_eq!(state.ledger.limit_usage(today), before);
    for bad in [
        r#"{}"#,
        r#"{"scope":"all"}"#,
        r#"{"scope":"period","settings":true,"from":"2026-03-01","to":"2026-03-02"}"#,
        r#"{"scope":"period","from":"2026-02-31","to":"2026-03-02"}"#,
    ] {
        assert!(serde_json::from_str::<LimitReset>(bad).is_err());
    }
}
#[test]
fn setting_reset_requires_disable_ack_and_preserves_preferences() {
    let (mut state, now) = reset_fixture();
    let today = now.date_naive();
    state.settings.limits_enabled = true;
    let old = state.settings.clone();
    let req: LimitReset = serde_json::from_str(r#"{"scope":"all","settings":true}"#).unwrap();
    let active = Snapshot {
        limits: Some(old.rates()),
        ..Default::default()
    };
    for reply in [None, Some(&active)] {
        assert!(state.reset_limits(req, today, reply).is_err());
        assert_eq!(old, state.settings);
        assert_eq!(state.ledger.limit_usage(today).monthly, 600);
    }
    state
        .reset_limits(req, today, Some(&Snapshot::default()))
        .unwrap();
    assert_eq!(state.ledger.limit_usage(today).monthly, 0);
    assert_eq!(
        state.settings,
        Settings {
            theme_mode: "light".into(),
            auto_pause_at_limit: false,
            limit_notifications: true,
            ..Default::default()
        }
    );
}
#[test]
fn prior_state_counts_all_traffic_before_first_reset() {
    let (state, now) = reset_fixture();
    let json = serde_json::to_string(&state).unwrap();
    assert!(!json.contains("limit_offsets"));
    let state: State = serde_json::from_str(&json).unwrap();
    let usage = state.ledger.limit_usage(now.date_naive());
    assert_eq!((usage.daily, usage.monthly), (150, 600));
}
