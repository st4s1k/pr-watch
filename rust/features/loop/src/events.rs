//! What changed on a PR since the last check: one line each in events.log and, by the kind's switch, one notification.
//! A kind of change is one row of `KINDS`; a new kind is a new row.
use std::path::Path;

use prw_check::Report;
use prw_core::settings;
use prw_core::{clock, log, notify};
use prw_pr::picture::Picture;

use crate::schedule::Timing;

/// One change on one PR.
pub struct Event {
    pub kind: &'static str,
    pub key: String,
    pub text: String,
}

/// A kind of change: what it sees between the picture before and the picture now, in words.
struct Kind {
    id: &'static str,
    sees: fn(&Picture, &Picture) -> Vec<String>,
}

const KINDS: [Kind; 5] = [
    Kind {
        id: "comment",
        sees: |old, new| {
            new.threads
                .iter()
                .filter(|thread| !old.threads.iter().any(|seen| seen.id == thread.id))
                .map(|thread| format!("comment from {}", thread.by))
                .collect()
        },
    },
    Kind {
        id: "approval",
        sees: |old, new| {
            if new.approvals > old.approvals {
                vec!["approved".into()]
            } else {
                Vec::new()
            }
        },
    },
    Kind {
        id: "merge",
        sees: |old, new| {
            if new.merged && !old.merged {
                vec!["merged".into()]
            } else {
                Vec::new()
            }
        },
    },
    Kind {
        id: "closed",
        sees: |old, new| {
            if new.closed && !new.merged && !old.closed {
                vec!["closed".into()]
            } else {
                Vec::new()
            }
        },
    },
    Kind {
        id: "red-check",
        sees: |old, new| {
            if new.checks.failing > old.checks.failing && old.checks.failing == 0 {
                vec!["a required check failed".into()]
            } else {
                Vec::new()
            }
        },
    },
];

/// "orders#167" as "orders #167".
fn named(key: &str) -> String {
    key.replacen('#', " #", 1)
}

/// A PR you are in: yours, one that asks for your review, or one you reviewed.
fn yours(picture: &Picture) -> bool {
    picture.mine || picture.review_requested || picture.reviews.iter().any(|review| review.mine)
}

/// What this check changed, from each PR's picture before and now. A PR prw sees for the first time is no news.
pub fn of(report: &Report) -> Vec<Event> {
    let mut found = Vec::new();
    for picture in report.found.iter().filter(|picture| yours(picture)) {
        let Some(old) = report.before.get(&picture.key) else {
            continue;
        };
        for kind in &KINDS {
            for text in (kind.sees)(old, picture) {
                found.push(Event {
                    kind: kind.id,
                    key: picture.key.clone(),
                    text: format!("{}: {text}", named(&picture.key)),
                });
            }
        }
    }
    found
}

/// The Notifications switch (`notifications.on`, or a plain bool) and the kind's own (`notifications.<kind>`):
/// both on unless the settings say off.
fn wanted(state_dir: &Path, kind: &str) -> bool {
    let setting = settings::setting(state_dir, "notifications");
    let on = setting
        .as_bool()
        .or_else(|| setting["on"].as_bool())
        .unwrap_or(true);
    on && setting[kind].as_bool().unwrap_or(true)
}

/// Write each event to events.log and send the notifications. Outside the working hours only a critical one is sent,
/// and no change of a PR is critical.
pub fn tell(state_dir: &Path, events: &[Event]) {
    let working = Timing::read(state_dir).working(clock::local_minutes(clock::now()));
    let title = settings::setting(state_dir, "title");
    let title = title
        .as_str()
        .filter(|title| !title.is_empty())
        .unwrap_or("PR Watch");
    for event in events {
        log::event(&event.text);
        if working && wanted(state_dir, event.kind) {
            notify::send(title, &event.text, &event.key.replacen('#', "/", 1));
        }
    }
}
