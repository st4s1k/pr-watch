// The fake data of the window: the pull requests, their details and the lists of the side and bottom panes. Taken from
// app-frame-2.html. Nothing is read from anywhere; nothing changes except what the window itself keeps in `State`.
use crate::theme::Tone;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    YourTurn,
    Reviewing,
    AuthorsTurn,
    Quiet,
}

impl Group {
    pub const ALL: [Group; 4] = [
        Group::YourTurn,
        Group::Reviewing,
        Group::AuthorsTurn,
        Group::Quiet,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::YourTurn => "Your turn",
            Group::Reviewing => "Reviewing now",
            Group::AuthorsTurn => "Author's turn",
            Group::Quiet => "Quiet",
        }
    }

    /// The words after a group's count, when it has any
    pub fn note(self) -> &'static str {
        match self {
            Group::Quiet => "nothing needs you",
            _ => "",
        }
    }
}

/// The dot at the start of a row
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ring(Tone), // a filled dot in a ring: it needs you, or it runs
    Diamond,    // the author must fix something
    Hollow,     // nothing to do
}

pub struct Finding {
    pub text: &'static str,
    pub place: &'static str,
    pub tone: Tone,
}

pub struct Pr {
    pub num: u32,
    pub repo: &'static str,
    pub title: &'static str,
    pub author: &'static str,
    pub age: &'static str,
    pub group: Group,
    pub mark: Mark,
    pub state: &'static str, // the coloured words at the right
    pub tone: Tone,
    pub failed_check: bool,   // the red cross after the title
    pub stages: bool,         // the "Stages" chip
    pub skip: bool,           // the "Skip" button of an opened row
    pub review: &'static str, // the second line of an opened row, left of its buttons
    pub findings: &'static [Finding],
}

const NONE: &[Finding] = &[];

const FINDINGS_209: &[Finding] = &[
    Finding {
        text: "The retry loop has no upper bound",
        place: "Upload.rs:52",
        tone: Tone::Red,
    },
    Finding {
        text: "The timeout is not configurable",
        place: "Config.rs:12",
        tone: Tone::Amber,
    },
];

const FINDINGS_80: &[Finding] = &[
    Finding {
        text: "The header height is fixed at 64 px",
        place: "Header.tsx:18",
        tone: Tone::Red,
    },
    Finding {
        text: "The menu does not close on Esc",
        place: "Menu.tsx:40",
        tone: Tone::Red,
    },
    Finding {
        text: "No test for the narrow width",
        place: "",
        tone: Tone::Muted,
    },
];

#[allow(clippy::too_many_arguments)]
const fn pr(
    num: u32,
    repo: &'static str,
    title: &'static str,
    author: &'static str,
    age: &'static str,
    group: Group,
    mark: Mark,
    state: &'static str,
    tone: Tone,
) -> Pr {
    Pr {
        num,
        repo,
        title,
        author,
        age,
        group,
        mark,
        state,
        tone,
        failed_check: false,
        stages: matches!(group, Group::AuthorsTurn),
        skip: matches!(group, Group::YourTurn | Group::Reviewing),
        review: "review: auto",
        findings: NONE,
    }
}

