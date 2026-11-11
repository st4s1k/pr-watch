//! The old app's names in the state folder, by kind, each with the code that wrote it. A name is exact, or has a `*`
//! that stands for any run of letters in its last part. A name ending in `/` is a folder. All are relative to the
//! state folder. Not here: `logs/`, `pr-watch.db`, `hosts/` and the rest of what prw writes (`paths::ENTRIES`).

/// One kind of name: how the log and a dry run call it, and the names.
pub struct Kind {
    pub label: &'static str,
    pub names: &'static [&'static str],
}

pub const KINDS: [Kind; 5] = [
    Kind {
        label: "logs and archives",
        names: &[
            "actions.log",
            "events.log",
            "settings.log",
            "state-machine.log",
            "sessions.log",
            "rebase-now.log",
            "errors.log",
            "errors.log.1",
            "errors-history.log",
            "errors-history.log.1",
            "archive/",
        ],
    },
    Kind {
        label: "program output",
        names: &["dashboard.out", "pr-watchd.out", "watcher-stuck-*.txt"],
    },
    Kind {
        label: "JSON state",
        names: &[
            "at-once.json",
            "review-count.json",
            ".reported.json",
            "after.json",
            "waits.json",
            "answerclock.json",
            "authors.json",
            "autofix.json",
            "branchhold.json",
            "check-steps.json",
            "checksessions.json",
            "conflictsessions.json",
            "claimwait.json",
            "session-now.json",
            "devstarts.json",
            "clashes.json",
            "dashboard-cards.json",
            "fixmove-seen.json",
            "fixmove-told.json",
            "fixpush.json",
            "health.json",
            "heard.json",
            "locks-left.json",
            "main-ci.json",
            "needsyou.json",
            "oldstate.json",
            "paused.json",
            "refs.json",
            "sessionnames.json",
            "settle.json",
            "skill-clashes.json",
            "talk.json",
            "tell.json",
            "tell-unknown.json",
            "ticketroots.json",
            "ticketsessions.json",
            "update.json",
            "watch-owner.json",
        ],
    },
    Kind {
        label: "record folders",
        names: &[
            "background/",
            "review/",
            "runs/",
            "jobs/",
            "app-old/",
            "launch-settings/",
            "sessionmodes/",
            "devgrants/",
            "bodyedits/",
            "claims/",
            "self-review/",
            "gh-etags/",
            "states/",
            "macwait/",
            "machold/",
            "myprs/",
            "merged/",
            "automerge/",
            "rebase/",
            "conflicts/",
            "failing-checks/",
            "handed/",
            "reviewask/",
            "team-comments/",
            "usage/",
            "tickets/",
            "chats/",
            "newticket/",
            "channels/",
            "refs-reads/",
            "sessions/*.offsets",
            "pulse/",
        ],
    },
    Kind {
        label: "marks and locks",
        names: &[
            "*.lock",
            "*.broken",
            ".pr-watchd.*",
            ".dashboard-pids",
            "config.dry-run.json",
            ".dashboard.json",
            ".release-etag",
            ".update-*",
            ".scripts-gone",
            ".icon-poke",
        ],
    },
];

/// The path of the old copy of PR Watch the skills' helper scripts used.
pub const SKILLS_PATH: &str = "skills/.pr-watch";

/// True when `text` fits `pattern`, whose `*` stands for any run of characters (none, too).
pub fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => text.strip_prefix(head).is_some_and(|rest| {
            (0..=rest.len())
                .filter(|at| rest.is_char_boundary(*at))
                .any(|at| glob(tail, &rest[at..]))
        }),
    }
}
