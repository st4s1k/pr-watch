// The remaining sample data for the panes that have not moved to `prw serve` yet (Recent, Sessions). My PRs reads from
// `/api/my-prs`, My tickets from `/api/tickets`, Errors from `/api/errors`, Activity from `/api/activity` and Logs from
// `/api/logs`; this file goes when the rest move.
use prw_ui::theme::Tone;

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

/// A session: its name, what it does, and how long it has run
pub const SESSIONS: [(&str, &str, &str, Tone); 3] = [
    ("review api #214", "Find, 4 of 6", "1 min", Tone::Blue),
    ("review api #217", "Read, 2 of 6", "3 min", Tone::Blue),
    ("my PRs", "idle", "", Tone::Muted),
];
