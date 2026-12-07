use prw_pr::check::Report;
use prw_pr::picture::Picture;
use prw_types::prkey::PrKey;

pub struct Event {
    pub kind: &'static str,
    pub key: String,
    pub text: String,
}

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

fn named(key: &str) -> String {
    PrKey::shown_of(key)
}

fn yours(picture: &Picture) -> bool {
    picture.mine
        || picture.flags.review_requested
        || picture.reviews.iter().any(|review| review.mine)
}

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
