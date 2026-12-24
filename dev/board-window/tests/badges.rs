use prw_dev::badges::*;
use prw_dev::loops::digs::Dig;
use prw_dev::panes::DevCard;
use prw_dev::topics::Topic;
use prw_dev::Board;
use prw_ui::theme::Tone;
use serde_json::json;

fn dig(topic: &str, state: &str) -> Dig {
    Dig {
        topic: topic.into(),
        brief: "Find".into(),
        queued: "2026-12-08".into(),
        tries: 0,
        state: state.into(),
    }
}

fn runner_session(label: &str) -> serde_json::Value {
    json!({
        "label": label,
        "pid": "100",
        "minutes": 5,
        "lane": "tools",
        "cost": { "Ok": "NoReply" },
        "runs_on": {
            "Ok": {
                "on": "Antigravity",
                "model": "gemini",
                "effort": "medium",
                "out_till": null
            }
        }
    })
}

fn stopped_runner() -> serde_json::Value {
    json!({
        "Ok": {
            "running": false,
            "state": "Stopped",
            "paused": null,
            "stopped": {
                "item": "item",
                "why": "stopped",
                "said": "stopped",
                "time": "12:00"
            },
            "bugs_wait": 0,
            "building": null,
            "ship": null
        }
    })
}

#[test]
fn topics_badge_prefers_waiting_topics_over_running_digs() {
    let mut board = Board::new(json!({}));
    board.digs = Some(vec![dig("first", Dig::RUNNING), dig("second", Dig::QUEUED)]);
    assert_eq!(TabBadge::of(DevCard::Topics, &board), None);

    let mut live = Board::new(json!({
        "sessions": {
            "runner": [runner_session("dig")],
            "other": [],
            "away": [],
            "cleanup": [],
            "bad": [],
            "ps": null
        }
    }));
    live.digs = board.digs.clone();
    assert_eq!(
        TabBadge::of(DevCard::Topics, &live),
        Some(TabBadge {
            count: 1,
            tone: Tone::Muted,
            label: "Topics: 1 dig running".into(),
        })
    );

    live.topics = Some(vec![Topic {
        stem: "t1".into(),
        name: "T1".into(),
        line: "L1".into(),
        state: "waiting".into(),
        picture: None,
        tracks: vec![],
    }]);
    assert_eq!(
        TabBadge::of(DevCard::Topics, &live),
        Some(TabBadge {
            count: 1,
            tone: Tone::Amber,
            label: "Topics: 1 waiting".into(),
        })
    );
}

#[test]
fn dev_tab_labels_explain_badge_counts_with_tone() {
    let mut board = Board::new(json!({
        "errors": {
            "Ok": {
                "none_yet": false,
                "rows": [{
                    "id": "e1",
                    "when": "12:00",
                    "severity": "error",
                    "source": "prw",
                    "message": "error e1",
                    "link": "",
                    "lane": "bugs",
                    "outcome": null,
                    "status": "Queued"
                }],
                "bad": [],
                "counts": { "came_back": 0, "handled_today": 0, "in_progress": 1, "done": 0, "flow": 0 }
            }
        },
        "runners": {
            "queue": stopped_runner()
        },
        "parked": {
            "queue": { "rows": [{ "title": "p", "day": "2026-12-08", "why": "w" }], "bad": [] }
        },
        "sessions": {
            "runner": [runner_session("dig")],
            "other": [],
            "away": [],
            "cleanup": [],
            "bad": [],
            "ps": null
        },
        "jobs": [{
            "key": "groom",
            "name": "groom",
            "state": "Idle",
            "running": false,
            "last": "5m ago",
            "last_tone": "Bad",
            "next": "10m",
            "tip": ""
        }]
    }));
    board.topics = Some(vec![Topic {
        stem: "t1".into(),
        name: "T1".into(),
        line: "L1".into(),
        state: "waiting".into(),
        picture: None,
        tracks: vec![],
    }]);
    board.digs = Some(vec![dig("t1", Dig::RUNNING)]);
    board.fail("Build failed", 1);

    let expected = [
        (
            DevCard::BuildAlerts,
            1,
            Tone::Red,
            "Build alerts: 1 open error",
        ),
        (
            DevCard::BuildActivity,
            2,
            Tone::Red,
            "Build activity: 2 faults",
        ),
        (DevCard::Lanes, 1, Tone::Red, "Lanes: 1 parked"),
        (DevCard::Topics, 1, Tone::Amber, "Topics: 1 waiting"),
    ];
    for (card, count, tone, label) in expected {
        let badge =
            TabBadge::of(card, &board).unwrap_or_else(|| panic!("missing badge for {card:?}"));
        assert_eq!(badge.count, count, "{card:?}");
        assert_eq!(badge.tone, tone, "{card:?}");
        assert_eq!(badge.label, label, "{card:?}");
    }
    assert_eq!(TabBadge::of(DevCard::BuildUsage, &board), None);
    assert_eq!(TabBadge::of(DevCard::BuildSettings, &board), None);
}

#[test]
fn build_alerts_badge_prefers_open_errors_over_notifications_and_counts_bad_rows() {
    let mut board = Board::new(json!({
        "errors": {
            "Ok": {
                "none_yet": true,
                "rows": [],
                "bad": ["Topic stray.md: unrecognized state \"waiting\" (expected \"asking\" or \"open\")"],
                "counts": { "came_back": 0, "handled_today": 0, "in_progress": 0, "done": 0, "flow": 0 }
            }
        }
    }));
    board.fail("Build failed", 1);
    assert_eq!(
        TabBadge::of(DevCard::BuildAlerts, &board),
        Some(TabBadge {
            count: 1,
            tone: Tone::Red,
            label: "Build alerts: 1 open error".into(),
        })
    );

    let mut notes_only = Board::new(json!({}));
    notes_only.fail("Build failed", 1);
    notes_only.fail("Ship failed", 2);
    assert_eq!(
        TabBadge::of(DevCard::BuildAlerts, &notes_only),
        Some(TabBadge {
            count: 2,
            tone: Tone::Amber,
            label: "Build alerts: 2 unread notifications".into(),
        })
    );
}

#[test]
fn build_activity_badge_falls_back_from_faults_to_running_sessions_then_jobs() {
    let running_sessions = Board::new(json!({
        "sessions": {
            "runner": [runner_session("build-1"), runner_session("dig")],
            "other": [],
            "away": [],
            "cleanup": [],
            "bad": [],
            "ps": null
        },
        "jobs": [{
            "key": "groom",
            "name": "groom",
            "state": "Running",
            "running": true,
            "last": "1m ago",
            "last_tone": "Good",
            "next": "10m",
            "tip": ""
        }]
    }));
    assert_eq!(
        TabBadge::of(DevCard::BuildActivity, &running_sessions),
        Some(TabBadge {
            count: 2,
            tone: Tone::Muted,
            label: "Build activity: 2 runner sessions".into(),
        })
    );

    let running_jobs = Board::new(json!({
        "jobs": [{
            "key": "groom",
            "name": "groom",
            "state": "Running",
            "running": true,
            "last": "1m ago",
            "last_tone": "Good",
            "next": "10m",
            "tip": ""
        }]
    }));
    assert_eq!(
        TabBadge::of(DevCard::BuildActivity, &running_jobs),
        Some(TabBadge {
            count: 1,
            tone: Tone::Muted,
            label: "Build activity: 1 running job".into(),
        })
    );
}
