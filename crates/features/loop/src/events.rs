use prw_pr::check::Report;
use prw_pr::picture::{Picture, Said, Thread};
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
        sees: comments,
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

fn comments(old: &Picture, new: &Picture) -> Vec<String> {
    let threads = new_threads(old, new);
    let told_by_thread = |reply: &Said| {
        threads
            .iter()
            .flat_map(|thread| &thread.comments)
            .any(|say| say.url == reply.url)
    };
    let replies = new_replies(old, new)
        .into_iter()
        .filter(|reply| !told_by_thread(reply))
        .map(|reply| &reply.by);
    threads
        .iter()
        .map(|thread| &thread.by)
        .chain(replies)
        .map(|by| format!("comment from {by}"))
        .collect()
}

fn new_threads<'a>(old: &Picture, new: &'a Picture) -> Vec<&'a Thread> {
    let seen = |thread: &Thread| {
        old.threads
            .iter()
            .chain(&old.resolved_threads)
            .any(|seen| seen.id == thread.id)
            || read_before(old, &thread.url)
    };
    new.threads.iter().filter(|thread| !seen(thread)).collect()
}

fn new_replies<'a>(old: &Picture, new: &'a Picture) -> Vec<&'a Said> {
    let newest_read = replies(old).map(|reply| &reply.at).max();
    replies(new)
        .filter(|reply| Some(&reply.at) > newest_read && !read_before(old, &reply.url))
        .collect()
}

fn read_before(old: &Picture, url: &str) -> bool {
    old.said.iter().any(|said| said.url == url)
}

fn replies(picture: &Picture) -> impl Iterator<Item = &Said> {
    picture.said.iter().filter(|said| said.is_reply())
}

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

#[cfg(test)]
#[path = "tests/events.rs"]
mod tests;
