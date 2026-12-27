use super::*;
use prw_types::fresh_dir;

#[test]
fn a_point_is_kept_when_the_last_is_a_quarter_hour_old() {
    let points = vec![(1000, 1.0), (1900, 2.0)];
    assert_eq!(Series(points.clone()).of_week(0, 2799), None, "14 min 59 s");
    assert_eq!(
        Series(points).of_week(0, 2800).map(|kept| kept.len()),
        Some(2)
    );
    assert_eq!(Series(vec![]).of_week(0, 5).map(|kept| kept.len()), Some(0));
}

#[test]
fn the_points_of_a_week_gone_are_dropped() {
    let points = vec![(100, 9.0), (999, 9.5), (1000, 0.1), (1500, 0.4)];
    let kept = Series(points).of_week(1000, 5000).unwrap();
    assert_eq!(*kept, [(1000, 0.1), (1500, 0.4)]);
}

#[test]
fn monotonic_snaps_clamp_downward_jitter_within_week_and_isolate_sources() {
    use crate::agy::SourceId;
    use prw_store::store;
    use prw_types::statedir::StateDir;

    let dir = fresh_dir("prw-series-mono");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&state_dir.db()).unwrap();

    Series::keep_source(&mut conn, SourceId::AgyClaude, 1000, 2000, 25.0, 10.0).unwrap();
    Series::keep_source(&mut conn, SourceId::AgyClaude, 1000, 2900, 24.2, 9.0).unwrap();
    Series::keep_source(&mut conn, SourceId::AgyGemini, 1000, 2000, 12.0, 4.0).unwrap();

    let claude_snaps = Series::read_snaps(&conn, SourceId::AgyClaude).unwrap();
    assert_eq!(claude_snaps.len(), 2);
    assert_eq!(claude_snaps[1].total, 25.0);
    assert_eq!(claude_snaps[1].prwatch, 10.0);

    let gemini_snaps = Series::read_snaps(&conn, SourceId::AgyGemini).unwrap();
    assert_eq!(gemini_snaps.len(), 1);
    assert_eq!(gemini_snaps[0].total, 12.0);

    Series::keep_source(&mut conn, SourceId::AgyClaude, 3000, 3100, 3.0, 1.0).unwrap();
    let reset_snaps = Series::read_snaps(&conn, SourceId::AgyClaude).unwrap();
    assert_eq!(reset_snaps.len(), 1);
    assert_eq!(reset_snaps[0].total, 3.0);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keep_all_writes_claude_snaps_with_total_and_prwatch_split() {
    use crate::agy::SourceId;
    use prw_store::keep::Keep;
    use prw_store::store;
    use prw_types::statedir::StateDir;
    struct EmptyAgy;
    impl AgyUsage for EmptyAgy {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<
            Vec<prw_core::cli::usagegroup::UsageGroup>,
            prw_core::cli::providererror::ProviderError,
        > {
            Ok(Vec::new())
        }
    }

    let dir = fresh_dir("prw-series-keep-all");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&state_dir.db()).unwrap();

    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    let claude_dir = dir.join("claude");
    let project = claude_dir.join("projects").join("demo");
    std::fs::create_dir_all(&project).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude_dir);

    let now = prw_types::clock::now();
    let reset = now + 4 * 86_400;
    let start = reset - 7 * 86_400;
    prw_core::config::Settings::put(&state_dir, &["sessions", "cli"], json!("claude")).unwrap();
    prw_core::config::Settings::put(&state_dir, &["usage", "read"], json!(true)).unwrap();
    Keep::on(&conn)
        .note_put(
            "usage-series",
            "week",
            &json!([[now - 60, 5.0]]).to_string(),
        )
        .unwrap();
    Keep::on(&conn)
        .note_put("usage-per-point", "week", "10.0")
        .unwrap();
    Keep::on(&conn)
        .note_put(
            "usage-plan",
            "last",
            &json!({"week": 40.0, "week_reset": reset, "at": now}).to_string(),
        )
        .unwrap();
    std::fs::write(
        project.join("s1.jsonl"),
        format!(
            "{}\n",
            json!({
                "timestamp": prw_types::clock::stamp(now - 60),
                "requestId": "req-1",
                "message": {
                    "id": "msg-1",
                    "model": "claude-opus-4",
                    "usage": { "input_tokens": 100, "output_tokens": 0 }
                }
            })
        ),
    )
    .unwrap();
    let pass = Pass {
        kind: "review".into(),
        claude: "s1".into(),
        cli: Cli::Claude,
        folder: String::new(),
        began: start + 100,
        live: false,
        ended: Some(now - 60),
    };

    Series::keep_all(&mut conn, &state_dir, &EmptyAgy, now, &[pass]).unwrap();
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    let raw = Note {
        kind: "usage-series",
        key: "claude",
    }
    .get(&conn)
    .unwrap();
    assert!(raw.as_array().is_some_and(|a| !a.is_empty()), "{raw}");
    let snaps = Series::read_snaps(&conn, SourceId::Claude).unwrap();
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].total, 40.0);
    assert_eq!(snaps[0].prwatch, 10.0);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agy_from_groups_never_treats_single_5h_bucket_as_weekly_pool() {
    use prw_core::cli::usagebucket::UsageBucket;
    use prw_core::cli::usagegroup::UsageGroup;

    let now = 1_793_793_600;
    let five_h_only = UsageGroup {
        name: "Gemini Pro".into(),
        description: String::new(),
        buckets: vec![UsageBucket {
            id: "g-5h".into(),
            name: "5-hour".into(),
            window: "5h".into(),
            remaining_fraction: 0.2,
            reset_time: "2026-11-04T15:00:00Z".into(),
        }],
    };
    assert_eq!(AgyPoolReading::from_groups(&[five_h_only], now), Vec::new());

    let untagged = UsageGroup {
        name: "Claude and GPT".into(),
        description: String::new(),
        buckets: vec![UsageBucket {
            id: "c-1".into(),
            name: "Quota".into(),
            window: String::new(),
            remaining_fraction: 0.7,
            reset_time: "2026-11-08T00:00:00Z".into(),
        }],
    };
    let parsed = AgyPoolReading::from_groups(&[untagged], now);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].week, 30.0);
}