pub const PRS: [Pr; 15] = [
    Pr {
        findings: FINDINGS_209,
        ..pr(
            209,
            "api",
            "Retry upload on timeout",
            "James Okafor",
            "1 h",
            Group::YourTurn,
            Mark::Ring(Tone::Amber),
            "James Okafor replied",
            Tone::Amber,
        )
    },
    Pr {
        review: "review: auto   ...  Checks running",
        skip: false,
        ..pr(
            215,
            "api",
            "Fix a typo in the README",
            "Lena Kim",
            "20 s",
            Group::YourTurn,
            Mark::Ring(Tone::Amber),
            "New PR by Lena Kim",
            Tone::Amber,
        )
    },
    pr(
        214,
        "api",
        "Split the ledger writer",
        "mia",
        "1 min",
        Group::Reviewing,
        Mark::Ring(Tone::Blue),
        "Reviewing · 4/6 Find",
        Tone::Blue,
    ),
    pr(
        217,
        "api",
        "Add paging to the order list",
        "Lena Kim",
        "3 min",
        Group::Reviewing,
        Mark::Ring(Tone::Blue),
        "Reviewing · 2/6 Read",
        Tone::Blue,
    ),
    Pr {
        failed_check: true,
        findings: FINDINGS_80,
        ..pr(
            80,
            "web",
            "Fix the header on small screens",
            "James Okafor",
            "40 min",
            Group::AuthorsTurn,
            Mark::Diamond,
            "Author must fix: changes requested by anna",
            Tone::Red,
        )
    },
    pr(
        77,
        "web",
        "New checkout page",
        "Lena Kim",
        "3 h",
        Group::AuthorsTurn,
        Mark::Hollow,
        "Nothing new since your last look",
        Tone::Plain,
    ),
    pr(
        81,
        "web",
        "Move the footer",
        "Lena Kim",
        "6 h",
        Group::AuthorsTurn,
        Mark::Diamond,
        "Author must fix conflicts",
        Tone::Red,
    ),
    pr(
        211,
        "api",
        "Cache the price list",
        "mia",
        "1 d",
        Group::AuthorsTurn,
        Mark::Hollow,
        "Waits for the author",
        Tone::Plain,
    ),
    Pr {
        failed_check: true,
        ..pr(
            206,
            "api",
            "Drop the old export job",
            "anna",
            "2 d",
            Group::AuthorsTurn,
            Mark::Diamond,
            "Author must fix: checks failed",
            Tone::Red,
        )
    },
    pr(
        83,
        "web",
        "Rename the cart events",
        "mia",
        "5 h",
        Group::AuthorsTurn,
        Mark::Hollow,
        "Waits for the author",
        Tone::Plain,
    ),
    pr(
        219,
        "api",
        "Bump the date library",
        "anna",
        "1 d",
        Group::AuthorsTurn,
        Mark::Diamond,
        "Author must fix conflicts",
        Tone::Red,
    ),
    pr(
        74,
        "web",
        "Tidy the lint rules",
        "mia",
        "4 d",
        Group::Quiet,
        Mark::Hollow,
        "Approved",
        Tone::Plain,
    ),
    pr(
        85,
        "web",
        "New login page",
        "Lena Kim",
        "2 d",
        Group::Quiet,
        Mark::Hollow,
        "Draft",
        Tone::Plain,
    ),
    pr(
        202,
        "api",
        "Log slow queries",
        "James Okafor",
        "6 d",
        Group::Quiet,
        Mark::Hollow,
        "Approved",
        Tone::Plain,
    ),
    pr(
        72,
        "web",
        "Drop unused fonts",
        "anna",
        "7 d",
        Group::Quiet,
        Mark::Hollow,
        "Approved",
        Tone::Plain,
    ),
];

/// The first PR number of a group's rows is found by filtering; a group's rows keep this order
pub fn in_group(group: Group) -> impl Iterator<Item = &'static Pr> {
    PRS.iter().filter(move |p| p.group == group)
}

pub fn find(num: u32) -> Option<&'static Pr> {
    PRS.iter().find(|p| p.num == num)
}

// ---- the detail pane ----

pub struct Stage {
    pub name: &'static str,
    pub note: &'static str,
    pub time: &'static str,
}

pub struct Check {
    pub name: &'static str,
    pub note: &'static str,
    pub passed: bool,
    pub log: bool, // a "Log" link at the right
}

pub struct Event {
    pub text: &'static str,
    pub time: &'static str,
}

pub struct Detail {
    pub size: &'static str,
    pub stages: &'static [Stage],
    pub checks: &'static [Check],
    pub events: &'static [Event],
}

const STAGES: &[Stage] = &[
    Stage {
        name: "Get ready",
        note: "lock, ticket, code",
        time: "13:02",
    },
    Stage {
        name: "Read",
        note: "the diff and the ticket",
        time: "13:04",
    },
    Stage {
        name: "Find",
        note: "3 findings, 2 comments",
        time: "13:07",
    },
    Stage {
        name: "Finish",
        note: "changes requested",
        time: "13:10",
    },
];

const CHECKS_80: &[Check] = &[
    Check {
        name: "test",
        note: "required: blocks the merge",
        passed: false,
        log: true,
    },
    Check {
        name: "PR Size Labeler",
        note: "not required",
        passed: true,
        log: false,
    },
    Check {
        name: "build",
        note: "",
        passed: true,
        log: false,
    },
];

const CHECKS_OK: &[Check] = &[
    Check {
        name: "build",
        note: "",
        passed: true,
        log: false,
    },
    Check {
        name: "test",
        note: "required",
        passed: true,
        log: false,
    },
];

const EVENTS_80: &[Event] = &[
    Event {
        text: "Held (old Stale-main guard)",
        time: "13:44",
    },
    Event {
        text: "anna requested changes",
        time: "13:10",
    },
    Event {
        text: "New push by James Okafor",
        time: "09:30",
    },
];

const EVENTS_NEW: &[Event] = &[Event {
    text: "New pull request",
    time: "08:30",
}];

/// What the detail pane shows for a PR: the stages and events of #80 are the picture's, the rest share a plain set
pub fn detail(pr: &Pr) -> Detail {
    let is_80 = pr.num == 80;
    Detail {
        size: if is_80 {
            "3 files, 42 lines"
        } else {
            "1 file, 8 lines"
        },
        stages: STAGES,
        checks: if is_80 { CHECKS_80 } else { CHECKS_OK },
        events: if is_80 { EVENTS_80 } else { EVENTS_NEW },
    }
}

// ---- the side and bottom panes ----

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

pub const MY_PRS: [&str; 3] = [
    "api #221 Add the audit log",
    "web #88 Dark mode for the header",
    "api #223 Drop the v1 routes",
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
