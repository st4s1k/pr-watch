pub struct Entry {
    pub path: &'static str,
    pub owner: &'static str,
    pub lifetime: &'static str,
}

pub const ENTRIES: [Entry; 53] = [
    Entry {
        path: "app.lock",
        owner: "prw-store's app lock",
        lifetime: "locked while the PR Watch app runs; the system drops the lock with the process",
    },
    Entry {
        path: "pr-watch.db",
        owner: "prw-core's store",
        lifetime: "kept; a key's rows go N days after its end state",
    },
    Entry {
        path: "pr-watch.db-wal, pr-watch.db-shm",
        owner: "prw-core's store: SQLite's write-ahead log and its shared memory",
        lifetime: "while a connection is open; SQLite removes them when the last one closes",
    },
    Entry {
        path: "wrong-findings.log",
        owner: "prw-reviews' wrongs: one JSON line for each finding that ended wrong, with its PR and head",
        lifetime: "kept; never in git, it holds PR names",
    },
    Entry {
        path: "rebase.lock",
        owner: "prw-rebase's turn",
        lifetime: "locked while a rebase runs, so one runs at a time; the system drops the lock with the process",
    },
    Entry {
        path: "push.lock",
        owner: "the push's one runner: a press, a stage or the check",
        lifetime: "locked while a push runs, so one runs it at a time; the system drops the lock with the process",
    },
    Entry {
        path: "jira-comment.lock",
        owner: "prw-jira's status comment edit",
        lifetime: "locked while a command or the check edits a story's status comment, so one edit runs at a time; the system drops the lock with the process",
    },
    Entry {
        path: "logs/<name>.log",
        owner: "prw-core's log",
        lifetime: "today; then archived",
    },
    Entry {
        path: "logs/rotate.lock",
        owner: "prw-core's log rotation",
        lifetime: "locked while the logs are archived, so one run does it at a time; the system drops the lock with the process",
    },
    Entry {
        path: "logs/archive/<name>-YYYY-MM-DD.part",
        owner: "prw-core's log rotation: a day's log until it is packed",
        lifetime: "while its day is packed; one left by a stop is packed at the next rotation",
    },
    Entry {
        path: "logs/archive/<name>-YYYY-MM-DD.log.gz",
        owner: "prw-core's log",
        lifetime: "Keep logs for N days (7 by default)",
    },
    Entry {
        path: "sessions/<id>.sock",
        owner: "prw-core's session host",
        lifetime: "while the session's host runs; a left-behind one is forgotten at the next `prw sessions`",
    },
    Entry {
        path: "sessions/<id>.meta.json",
        owner: "prw-core's session host: the session's name, child pid and host pid",
        lifetime: "written when the host starts and removed when it ends",
    },
    Entry {
        path: "sessions/<id>.keys",
        owner: "prw-sessions' keys: the Jira keys a plan or build session may write on, one a line",
        lifetime: "written at each launch, renewed at each check while the session lives; removed at the first check after it ended",
    },
    Entry {
        path: "sessions/<id>.screen",
        owner: "prw-core's session host: the screen its program left, written as the host ends",
        lifetime: "Keep logs for N days (7 by default), so the page can show an ended session's last screen",
    },
    Entry {
        path: "macwait/<pid>.json",
        owner: "prw-core's macwait",
        lifetime: "while a session waits for the computer to be less loaded",
    },
    Entry {
        path: "hosts/<version>/",
        owner: "prw-core's session start (Windows only)",
        lifetime: "one copy of the host per version, so an update never waits for a session",
    },
    Entry {
        path: "docker/config.json",
        owner: "prw-core's session env",
        lifetime: "a session's own Docker config, made from yours at each start",
    },
    Entry {
        path: "docker-bin/docker-credential-desktop",
        owner: "prw-core's session env (macOS only)",
        lifetime: "kept; a link to the keychain's login helper, first on a session's PATH, checked at each start while your Docker config names Docker Desktop's helper",
    },
    Entry {
        path: "jobs/<session>/",
        owner: "prw-sessions' launch",
        lifetime: "the folder of a session that has none given; deleted by the daily step N days (\"Keep logs for N days\") after its newest file, unless its session still runs",
    },
    Entry {
        path: "chats/<id>/",
        owner: "prw-chat's session start",
        lifetime: "the folder a chat's session works in, and the files you sent with a message (attach/<n>.<ext>); its thread is in pr-watch.db",
    },
    Entry {
        path: "exports/<session>-<time>.md",
        owner: "prw-activity's session export",
        lifetime: "kept until you delete it; the turns of a session's Claude Code log, one file for each Export",
    },
    Entry {
        path: "checkouts/.repos/<repo>/",
        owner: "prw-core's checkouts",
        lifetime: "one clone per repo PR Watch fixes in, kept; a repo a review reads that is not watched is cloned as <owner>__<repo> and dropped once nothing uses it and its last read is older than the days logs are kept",
    },
    Entry {
        path: "checkouts/<repo>-<pr>/",
        owner: "prw-core's checkouts",
        lifetime: "a PR's worktree, removed once the PR is merged or closed and no session runs there",
    },
    Entry {
        path: "checkouts/tickets/<repo>-<ticket>/",
        owner: "prw-core's checkouts",
        lifetime: "a ticket's worktree, removed once its PRs merged or closed, or once nothing is kept of the ticket and the folder is older than the days logs are kept; it stays while a session runs in it, a file in it is not committed or a commit in it is on no branch",
    },
    Entry {
        path: "support/<stamp>.zip",
        owner: "prw-activity's support bundle",
        lifetime: "kept until you delete it; the logs, the error records and config.json with its tokens blanked",
    },
    Entry {
        path: "config.json",
        owner: "prw-settings: Settings and the switch words write it whole at once",
        lifetime: "kept",
    },
    Entry {
        path: "config.json.bak, config.json.broken",
        owner: "prw-settings: the version before the last Save (a file that does not read goes to .broken)",
        lifetime: "kept until the next Save; Undo last save puts the .bak back",
    },
    Entry {
        path: "config.json.lock",
        owner: "prw-core's settings lock: a Save, a switch word or a settings repair",
        lifetime: "locked while the settings file is written, so one write runs at a time; the system drops the lock with the process",
    },
    Entry {
        path: "presets.json",
        owner: "prw-settings: your team presets",
        lifetime: "kept; the old app's file, the same format",
    },
    Entry {
        path: "refs.json",
        owner: "prw-settings: what the last sync of each reference repo recorded",
        lifetime: "kept; the next sync replaces a repo's record",
    },
    Entry {
        path: "refs.json.lock",
        owner: "prw-settings: one reference-repo sync at a time",
        lifetime: "locked while a sync runs; the system drops the lock with the process",
    },
    Entry {
        path: "looked-repos.json",
        owner: "prw-reviews: the repos a check has looked at, so a first look starts no review",
        lifetime: "kept",
    },
    Entry {
        path: "tidied-repos.json",
        owner: "prw-reviews: the repos whose holds the old Stale-main guard left were released by a first check",
        lifetime: "kept",
    },
    Entry {
        path: "skill-edits/<time>/<skill>/<file>",
        owner: "prw-updates: your edits to a checkout's skill files that an update replaced",
        lifetime: "kept until you delete it",
    },
    Entry {
        path: "backups/claude-settings-<stamp>.json",
        owner: "prw-core's claude: ~/.claude/settings.json as it was before PR Watch changed it",
        lifetime: "a week, then the next start deletes it",
    },
    Entry {
        path: "instructions/list.json, instructions/list.json.before-steps, instructions/mine.json, instructions/<name>.md",
        owner: "prw-sessions' instructions: your step layers, texts and Start in my session pick",
        lifetime: "kept",
    },
    Entry {
        path: "instructions/seen.json, instructions/.seen.lock",
        owner: "prw-sessions' seen: hashes of the pieces each step last loaded, and its file lock",
        lifetime: "kept; updated on each start",
    },
    Entry {
        path: "instructions/pages/<name>.md",
        owner: "prw-sessions' compose: the composed step page loaded into a session's system prompt",
        lifetime: "rewritten on each start of that step, kind and repo",
    },
    Entry {
        path: "window-layout.json",
        owner: "prw-app's layout store: the window's panes, sizes and folds",
        lifetime: "kept; written as you move them",
    },
    Entry {
        path: "window-layout.puffin",
        owner: "prw-app's profile store (the developer edition only)",
        lifetime: "kept until the next saved profile",
    },
    Entry {
        path: "login-asked",
        owner: "prw-window's login item: whether Open at login was asked",
        lifetime: "kept, so it is asked once; Uninstall forgets it",
    },
    Entry {
        path: "sleep-spans.json",
        owner: "prw-types' uncounted: when the computer slept or PR Watch was not running",
        lifetime: "kept; the app writes its last look there every minute",
    },
    Entry {
        path: "lent.json",
        owner: "prw-core's lent: the commands a handed change lends a session",
        lifetime: "kept; an entry goes when its change ends",
    },
    Entry {
        path: "tokens/<host>",
        owner: "prw-adapters' token files, for a system with no password store",
        lifetime: "until you sign out",
    },
    Entry {
        path: "skills/<skill>/<file>",
        owner: "prw-install: your copy of each skill",
        lifetime: "kept; an update merges into it",
    },
    Entry {
        path: "skills-base/<skill>/<file>",
        owner: "prw-install: the release's skills your copy came from",
        lifetime: "kept; an update replaces it",
    },
    Entry {
        path: "session-skills/skills/<skill>",
        owner: "prw-core's session skills: links to the skills that load only in PR Watch's sessions",
        lifetime: "kept; renewed at each start",
    },
    Entry {
        path: "session-agents/<session>/",
        owner: "prw-sessions' folder of an Antigravity session",
        lifetime: "until the session ends",
    },
    Entry {
        path: "launchd/<label>.plist, launchd/<label>.env",
        owner: "prw-adapters' session start (macOS only)",
        lifetime: "while the session's host starts",
    },
    Entry {
        path: "refs/confluence/<page>/page.txt",
        owner: "prw-settings: the text of a Confluence reference page",
        lifetime: "kept; the next sync replaces it",
    },
    Entry {
        path: "presets.json.broken",
        owner: "prw-settings: your team presets that could not be read",
        lifetime: "kept until the next one",
    },
    Entry {
        path: ".update.lock",
        owner: "prw-updates' lock",
        lifetime: "locked while an update installs; the system drops the lock with the process",
    },
];

pub const SESSION_ONLY: [&str; 7] = [
    "prw-chat-widgets",
    "prw-local-work",
    "prw-pr-check",
    "prw-pr-conflict",
    "prw-pr-fix",
    "prw-pr-implement",
    "prw-session-watch",
];
