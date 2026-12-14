use super::*;
use crate::loops::digs::Dig;
use crate::topics::Topic;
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

#[test]
fn digs_badge_matches_pane_when_digs_are_queued() {
    let mut board = Board::new(json!({}));
    board.digs = Some(vec![dig("first", Dig::RUNNING), dig("second", Dig::QUEUED)]);
    assert_eq!(TabBadge::of(DevCard::Digs, &board), None);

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
        TabBadge::of(DevCard::Digs, &live),
        Some(TabBadge {
            count: 1,
            tone: Tone::Muted,
            label: "Digs running".into(),
        })
    );
}

#[test]
fn dev_tab_labels_have_no_digits_while_badges_keep_count_and_tone() {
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
            "queue": {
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
            }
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
    }]);
    board.digs = Some(vec![dig("t1", Dig::RUNNING)]);
    board.fail("Build failed", 1);

    let expected = [
        (DevCard::BuildErrors, 1, Tone::Red, "Build errors open"),
        (DevCard::Runners, 1, Tone::Red, "Runners stopped"),
        (DevCard::Lanes, 1, Tone::Red, "Lanes parked"),
        (DevCard::Topics, 1, Tone::Amber, "Topics waiting"),
        (DevCard::Digs, 1, Tone::Muted, "Digs running"),
        (DevCard::BuildSessions, 1, Tone::Muted, "Build sessions"),
        (
            DevCard::BuildNotifications,
            1,
            Tone::Amber,
            "Build notifications unread",
        ),
        (DevCard::Jobs, 1, Tone::Red, "Jobs failed"),
    ];
    for (card, count, tone, label) in expected {
        let badge =
            TabBadge::of(card, &board).unwrap_or_else(|| panic!("missing badge for {card:?}"));
        assert_eq!(badge.count, count, "{card:?}");
        assert_eq!(badge.tone, tone, "{card:?}");
        assert_eq!(badge.label, label, "{card:?}");
        assert!(
            !badge.label.chars().any(|c| c.is_ascii_digit()),
            "digit in label for {card:?}: {}",
            badge.label
        );
    }
}

#[test]
fn build_errors_badge_counts_invalid_topic_states_in_bad() {
    let board = Board::new(json!({
        "errors": {
            "Ok": {
                "none_yet": true,
                "rows": [],
                "bad": ["Topic stray.md: unrecognized state \"waiting\" (expected \"asking\" or \"open\")"],
                "counts": { "came_back": 0, "handled_today": 0, "in_progress": 0, "done": 0, "flow": 0 }
            }
        }
    }));
    assert_eq!(
        TabBadge::of(DevCard::BuildErrors, &board),
        Some(TabBadge {
            count: 1,
            tone: Tone::Red,
            label: "Build errors open".into(),
        })
    );
}