#[test]
fn mid_week_refill_records_full_and_partial_drops_and_subsequent_climb() {
    let start = 1000;
    let first = Series::append_snap(&[], start, 2000, 67.0, 20.0).unwrap();
    let refilled = Series::append_snap(&first, start, 2900, 0.0, 20.0).unwrap();
    assert_eq!(refilled.last().unwrap().total, 0.0);
    assert_eq!(refilled.last().unwrap().prwatch, 0.0);

    let climbed = Series::append_snap(&refilled, start, 3800, 5.3, 0.0).unwrap();
    assert_eq!(climbed.last().unwrap().total, 5.3);
    assert_eq!(climbed.last().unwrap().prwatch, 0.0);

    let partial_start = Series::append_snap(&[], start, 2000, 60.0, 20.0).unwrap();
    let partial = Series::append_snap(&partial_start, start, 2900, 15.0, 20.0).unwrap();
    assert_eq!(partial.last().unwrap().total, 15.0);
    assert_eq!(partial.last().unwrap().prwatch, 5.0);

    let edge_jitter = Series::append_snap(&partial, start, 3800, 14.0, 4.0).unwrap();
    assert_eq!(edge_jitter.last().unwrap().total, 15.0);
    assert_eq!(edge_jitter.last().unwrap().prwatch, 5.0);

    let over_share = [Snap {
        at: 2000,
        total: 40.0,
        prwatch: 50.0,
    }];
    let capped = Series::append_snap(&over_share, start, 2900, 10.0, 50.0).unwrap();
    assert_eq!(capped.last().unwrap().total, 10.0);
    assert!(capped.last().unwrap().prwatch <= 10.0);
}

#[test]
fn keep_all_writes_real_agy_prwatch_share_and_tracks_refill_since() {
    use prw_core::cli::usagebucket::UsageBucket;
    use prw_core::cli::usagegroup::UsageGroup;
    use prw_store::store;

    struct GeminiPool(i64);
    impl AgyUsage for GeminiPool {
        fn groups(
            &self,
            _state_dir: &StateDir,
        ) -> Result<Vec<UsageGroup>, prw_core::cli::providererror::ProviderError> {
            Ok(vec![UsageGroup {
                name: "Gemini Pro".into(),
                description: String::new(),
                buckets: vec![UsageBucket {
                    id: "g-7d".into(),
                    name: "Weekly".into(),
                    window: "7d".into(),
                    remaining_fraction: 0.6,
                    reset_time: prw_types::clock::stamp(self.0),
                }],
            }])
        }
    }

    let dir = fresh_dir("prw-series-agy-share");
    let prev_home = std::env::var_os("HOME");
    let prev_user = std::env::var_os("USERPROFILE");
    std::env::set_var("HOME", &dir);
    std::env::set_var("USERPROFILE", &dir);

    let now = prw_types::clock::now();
    let reset = now + 4 * 86_400;
    let start = reset - 7 * 86_400;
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
    prw_core::config::Settings::put(&state_dir, &["sessions", "cli"], json!("agy")).unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let passes = [Pass {
        kind: "build".into(),
        claude: "prw-g".into(),
        cli: Cli::Agy,
        folder: String::new(),
        began: start + 60,
        live: false,
        ended: Some(now - 60),
    }];

    Series::keep_all(&mut conn, &state_dir, &GeminiPool(reset), now, &passes).unwrap();
    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
    match prev_user {
        Some(v) => std::env::set_var("USERPROFILE", v),
        None => std::env::remove_var("USERPROFILE"),
    }

    let snaps = Series::read_snaps(&conn, SourceId::AgyGemini).unwrap();
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].total, 40.0);
    assert!((snaps[0].prwatch - 12.0).abs() < 1e-6, "{snaps:?}");

    let refill_snaps = [
        Snap {
            at: start + 1000,
            total: 50.0,
            prwatch: 20.0,
        },
        Snap {
            at: start + 2000,
            total: 10.0,
            prwatch: 4.0,
        },
        Snap {
            at: start + 3000,
            total: 15.0,
            prwatch: 6.0,
        },
    ];
    assert_eq!(
        Series::share_since(&refill_snaps, start, start + 4000),
        start + 2000
    );
    assert_eq!(Series::share_since(&[], start, start + 4000), start);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}
