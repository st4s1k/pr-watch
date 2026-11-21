// The remaining sample data for the panes that have not moved to `prw serve` yet (Repos, My tickets, Activity, Errors,
// Recent, Logs, Sessions). My PRs reads from `/api/my-prs`; this file goes when the rest move.
use prw_ui::theme::Tone;

pub struct RepoRow {
    pub name: &'static str,
    pub dot: Tone,
    pub count: u32,
}

pub const REPOS: [RepoRow; 2] = [
    RepoRow {
        name: "api",
        dot: Tone::Green,
        count: 2,
    },
    RepoRow {
        name: "web",
        dot: Tone::Red,
        count: 0,
    },
];

pub const MY_TICKETS: [&str; 6] = [
    "PW-412 Retry upload on timeout",
    "PW-418 Paging for the order list",
    "PW-420 Cache the price list",
    "PW-431 New login page",
    "PW-433 Rename the cart events",
    "PW-440 Bump the date library",
];

pub const ERRORS: [&str; 1] = ["13:44  web #80 held: old Stale-main guard"];

#[derive(Clone, Copy)]
pub enum Kind {
    NewPr,
    Held,
    Reply,
    Push,
}

pub const RECENT: [(Kind, &str, &str); 5] = [
    (Kind::NewPr, "api #215: new PR by Lena Kim", "14:30"),
    (Kind::Held, "web #80 held (old Stale-main guard)", "13:44"),
    (Kind::Reply, "api #209: reply from James Okafor", "13:42"),
    (Kind::Push, "web #80: new push by James Okafor", "09:30"),
    (Kind::NewPr, "web #81: new PR by Lena Kim", "08:30"),
];

pub const LOGS: [&str; 8] = [
    "14:30:02  info   check done: 2 repos, 15 open, 1 new",
    "14:30:01  info   api: 9 open, 1 new (#215)",
    "14:30:01  info   web: 6 open, 0 new",
    "14:29:02  info   check start (every 1 m)",
    "13:44:10  warn   web #80 held: old Stale-main guard",
    "13:42:31  info   api #209: reply from James Okafor",
    "13:10:44  info   web #80: review finished, changes requested",
    "13:02:07  info   web #80: review start",
];

/// A session: its name, what it does, and how long it has run
pub const SESSIONS: [(&str, &str, &str, Tone); 3] = [
    ("review api #214", "Find, 4 of 6", "1 min", Tone::Blue),
    ("review api #217", "Read, 2 of 6", "3 min", Tone::Blue),
    ("my PRs", "idle", "", Tone::Muted),
];
