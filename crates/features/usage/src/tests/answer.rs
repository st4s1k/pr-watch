use prw_core::cli::provider::MockProvider;
use prw_core::cli::usagegroup::UsageGroup;
use prw_core::plan::Plan;
use prw_store::keep;
use prw_store::store;
use serde_json::{json, Value};

use super::*;
use prw_types::fresh_dir;

const NOW: i64 = 1_793_793_600;
const WEEK_RESET: &str = "2026-11-08T00:00:00+00:00";

fn plan(window: bool, kind: Option<&str>) -> Plan {
    Plan {
        week: 37.0,
        week_reset: WEEK_RESET.into(),
        window: window.then_some(52.0),
        window_reset: window.then(|| "2026-11-04T14:00:00.000000+00:00".into()),
        kind: kind.map(String::from),
    }
}

struct FakeAgyUsage;

impl AgyUsage for FakeAgyUsage {
    fn groups(
        &self,
        _state_dir: &StateDir,
    ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
        Ok(Vec::new())
    }
}

fn lines_of(name: &str, read: Plan, prep: impl FnOnce(&StateDir, &Db)) -> Vec<String> {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let dir = fresh_dir(&format!("prw-answer-{name}"));
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    let state_dir = StateDir::new(&dir);
    Settings::put(&state_dir, &["usage", "read"], json!(true)).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    prep(&state_dir, &conn);
    let mut link = MockProvider::new();
    link.expect_plan().returning(move || Ok(read.clone()));

    let tab = Answer::new(
        &mut conn,
        &state_dir,
        &link,
        &FakeAgyUsage,
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();

    drop(conn);
    std::fs::remove_dir_all(&dir).ok();
    assert!(tab["failed"].is_null(), "{tab}");
    serde_json::from_value(tab["lines"].clone()).unwrap()
}

fn head_of(name: &str, read: Plan) -> String {
    lines_of(name, read, |_, _| {}).remove(0)
}

fn learned(conn: &Db) {
    for span in Span::ALL {
        keep::Keep::on(conn)
            .note_put("usage-per-point", span.name(), "2.0")
            .unwrap();
    }
}

fn unused_provider() -> MockProvider {
    let mut link = MockProvider::new();
    link.expect_plan().times(0);
    link
}

fn json(answer: UsageAnswer) -> Value {
    serde_json::to_value(answer).unwrap()
}
#[test]
fn the_tab_shows_only_the_limits_the_plan_has_with_its_name() {
    let week = "Your whole week: 37 % used · resets Sun 00:00";
    assert_eq!(
        head_of("ultra", plan(false, Some("ultra"))),
        format!("Ultra · {week} · read 12:00")
    );
    assert_eq!(
        head_of("max", plan(false, Some("max"))),
        format!("Max · {week} · read 12:00")
    );
    assert_eq!(
        head_of("pro", plan(true, Some("pro"))),
        format!("Pro · {week} · 5 h window 52 % · read 12:00")
    );
    assert_eq!(
        head_of("none", plan(true, None)),
        format!("{week} · 5 h window 52 % · read 12:00")
    );
}

#[test]
fn the_share_line_shows_only_without_a_limit() {
    let share = format!(
        "of your week on {}",
        prw_types::System::current().this_computer()
    );
    let free = lines_of("share-free", plan(true, None), |_, conn| learned(conn));
    assert!(free.iter().any(|line| line.contains(&share)), "{free:?}");
    let limited = lines_of("share-limited", plan(true, None), |state_dir, conn| {
        learned(conn);
        Settings::put(state_dir, &["usage", "week"], json!(20)).unwrap();
        Settings::put(state_dir, &["usage", "window"], json!(10)).unwrap();
    });
    assert!(
        limited.iter().all(|line| !line.contains("PR Watch:")),
        "{limited:?}"
    );
}

struct OneAgyGroup;

impl AgyUsage for OneAgyGroup {
    fn groups(
        &self,
        _state_dir: &StateDir,
    ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
        Ok(vec![UsageGroup {
            name: "Gemini Pro".into(),
            description: String::new(),
            buckets: vec![prw_core::cli::usagebucket::UsageBucket {
                id: "b1".into(),
                name: "5-hour".into(),
                window: "5h".into(),
                remaining_fraction: 0.75,
                reset_time: "2026-12-12T00:00:00Z".into(),
            }],
        }])
    }
}

#[test]
fn agy_only_omits_claude_read_and_spend_and_claude_only_omits_agy_meters() {
    let dir = std::env::temp_dir().join(format!("prw-answer-provider-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let empty_bin = dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    Providers::clear_cache();

    let agy_dir = dir.join("agy-only");
    std::fs::create_dir_all(&agy_dir).unwrap();
    let agy_state = StateDir::new(&agy_dir);
    Settings::put(&agy_state, &["sessions", "cli"], json!("agy")).unwrap();
    Settings::put(&agy_state, &["usage", "read"], json!(true)).unwrap();
    let mut agy_conn = store::open(&agy_state.db()).unwrap();
    let agy_link = unused_provider();
    let agy_tab = Answer::new(
        &mut agy_conn,
        &agy_state,
        &agy_link,
        &OneAgyGroup,
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();

    Providers::clear_cache();
    let claude_dir = dir.join("claude-only");
    std::fs::create_dir_all(&claude_dir).unwrap();
    let claude_state = StateDir::new(&claude_dir);
    Settings::put(&claude_state, &["sessions", "cli"], json!("claude")).unwrap();
    Settings::put(&claude_state, &["usage", "read"], json!(false)).unwrap();
    let mut claude_conn = store::open(&claude_state.db()).unwrap();
    let claude_link = unused_provider();
    let claude_tab = Answer::new(
        &mut claude_conn,
        &claude_state,
        &claude_link,
        &OneAgyGroup,
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    Providers::clear_cache();
    drop(agy_conn);
    drop(claude_conn);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(agy_tab["hasClaude"], json!(false));
    assert_eq!(agy_tab["hasAgy"], json!(true));
    assert_eq!(agy_tab["read"], json!(false));
    assert_eq!(agy_tab["spend"], json!(""));
    assert_eq!(agy_tab["agyMeters"].as_array().unwrap().len(), 1);

    assert_eq!(claude_tab["hasClaude"], json!(true));
    assert_eq!(claude_tab["hasAgy"], json!(false));
    assert_eq!(claude_tab["agyMeters"], json!([]));
}

#[test]
fn agy_only_emits_sources_with_kpis_week_day_5h_and_caller_split() {
    use crate::agy::SourceId;
    use crate::series::Series;

    struct PoolAgy(i64, i64);
    impl AgyUsage for PoolAgy {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
            Ok(vec![UsageGroup {
                name: "Gemini Pro".into(),
                description: String::new(),
                buckets: vec![
                    prw_core::cli::usagebucket::UsageBucket {
                        id: "g-5h".into(),
                        name: "5-hour".into(),
                        window: "5h".into(),
                        remaining_fraction: 0.65,
                        reset_time: prw_types::clock::stamp(self.0),
                    },
                    prw_core::cli::usagebucket::UsageBucket {
                        id: "g-7d".into(),
                        name: "Weekly".into(),
                        window: "7d".into(),
                        remaining_fraction: 0.72,
                        reset_time: prw_types::clock::stamp(self.1),
                    },
                ],
            }])
        }
    }

    let dir = std::env::temp_dir().join(format!("prw-answer-sources-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let empty_bin = dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    Providers::clear_cache();

    let agy_dir = dir.join("agy-only");
    std::fs::create_dir_all(&agy_dir).unwrap();
    let agy_state = StateDir::new(&agy_dir);
    Settings::put(&agy_state, &["sessions", "cli"], json!("agy")).unwrap();
    Settings::put(&agy_state, &["usage", "mode"], json!("calendar")).unwrap();
    Settings::put(&agy_state, &["usage", "points"], json!(10)).unwrap();
    let mut conn = store::open(&agy_state.db()).unwrap();

    let week_reset = NOW + 4 * 86_400;
    let week_start = week_reset - 7 * 86_400;
    Series::keep_source(
        &mut conn,
        SourceId::AgyGemini,
        week_start,
        NOW - 3600,
        22.0,
        8.0,
    )
    .unwrap();
    Series::keep_source(
        &mut conn,
        SourceId::AgyGemini,
        week_start,
        NOW - 1800,
        25.0,
        9.0,
    )
    .unwrap();

    let link = unused_provider();
    let tab = Answer::new(
        &mut conn,
        &agy_state,
        &link,
        &PoolAgy(NOW + 7200, week_reset),
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    Providers::clear_cache();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(tab["hasClaude"], json!(false));
    assert_eq!(tab["hasAgy"], json!(true));
    let sources = tab["sources"].as_array().expect("sources array");
    assert_eq!(sources.len(), 1);
    let src = &sources[0];
    assert_eq!(src["id"], json!("agy-gemini"));
    assert!(src["kpis"]["fiveHour"]["value"].is_string());
    assert!(src["kpis"]["week"]["value"].is_string());
    assert!(src["kpis"]["calendar"]["value"].is_string());
    assert!(src["kpis"]["runsOut"]["value"].is_string());
    assert!(src["week"]["total"].as_array().unwrap().len() >= 2);
    assert!(src["week"]["prwatch"].as_array().unwrap().len() >= 2);
    assert!(src["week"]["sessions"].as_array().unwrap().len() >= 2);
    assert_eq!(src["days"].as_array().unwrap().len(), 4);
    assert!(src["fiveHour"].is_object());
}

#[test]
fn prior_week_snaps_are_excluded_from_week_follow_anchor_and_day_series() {
    use crate::agy::SourceId;
    use crate::limits::{Limits, Mode};
    use crate::series::Snap;
    use crate::sourcechart::{SourceInput, SourceView};

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_reset = 1_794_441_600;
    let week_start = week_reset - 7 * 86_400;
    let now = week_start + 900;
    let snaps = [
        Snap {
            at: week_start - 3600,
            total: 88.0,
            prwatch: 33.0,
        },
        Snap {
            at: week_start - 1800,
            total: 90.0,
            prwatch: 35.0,
        },
    ];
    let limits = Limits {
        mode: Mode::Calendar,
        follow_line: true,
        ..Limits::default()
    };
    let view = SourceView::json(&SourceInput {
        id: SourceId::Claude,
        plan: "Max",
        week_used: 4.0,
        week_reset,
        window_used: None,
        window_reset: None,
        read_at: now,
        prwatch_used: 1.0,
        snaps: &snaps,
        limits: &limits,
        held_line: "",
        held_week: false,
        now,
    });
    let total = view["week"]["total"].as_array().unwrap();
    assert!(
        total.iter().all(|pt| pt[1].as_f64().unwrap() <= 4.0),
        "{total:?}"
    );
    let day0 = &view["days"][0];
    assert!(day0["base"].as_f64().unwrap() <= 4.0, "{day0}");
    let week_line = view["week"]["weekLine"].as_array().unwrap();
    assert_eq!(week_line[0][1].as_f64().unwrap(), 4.0);
}

#[test]
fn whole_and_workdays_runs_out_do_not_use_calendar_pause_curve() {
    use crate::agy::SourceId;
    use crate::limits::{Limits, Mode};
    use crate::series::Snap;
    use crate::sourcechart::{SourceInput, SourceView};

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_reset = 1_794_441_600;
    let week_start = week_reset - 7 * 86_400;
    let now = week_start + 30 * 3600;
    let snaps = [
        Snap {
            at: now - 7200,
            total: 32.0,
            prwatch: 10.0,
        },
        Snap {
            at: now - 3600,
            total: 36.0,
            prwatch: 11.0,
        },
        Snap {
            at: now,
            total: 40.0,
            prwatch: 12.0,
        },
    ];
    let whole_view = SourceView::json(&SourceInput {
        id: SourceId::Claude,
        plan: "Max",
        week_used: 40.0,
        week_reset,
        window_used: None,
        window_reset: None,
        read_at: now,
        prwatch_used: 12.0,
        snaps: &snaps,
        limits: &Limits {
            mode: Mode::Whole,
            ..Limits::default()
        },
        held_line: "",
        held_week: false,
        now,
    });
    assert_eq!(whole_view["kpis"]["runsOut"]["tone"], json!("red"));
    let whole_out = whole_view["week"]["runOut"]["x"].as_f64().unwrap();
    assert!(whole_out < 55.0, "{whole_view}");

    let work_view = SourceView::json(&SourceInput {
        id: SourceId::Claude,
        plan: "Max",
        week_used: 40.0,
        week_reset,
        window_used: None,
        window_reset: None,
        read_at: now,
        prwatch_used: 12.0,
        snaps: &snaps,
        limits: &Limits {
            mode: Mode::Workdays,
            keep_day: 25.0,
            ..Limits::default()
        },
        held_line: "",
        held_week: false,
        now,
    });
    let zig = work_view["week"]["zig"].as_array().unwrap();
    let empty: &[serde_json::Value] = &[];
    assert_ne!(zig.as_slice(), empty);
    assert!(
        zig.iter().all(|pt| pt[1].as_f64().unwrap() >= 40.0),
        "{zig:?}"
    );
    let work_out = work_view["week"]["runOut"]["x"].as_f64().unwrap();
    assert!(
        work_out > 80.0,
        "workdays reserve holds until later workdays: {work_view}"
    );
}

#[test]
fn partial_day_bounds_start_hour_and_floor_round_down_to_tens() {
    use crate::day::DayBuilder;
    use crate::limits::{Limits, Mode};
    use crate::series::Snap;

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_start = 1_793_836_800 + 9 * 3600;
    let now = week_start + 3 * 3600;
    let snaps = [
        Snap {
            at: week_start,
            total: 23.4,
            prwatch: 10.0,
        },
        Snap {
            at: now,
            total: 27.0,
            prwatch: 12.0,
        },
    ];
    let days = DayBuilder::build_typed(
        week_start,
        now,
        &snaps,
        27.0,
        12.0,
        &Limits {
            mode: Mode::Whole,
            ..Limits::default()
        },
        None,
    );
    assert_eq!(days.len(), 1);
    let first = &days[0];
    assert_eq!(first.start_hour, 9);
    assert_eq!(first.end - first.start, 15 * 3600);
    assert_eq!(first.hours.len(), 15);
    assert_eq!(first.floor, 20.0);

    let end_days = DayBuilder::build_typed(
        week_start,
        week_start + 7 * 86_400 - 3600,
        &snaps,
        27.0,
        12.0,
        &Limits {
            mode: Mode::Whole,
            ..Limits::default()
        },
        None,
    );
    let last = end_days.last().unwrap();
    assert_eq!(last.start_hour, 0);
    assert_eq!(last.end - last.start, 9 * 3600);
    assert_eq!(last.hours.len(), 9);
}

#[test]
fn day_hours_preserve_post_refill_climb_and_valid_bounds() {
    use crate::agy::SourceId;
    use crate::day::DayBuilder;
    use crate::limits::{Limits, Mode};
    use crate::series::Snap;
    use crate::sourcechart::{SourceInput, SourceView};

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_start = 1_793_836_800;
    let week_reset = week_start + 7 * 86_400;
    let now = week_start + 7200;
    let snaps = [
        Snap {
            at: week_start,
            total: 60.0,
            prwatch: 20.0,
        },
        Snap {
            at: week_start + 3600,
            total: 67.0,
            prwatch: 22.0,
        },
        Snap {
            at: week_start + 3600 + 900,
            total: 0.0,
            prwatch: 0.0,
        },
        Snap {
            at: week_start + 3600 + 1800,
            total: 5.3,
            prwatch: 1.3,
        },
        Snap {
            at: week_start + 3600 + 2700,
            total: 8.0,
            prwatch: 2.0,
        },
    ];
    let limits = Limits {
        mode: Mode::Calendar,
        follow_line: true,
        ..Limits::default()
    };
    let days = DayBuilder::build_typed(week_start, now, &snaps, 8.0, 2.0, &limits, None);
    let day = &days[0];
    assert_eq!(day.hours[0].total, 7.0);
    assert_eq!(day.hours[0].prwatch, 2.0);
    assert_eq!(day.hours[0].sessions, 5.0);
    assert_eq!(day.hours[1].total, 8.0);
    assert_eq!(day.hours[1].prwatch, 2.0);
    assert_eq!(day.hours[1].sessions, 6.0);
    assert!(day
        .hours
        .iter()
        .all(|h| h.total >= 0.0 && h.prwatch >= 0.0 && h.sessions >= 0.0 && h.prwatch <= h.total));
    assert_eq!(day.totals.total, 15.0);
    assert_eq!(day.totals.prwatch, 4.0);
    assert_eq!(day.totals.sessions, 11.0);
    assert_eq!(day.floor, 0.0);
    assert!(day.high >= 67.0);
    assert!(day
        .used
        .iter()
        .all(|p| p[1] >= day.floor && p[1] <= day.high));

    let view = SourceView::typed(&SourceInput {
        id: SourceId::AgyGemini,
        plan: "",
        week_used: 8.0,
        week_reset,
        window_used: Some(25.0),
        window_reset: Some(now + 3 * 3600),
        read_at: now,
        prwatch_used: 2.0,
        snaps: &snaps,
        limits: &limits,
        held_line: "",
        held_week: false,
        now,
    });
    assert!(view.week.sessions.iter().all(|p| p[1] >= 0.0));
    assert!(view.week.total.iter().any(|p| p[1] == 0.0));
    assert_eq!(view.week.total.last().unwrap()[1], 8.0);
    let fh = view.five_hour.expect("5h series");
    assert!(fh.used_pts.iter().all(|p| p[1] >= 0.0 && p[1] <= 100.0));
    assert!(fh.prwatch_pts.iter().all(|p| p[1] >= 0.0 && p[1] <= 100.0));
}

#[test]
fn dual_provider_source_hold_pill_matches_held_source_only() {
    use crate::agy::SourceId;
    use crate::held::Held;

    struct DualAgy(i64);
    impl AgyUsage for DualAgy {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
            Ok(vec![UsageGroup {
                name: "Claude and GPT".into(),
                description: String::new(),
                buckets: vec![prw_core::cli::usagebucket::UsageBucket {
                    id: "c-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 0.70,
                    reset_time: prw_types::clock::stamp(self.0),
                }],
            }])
        }
    }

    let dir = fresh_dir("prw-answer-hold-pill");
    let empty_bin = dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    Providers::clear_cache();

    let state_dir = StateDir::new(&dir);
    Settings::put(&state_dir, &["sessions", "cli"], json!("claude")).unwrap();
    Settings::put(
        &state_dir,
        &["sessions", "provider_rules"],
        json!([{"session": "review", "cli": "agy"}]),
    )
    .unwrap();
    Settings::put(&state_dir, &["usage", "read"], json!(true)).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    keep::Keep::on(&conn)
        .note_put("usage-per-point", "week", "10.0")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put("usage-per-point", "window", "10.0")
        .unwrap();
    let week_reset = NOW + 4 * 86_400;
    let plan_data = Plan {
        week: 40.0,
        week_reset: prw_types::clock::stamp(week_reset),
        window: Some(20.0),
        window_reset: Some(prw_types::clock::stamp(NOW + 3600)),
        kind: Some("max".into()),
    };
    let mut link = MockProvider::new();
    link.expect_plan().returning(move || Ok(plan_data.clone()));

    Held::put_wait(
        &mut conn,
        SourceId::Claude,
        "review",
        "pace gate",
        NOW + 3600,
    )
    .unwrap();
    let tab1 = Answer::new(
        &mut conn,
        &state_dir,
        &link,
        &DualAgy(week_reset),
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();
    let sources1 = tab1["sources"].as_array().unwrap();
    assert_eq!(sources1.len(), 2, "{tab1}");
    let claude1 = sources1.iter().find(|s| s["id"] == "claude").unwrap();
    let agy1 = sources1.iter().find(|s| s["id"] == "agy-claude").unwrap();
    assert!(claude1["kpis"]["week"]["held"].is_string(), "{claude1}");
    assert_eq!(agy1["kpis"]["week"]["held"], Value::Null, "{agy1}");

    Held::del_wait(&mut conn, SourceId::Claude, "review").unwrap();
    Held::put_wait(
        &mut conn,
        SourceId::AgyClaude,
        "review",
        "pace gate",
        NOW + 3600,
    )
    .unwrap();
    let tab2 = Answer::new(
        &mut conn,
        &state_dir,
        &link,
        &DualAgy(week_reset),
        NOW,
        &[],
        &prw_errors::ErrorLog,
    )
    .typed()
    .map(json)
    .unwrap();
    let sources2 = tab2["sources"].as_array().unwrap();
    let claude2 = sources2.iter().find(|s| s["id"] == "claude").unwrap();
    let agy2 = sources2.iter().find(|s| s["id"] == "agy-claude").unwrap();
    assert_eq!(claude2["kpis"]["week"]["held"], Value::Null, "{claude2}");
    assert!(agy2["kpis"]["week"]["held"].is_string(), "{agy2}");

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    Providers::clear_cache();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_limits_written_as_json_have_no_list_of_modes() {
    let limits = serde_json::to_value(Answer::view(&Limits::default(), None)).unwrap();
    assert_eq!(limits["mode"], "whole", "{limits}");
    assert!(limits.get("modes").is_none(), "{limits}");
}

#[test]
fn default_limits_view_and_usage_limits_wire_use_pace_gate_defaults() {
    let view = serde_json::to_value(Answer::view(&Limits::default(), None)).unwrap();
    assert_eq!(view["points"], json!(0), "{view}");
    assert_eq!(view["spend"], json!(0), "{view}");
    assert_eq!(view["pause_start"], json!(10), "{view}");
    assert_eq!(view["corner"], json!(5), "{view}");
    assert!(view["gap"].is_null(), "{view}");

    let wire: prw_answers::usage::UsageLimits = serde_json::from_value(json!({})).unwrap();
    assert_eq!(prw_answers::usage::UsageLimits::DEFAULT_GAP, 0.0);
    assert_eq!(wire, prw_answers::usage::UsageLimits::default());
    assert_eq!(wire.points, 0.0);
    assert_eq!(wire.spend, 0.0);
    assert_eq!(wire.pause_start, 10.0);
    assert_eq!(wire.corner, 5.0);
    assert_eq!(wire.gap, None);
}

#[test]
fn agy_answer_reports_real_prwatch_share_from_brain_transcripts() {
    struct GeminiPool(i64);
    impl AgyUsage for GeminiPool {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
            Ok(vec![UsageGroup {
                name: "Gemini Pro".into(),
                description: String::new(),
                buckets: vec![prw_core::cli::usagebucket::UsageBucket {
                    id: "g-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 0.6,
                    reset_time: prw_types::clock::stamp(self.0),
                }],
            }])
        }
    }

    let dir = fresh_dir("prw-answer-agy-share");
    let empty_bin = dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    let prev_home = std::env::var_os("HOME");
    let prev_user = std::env::var_os("USERPROFILE");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    std::env::set_var("HOME", &dir);
    std::env::set_var("USERPROFILE", &dir);
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    Providers::clear_cache();

    let now = prw_types::clock::now();
    let week_reset = now + 4 * 86_400;
    let week_start = week_reset - 7 * 86_400;
    let write_agy = |sid: &str, model: &str, out_tokens: u64| {
        let log = dir
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join(sid)
            .join(".system_generated")
            .join("logs")
            .join("transcript_full.jsonl");
        std::fs::create_dir_all(log.parent().unwrap()).unwrap();
        std::fs::write(
            &log,
            format!(
                "{}\n",
                json!({
                    "step_index": 1,
                    "source": "MODEL",
                    "type": "PLANNER_RESPONSE",
                    "status": "DONE",
                    "created_at": prw_types::clock::stamp(now - 60),
                    "model": model,
                    "input_tokens": 0,
                    "cache_read_tokens": 0,
                    "output_tokens": out_tokens
                })
            ),
        )
        .unwrap();
    };
    write_agy("prw-g", "gemini-4-neon-high", 60);
    write_agy("user-g", "gemini-4-neon-high", 140);
    write_agy("prw-c", "claude-opus-4", 100);

    let state_dir = StateDir::new(&dir);
    Settings::put(&state_dir, &["sessions", "cli"], json!("agy")).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let passes = [Pass {
        kind: "build".into(),
        claude: "prw-g".into(),
        cli: Cli::Agy,
        folder: String::new(),
        began: week_start + 60,
        live: false,
        ended: Some(now - 60),
    }];
    let link = unused_provider();
    let answer = Answer::new(
        &mut conn,
        &state_dir,
        &link,
        &GeminiPool(week_reset),
        now,
        &passes,
        &prw_errors::ErrorLog,
    )
    .typed()
    .unwrap();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
    match prev_user {
        Some(v) => std::env::set_var("USERPROFILE", v),
        None => std::env::remove_var("USERPROFILE"),
    }
    Providers::clear_cache();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(answer.sources.len(), 1);
    let tip = answer.sources[0].week.prwatch.last().unwrap()[1];
    assert!((tip - 12.0).abs() < 1e-6, "got {tip}");
}

#[test]
fn follow_line_curves_start_at_anchor_end_at_free_zone_and_omit_earlier_days() {
    use crate::series::Snap;

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_start = 1_793_491_200;
    let week_reset = week_start + 7 * 86_400;
    let anchor_at = week_start + 67 * 3600 + 12 * 60;
    let now = week_start + 3 * 86_400 + 6 * 3600;
    let snaps = [
        Snap {
            at: week_start + 3600,
            total: 5.0,
            prwatch: 2.0,
        },
        Snap {
            at: anchor_at,
            total: 20.0,
            prwatch: 8.0,
        },
    ];
    let limits = Limits {
        mode: crate::limits::Mode::Calendar,
        follow_line: true,
        resume: true,
        gap: Some(5.0),
        ..Limits::default()
    };
    let view = SourceView::typed(&SourceInput {
        id: SourceId::Claude,
        plan: "Max",
        week_used: 25.0,
        week_reset,
        window_used: None,
        window_reset: None,
        read_at: now,
        prwatch_used: 10.0,
        snaps: &snaps,
        limits: &limits,
        held_line: "",
        held_week: false,
        now,
    });
    let anchor_x = view.week.week_line[0][0];
    let free_from = view.week.quiet_from;
    assert!((anchor_x - 40.0).abs() < 0.1, "anchor_x={anchor_x}");
    assert!((view.week.pause[0][0] - anchor_x).abs() < 1e-6);
    assert!((view.week.go_on[0][0] - anchor_x).abs() < 1e-6);
    assert!(view
        .week
        .pause
        .iter()
        .all(|p| p[0] >= anchor_x - 1e-6 && p[0] <= free_from + 1e-6));
    assert!(view
        .week
        .go_on
        .iter()
        .all(|p| p[0] >= anchor_x - 1e-6 && p[0] <= free_from + 1e-6));
    assert!(view.days[0].pause.is_empty() && view.days[0].go_on.is_empty());
    assert!(view.days[1].pause.is_empty() && view.days[1].go_on.is_empty());
}

#[test]
fn pace_words_use_positive_to_spare_ahead_and_on_pace() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_start = 1_793_491_200;
    let week_reset = week_start + 7 * 86_400;
    let now = week_start + (7 * 86_400 * 80) / 100;
    let pace_for = |used: f64| {
        SourceView::typed(&SourceInput {
            id: SourceId::Claude,
            plan: "Max",
            week_used: used,
            week_reset,
            window_used: None,
            window_reset: None,
            read_at: now,
            prwatch_used: 0.0,
            snaps: &[],
            limits: &Limits::default(),
            held_line: "",
            held_week: false,
            now,
        })
        .kpis
        .week
        .pace
    };
    assert_eq!(pace_for(1.8), "78.2 % to spare");
    assert_eq!(pace_for(81.2), "1.2 % ahead");
    assert_eq!(pace_for(80.02), "On pace");
}

#[test]
fn source_view_smooths_stair_steps_and_day_builder_stops_at_today() {
    use crate::day::DayBuilder;
    use crate::series::Snap;

    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let week_start = 1_793_491_200;
    let week_reset = week_start + 7 * 86_400;
    let snaps = [
        Snap {
            at: week_start,
            total: 1.0,
            prwatch: 0.5,
        },
        Snap {
            at: week_start + 900,
            total: 1.0,
            prwatch: 0.5,
        },
        Snap {
            at: week_start + 1800,
            total: 1.0,
            prwatch: 0.5,
        },
        Snap {
            at: week_start + 2700,
            total: 2.0,
            prwatch: 1.0,
        },
        Snap {
            at: week_start + 3600,
            total: 2.0,
            prwatch: 1.0,
        },
        Snap {
            at: week_start + 4500,
            total: 3.0,
            prwatch: 1.5,
        },
    ];
    let now = week_start + 6300;
    let view = SourceView::typed(&SourceInput {
        id: SourceId::AgyGemini,
        plan: "",
        week_used: 3.0,
        week_reset,
        window_used: None,
        window_reset: None,
        read_at: now,
        prwatch_used: 1.5,
        snaps: &snaps,
        limits: &Limits::default(),
        held_line: "",
        held_week: false,
        now,
    });
    assert!((view.week.total[1][1] - 4.0 / 3.0).abs() < 1e-6);
    assert!((view.week.total[2][1] - 5.0 / 3.0).abs() < 1e-6);
    assert!((view.week.total[4][1] - 2.5).abs() < 1e-6);
    assert_eq!(view.week.total.last().unwrap()[1], 3.0);

    let mid_week = week_start + 2 * 86_400 + 3600;
    let days = DayBuilder::build_typed(
        week_start,
        mid_week,
        &snaps,
        3.0,
        1.5,
        &Limits::default(),
        None,
    );
    assert_eq!(days.len(), 3);
    assert!(days.iter().all(|d| d.start <= mid_week));
    assert!(days.last().unwrap().today);
}
