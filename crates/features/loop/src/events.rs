//! What changed on a PR since the last check: one line each in events.log and, by the kind's switch, one notification.
//! A kind of change is one row of `KINDS`; a new kind is a new row.

use prw_core::config::Settings;
use prw_core::notify::{self, Notice};
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::{clock, log};
use prw_pr::check::Report;
use prw_pr::picture::Picture;

use crate::schedule::Timing;

/// One change on one PR.
pub struct Event {
    pub kind: &'static str,
    pub key: String,
    pub text: String,
}

impl Event {
    /// Inside the working hours now.
    fn working(state_dir: &StateDir) -> bool {
        Timing::read(state_dir).working(clock::local_minutes(clock::now()))
    }

    /// Write each event to events.log and send the notifications. Outside the working hours only a critical one is sent,
    /// and no change of a PR is critical.
    pub fn tell(state_dir: &StateDir, events: &[Event]) {
        let settings = Settings::of(state_dir);
        let (working, title) = (Self::working(state_dir), title(&settings));
        for event in events {
            log::event(&event.text);
            if working && wanted(&settings, event.kind) {
                notify::send(&title, &event.text, &event.key.replacen('#', "/", 1));
            }
        }
    }

    /// The notifications of main gone red or green again, by the same rule: the Notifications switch and the working hours.
    pub fn tell_main(state_dir: &StateDir, notices: &[Notice]) {
        let settings = Settings::of(state_dir);
        if !(settings.notifications_on() && Self::working(state_dir)) {
            return;
        }
        let title = title(&settings);
        for notice in notices {
            notice.send(&title);
        }
    }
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
    PrKey::shown_of(key)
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

/// The Notifications switch and the kind's own (`notifications.<kind>`): both on unless the settings say off.
fn wanted(settings: &Settings, kind: &str) -> bool {
    settings.notifications_on()
        && settings.setting("notifications")[kind]
            .as_bool()
            .unwrap_or(true)
}

/// The title of every notification.
fn title(settings: &Settings) -> String {
    let title = settings.setting("title");
    title
        .as_str()
        .filter(|title| !title.is_empty())
        .unwrap_or("PR Watch")
        .to_string()
}
