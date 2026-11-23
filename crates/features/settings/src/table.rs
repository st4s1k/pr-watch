//! Settings' fields as one table: each setting's name, section, fold, help and the config.json keys it sets (DECISIONS
//! "The first run is one screen, two when something blocks, and Settings holds the rest"). The checks are
//! prw-settings'; this table only says what the page draws.
use crate::fields::{LEVELS, METHODS, WHEN_BUSY};
use serde_json::Value;

pub type Choices = &'static [(&'static str, &'static str)];

/// How one key is drawn and read back.
#[derive(Clone, Copy)]
pub enum Kind {
    Switch,
    Text,
    Number,
    /// An interval kept in seconds, drawn as "a preset, or a number and a unit" (`interval.rs`): the kind of presets.
    Time(&'static str),
    /// A Jira status of the project, or "—" for none: a pick whose choices the statuses read from Jira fill.
    Status(&'static str),
    /// How the page looks (Theme, Reduce animations): applied and kept at once with the app, never sent with the form.
    Look,
    /// A time of day, 24 h text (`HH:MM`), never a native time field (DECISIONS "Working hours").
    Clock,
    /// A list of values (numbers when they read as one); the first of its kind is what the key takes when left empty.
    Pick(Choices),
    /// One entry per line: plain, or the groups (`name: logins`).
    Lines(Lines),
    /// The watched repos, one row each (`repos.rs`).
    Repos,
    /// A button that posts to this address and shows what it answers; it holds no value.
    Action(&'static str),
    /// The rules, one row each (`rules.rs`).
    Rules,
    /// A tool with a template of its own (`tool_<name>.html`); it holds no value.
    Tool(&'static str),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Lines {
    Plain,
    Groups,
}

/// One config.json key of a setting.
pub struct Part {
    pub label: &'static str,
    pub key: &'static str,
    pub kind: Kind,
    /// The switch (a key) that must be on for this part to be live; else it is grey and not sent.
    pub gate: &'static str,
}

pub struct Setting {
    pub name: &'static str,
    pub section: &'static str,
    /// Under the section's Advanced fold, closed at first.
    pub advanced: bool,
    /// A heading over this setting and the ones after it, until the next heading.
    pub group: &'static str,
    /// Needs Jira: one line with a Jira button stands in for it until Jira is connected.
    pub jira: bool,
    pub help: &'static str,
    pub parts: &'static [Part],
}

impl Setting {
    /// Whether Search keeps this setting: every word typed is in its name, its help or the label of one of its parts.
    pub fn matches(&self, find: &str) -> bool {
        let hay = format!(
            "{} {} {}",
            self.name,
            self.help,
            self.parts
                .iter()
                .map(|p| p.label)
                .collect::<Vec<_>>()
                .join(" ")
        )
        .to_lowercase();
        find.to_lowercase()
            .split_whitespace()
            .all(|word| hay.contains(word))
    }
}

const fn part(label: &'static str, key: &'static str, kind: Kind) -> Part {
    Part {
        label,
        key,
        kind,
        gate: "",
    }
}

/// A part that is live only while the switch `gate` is on.
const fn gated(part: Part, gate: &'static str) -> Part {
    Part { gate, ..part }
}

/// A setting of one key, with no label of its own.
macro_rules! one {
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $kind:expr, $help:expr) => {
        Setting {
            name: $name,
            section: $section,
            advanced: $advanced,
            group: "",
            jira: false,
            help: $help,
            parts: &[Part {
                label: "",
                key: $key,
                kind: $kind,
                gate: "",
            }],
        }
    };
}

/// A setting of one number, its unit after the field: "(min)".
macro_rules! counted {
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $unit:expr, $help:expr) => {
        Setting {
            name: $name,
            section: $section,
            advanced: $advanced,
            group: "",
            jira: false,
            help: $help,
            parts: &[Part {
                label: $unit,
                key: $key,
                kind: Kind::Number,
                gate: "",
            }],
        }
    };
}

macro_rules! switch {
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $help:expr) => {
        one!($name, $section, $advanced, $key, Kind::Switch, $help)
    };
}

const fn grouped(setting: Setting, group: &'static str, jira: bool) -> Setting {
    Setting {
        group,
        jira,
        ..setting
    }
}

const SHARES: Choices = &[
    ("", "No limit"),
    ("5", "5 %"),
    ("10", "10 %"),
    ("20", "20 %"),
    ("30", "30 %"),
    ("50", "50 %"),
];
const STOPS: Choices = &[("", "Off"), ("70", "70 %"), ("80", "80 %"), ("90", "90 %")];
const MODELS: Choices = &[
    ("default", "Default (recommended)"),
    ("opus", "Opus"),
    ("fable", "Fable"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
];
const EFFORTS: Choices = &[
    ("default", "Default (Claude Code's)"),
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
];
const HOW: Choices = &[("auto", "By itself"), ("ask", "Ask me")];

/// A kind of session's model and effort, the keys `auto_review.models.<kind>.model` and `.effort` (Reviews, Advanced).
macro_rules! model_row {
    ($kind:literal, $name:literal) => {
        Setting {
            name: $name,
            section: "reviews",
            advanced: true,
            group: "",
            jira: false,
            help: "The model and effort this kind of session starts with. Default: Claude Code's own.",
            parts: &[
                part("Model", concat!("auto_review.models.", $kind, ".model"), Kind::Pick(MODELS)),
                part("Effort", concat!("auto_review.models.", $kind, ".effort"), Kind::Pick(EFFORTS)),
            ],
        }
    };
}

macro_rules! jira_moves {
    ($($when:literal $label:literal),*; $extra:expr) => {
        &[$(
            part(concat!($label, " · status"), concat!("tickets.jira_moves.", $when, ".status"), Kind::Status("— (no move)")),
            part(concat!($label, " · how"), concat!("tickets.jira_moves.", $when, ".how"), Kind::Pick(HOW)),
        )* $extra]
    };
}

pub static SETTINGS: &[Setting] = &[
    // General
    one!("Title", "general", false, "title", Kind::Text, "The name on the dashboard, in notifications and in the Desktop app."),
    Setting {
        name: "Theme",
        section: "general",
        advanced: false,
        group: "",
        jira: false,
        help: "How every page looks, on this Mac and on your phone. A pick applies at once, with no Save.",
        parts: &[part("", "ui.theme", Kind::Look)],
    },
    Setting {
        name: "Reduce animations",
        section: "general",
        advanced: false,
        group: "",
        jira: false,
        help: "Stills what moves on every page. Not set, it follows Reduce motion in macOS.",
        parts: &[part("", "ui.motion", Kind::Look)],
    },
    one!("Merged PRs stay for", "general", true, "merged_keep", Kind::Time("merged"), "A PR that merged stays on the dashboard this long. Off: it goes at once."),
    counted!("Keep logs for", "general", true, "keep_logs_days", "(days)", "Each log holds today; older days are kept packed this long. 1 to 90."),
    // GitHub
    one!("Host", "github", false, "github_host", Kind::Text, "github.com, or your Enterprise host."),
    one!("Your login", "github", false, "me", Kind::Text, "The account gh is logged in as. A wrong one would post reviews under another name."),
    Setting {
        name: "Check GitHub access",
        section: "github",
        advanced: false,
        group: "",
        jira: false,
        help: "Asks GitHub who you are and whether each repo reads, with the values as typed. Saves nothing.",
        parts: &[part("Check", "github.access", Kind::Action("/settings/github/access"))],
    },
    // Checking
    one!("Check PRs every", "checking", false, "check_interval", Kind::Time("check"), "How often PR Watch looks at GitHub for new PR events. Manual: only when you press Check now."),
    switch!("Notifications", "checking", false, "notifications.on", "A notification for each new PR event and for an error. Off: only a critical error still notifies."),
    Setting {
        name: "Working hours",
        section: "checking",
        advanced: false,
        group: "",
        jira: false,
        help: "On: outside these hours checks slow down, reviews, plans and builds wait, and only a critical error notifies. Local time, 24 h (HH:MM).",
        parts: &[
            part("", "working_hours.on", Kind::Switch),
            gated(part("From", "working_hours.from", Kind::Clock), "working_hours.on"),
            gated(part("to", "working_hours.to", Kind::Clock), "working_hours.on"),
        ],
    },
    Setting {
        name: "Outside the hours",
        section: "checking",
        advanced: true,
        group: "",
        jira: false,
        help: "Time between checks outside the hours. Only a critical error notifies then. Manual: none by itself.",
        parts: &[gated(part("", "after_hours_interval", Kind::Time("after")), "working_hours.on")],
    },
    counted!("Still failing after", "checking", true, "errors.still_failing_minutes", "(min)", "An error that goes on notifies again after this long, until you acknowledge it. 0: only the first time."),
    // Automation
    grouped(switch!("Plan by itself", "automation", false, "tickets.auto_plan", "Your To Do tickets get a session that writes a plan."), "Your tickets", true),
    grouped(switch!("Build by itself", "automation", false, "tickets.auto_build", "A ready plan is built, with a test per criterion and a PR."), "", true),
    grouped(switch!("Fully automatic", "automation", false, "tickets.auto_full", "Started tickets' PRs get Auto-fix and Auto-push; their Jira moves ask nothing."), "", true),
    grouped(switch!("Private review", "automation", false, "auto_review.mine.on", "Each new PR and push of yours gets a private review. Automatic review off stops these too."), "Your PRs", false),
    switch!("Auto-fix", "automation", false, "auto_fix.on", "Findings, comments and failing checks go to the PR's session to fix."),
    switch!("Auto-push", "automation", false, "auto_push.on", "The fixes go up once the review has read them."),
    switch!("Auto-rebase", "automation", false, "auto_rebase.on", "A PR that falls behind main is rebased and pushed."),
    switch!("Auto-merge", "automation", false, "auto_merge.on", "An approved PR with green checks and nothing open is merged."),
    grouped(switch!("Automatic review", "automation", false, "auto_review.on", "Claude reviews new PRs and pushes of teammates by itself, with your Claude plan. It comments in your name."), "Teammates' PRs", false),
    switch!("Approve when clear", "automation", false, "auto_approve.on", "With Full review, a review with nothing open approves the PR. With Comments only, it never approves."),
    grouped(switch!("Finish in Jira", "automation", true, "tickets.finish_in_jira", "A merged PR moves its ticket on in Jira."), "Your tickets", true),
    grouped(switch!("Ask for reviewers", "automation", true, "tickets.ask_reviewers", "When GitHub asked nobody, a new PR of your ticket asks the repo's reviewer group, or one recent reviewer when no group is set."), "Your tickets", false),
    grouped(switch!("Post every reply", "automation", true, "post_every_reply.on", "Each reply to a teammate's comment is posted, not held for you."), "Your PRs", false),
    switch!("Ask again after fixes", "automation", true, "ask_again.on", "Asks a teammate again once a push carries the fixes of their comments."),
    switch!("Solve conflicts by itself", "automation", true, "solve_conflicts.on", "A conflict with main goes to the PR's session to solve."),
    grouped(switch!("Suggest conflict fixes", "automation", true, "suggest_conflicts.on", "A review suggests how to solve a conflict of a teammate's PR."), "Teammates' PRs", false),
    switch!("Look into failing checks", "automation", true, "investigate_checks.on", "A review looks into a check that stays red."),
    // Reviews
    one!("What a review may do", "reviews", false, "review_level", Kind::Pick(LEVELS), "Comments only: comments and a lock while it runs, never an approval or a change request. Full review: also its verdict. Not reviewed: no review by itself."),
    one!("Auto review up to (lines)", "reviews", false, "auto_review.max_lines", Kind::Number, "A bigger PR gets no review by itself, and Review now refuses it. Empty: no limit."),
    one!("Auto reviews per day", "reviews", false, "auto_review.max_per_day", Kind::Number, "Every review that starts counts, private ones too. At the limit the rest wait until midnight and Review now is refused. Empty: no limit."),
    counted!("Wait while the author answers", "reviews", true, "auto_review.quiet_minutes", "(min)", "A background review waits while the author works through your comments, so their changes get one review. 0: it never waits."),
    one!("Goes first after waiting", "reviews", true, "auto_review.max_wait", Kind::Time("wait"), "A big PR goes first once it has waited this long, so smaller ones cannot keep it waiting."),
    one!("PR review workers", "reviews", true, "auto_review.at_once.prs", Kind::Number, "How many of teammates' PRs are reviewed side by side, 1 to 8. Each uses usage at the same time."),
    one!("My PRs workers", "reviews", true, "auto_review.at_once.mine", Kind::Number, "How many private reviews of your own PRs run side by side, 1 to 8, in a queue of their own."),
    one!("When every worker is busy", "reviews", true, "auto_review.when_busy", Kind::Pick(WHEN_BUSY), "What a Review now or Resume does while every worker of that queue is busy."),
    switch!("Review in the background", "reviews", true, "auto_review.background", "PR Watch starts a Claude Code session by itself for each PR to review, one per worker. Off: only Review now starts one."),
    counted!("Time limit per pass", "reviews", true, "auto_review.session_minutes", "(min)", "A review still running after this long is stopped, and its lock comes off."),
    counted!("Open for questions", "reviews", true, "auto_review.stay_open_minutes", "(min)", "After its pass a review session stays open this long for your questions. 0: it closes at once."),
    grouped(model_row!("full", "Full review of others' PRs"), "Model per kind of session", false),
    model_row!("recheck", "Recheck of others' PRs"),
    model_row!("mine_first", "Your first private review"),
    model_row!("mine_recheck", "Your private recheck"),
    model_row!("description", "Description-only pass"),
    model_row!("conflict", "Conflict pass"),
    model_row!("checks", "Failing-check pass"),
    model_row!("channel", "Answering your session"),
    model_row!("planning", "Planning a ticket"),
    model_row!("building", "Building a ticket"),
    // Usage
    switch!("Read my plan's usage", "usage", false, "usage.read", "With your Claude Code login on this Mac, the numbers /usage shows. Read only; nothing is sent anywhere else. Turning it on with no limit set picks Week 20 % and both stops at 90 %."),
    Setting {
        name: "Your plan's usage",
        section: "usage",
        advanced: false,
        group: "",
        jira: false,
        help: "",
        parts: &[part("", "tools.usage_numbers", Kind::Tool("usage_numbers"))],
    },
    Setting {
        name: "PR Watch may use",
        section: "usage",
        advanced: false,
        group: "",
        jira: false,
        help: "PR Watch's own share of your plan, its budget. The week's is spread over the week, so it starts small and is whole about a day before the reset.",
        parts: &[
            gated(part("5-hour window", "usage.window", Kind::Pick(SHARES)), "usage.read"),
            gated(part("Week", "usage.week", Kind::Pick(SHARES)), "usage.read"),
        ],
    },
    Setting {
        name: "Stop PR Watch when I'm at",
        section: "usage",
        advanced: false,
        group: "",
        jira: false,
        help: "Counts everything: your sessions, the web, the phone. A pass starts only if it fits under each.",
        parts: &[
            gated(part("5-hour window", "usage.stop_window", Kind::Pick(STOPS)), "usage.read"),
            gated(part("Week", "usage.stop_week", Kind::Pick(STOPS)), "usage.read"),
        ],
    },
    Setting {
        name: "Resume and its gap",
        section: "usage",
        advanced: true,
        group: "",
        jira: false,
        help: "On: passes stop at the week's budget line and go on once PR Watch's use is the gap under it. The gap is in % of your week.",
        parts: &[
            part("Resume", "usage.resume", Kind::Switch),
            gated(part("Gap", "usage.gap", Kind::Number), "usage.resume"),
        ],
    },
    // My PRs
    one!("Merge my PRs with", "mine", false, "auto_merge.method", Kind::Pick(METHODS), "How Auto-merge merges a PR of yours into main. Squash makes one commit of the PR. Merge commit and Rebase keep its commits. The repo must allow the method on GitHub. While Auto-merge is off, this does nothing."),
    // Tickets
    Setting {
        name: "Jira moves",
        section: "tickets",
        advanced: false,
        group: "",
        jira: true,
        help: "The status a ticket moves to at each step, and whether PR Watch moves it or asks you. With Fully automatic on, every move is made by itself.",
        parts: jira_moves!("start" "Start", "pr" "PR opened", "merge" "Merged", "story" "Story done", "hand" "A part by hand is left"; part("", "tools.statuses", Kind::Tool("statuses"))),
    },
    grouped(one!("Open groups up to", "tickets", false, "tickets.open_up_to", Kind::Status(""), "On My tickets, each active sprint's status groups start open up to this status, in the board's order. The rest start folded."), "", true),
    one!("Testing statuses", "tickets", true, "tickets.testing_statuses", Kind::Text, "A ticket of yours in a testing status stays on My tickets, whoever tests it. A status with \"test\" or \"QA\" in its name counts by itself. Name your team's others here, split by commas."),
    one!("Sessions at once", "tickets", true, "tickets.at_once", Kind::Number, "How many sessions on your tickets plan or build at the same time, 1 to 4."),
    counted!("Remind after", "tickets", true, "tickets.remind_hours", "(h)", "A state that waits for you, such as Plan ready or Asks you, notifies you once after this many hours, 1 to 168."),
    one!("Start in my session", "tickets", true, "tools.mine", Kind::Tool("mine"), "Pick a skill of yours, such as ticket-workflow. A row's menu on My tickets then offers Start in my session, which opens your own session with it on that ticket, and PR Watch keeps off the ticket. A pick is kept at once, with no Save."),
    one!("Tickets folder", "tickets", true, "tickets_dir", Kind::Text, "Where Claude keeps its notes on each ticket and its review records."),
    // Repos & rules
    one!("Repos", "repos", false, "repos", Kind::Repos, "The repos whose PRs you watch: Auto review for each, and under its details a short name, a host, a local folder and the Auto-rebase check. Search yours to add one."),
    one!("Team presets", "repos", false, "tools.presets", Kind::Tool("presets"), "A team's repos with their switches, and its hours, check interval, Jira team, groups and rules when it has them. Use saves at once and never removes a repo. Undo last save puts it back."),
    one!("Rules", "repos", false, "rules", Kind::Rules, "Each rule answers one question: how are these PRs reviewed? Higher wins, everywhere. The settings in Automation and Reviews are the defaults, the lowest line of their kind."),
    one!("Effective settings", "repos", false, "tools.effective", Kind::Tool("effective"), "The result of the rules above, for every repo and author. Hover or focus a cell to see the rule that decided it. It follows your edits before you save."),
    one!("Groups", "repos", false, "groups", Kind::Lines(Lines::Groups), "A name for a list of GitHub logins. A rule takes it as its author, and Ask for reviewers asks its logins. Edit opens the list, where you type a login and press Enter."),
    Setting {
        name: "Reference repos",
        section: "repos",
        advanced: true,
        group: "",
        jira: false,
        help: "Local folders the review skills read for decisions and contracts, one per line. A git folder is read at its latest main and never changed. A folder with no git is read as it is on disk.",
        parts: &[
            part("", "reference_repos", Kind::Lines(Lines::Plain)),
            part("", "tools.refs", Kind::Tool("refs")),
        ],
    },
    // Jira
    one!("Site", "jira", false, "jira_site", Kind::Text, "Your Jira's address, e.g. https://acme.atlassian.net. My tickets, the ticket switches and a review that reads a PR's ticket need it, with the login below."),
    one!("Work email", "jira", false, "tools.jira_email", Kind::Tool("jira_email"), "The address you sign in to Jira with. A personal address fails even with a good token. Kept with the token, never in config.json."),
    one!("API token", "jira", false, "tools.jira_token", Kind::Tool("jira_token"), "Made on Atlassian's token page. Test asks Jira and saves nothing. With the box empty it tries the saved token. Kept on this Mac where only you can read it, never in config.json."),
    one!("Jira team", "jira", false, "jira_team", Kind::Text, "Your team's value in a ticket's Team field. Claude keeps another team's tickets in a folder of their own. Optional."),
    // Updates
    switch!("Install updates automatically", "updates", false, "auto_update", "Installs a new release by itself when it is safe, and tells you what changed."),
    switch!("Beta updates", "updates", true, "update_beta", "Get each version as soon as it is built, before its full tests have run."),
    switch!("Show What's new", "updates", true, "update_show_whats_new", "Opens the list of changes once after each update."),
    one!("Look for updates every", "updates", true, "update_check_interval", Kind::Time("update"), "How often the watcher looks for a new release. Off: only Check for updates."),
    // Claude Code
    one!("Review skills", "claude", false, "tools.review_skills", Kind::Tool("review_skills"), "The skills Claude reviews, fixes and rebases with. Your copy: your edits stay and an update merges them. PR Watch's own sessions load them too, so keep this on while it reviews, fixes or builds for you."),
    one!("Show waiting PRs when you start Claude", "claude", false, "tools.waiting_prs", Kind::Tool("waiting_prs"), "A Claude session you open in a watched repo's folder starts with that repo's PRs that wait for you. On adds one hook to ~/.claude/settings.json after a backup, and off removes it."),
    one!("Ticket-workflow skill", "claude", false, "tools.ticket_workflow", Kind::Tool("ticket_workflow"), "Claude takes a Jira ticket from plan to merge in your own session. Installs PR Watch's prw-ticket-workflow. Your own ticket-workflow skill holds the team rules (TEAM.md); PR Watch writes a small one when you have none, then never changes it."),
    one!("Your instructions", "claude", true, "tools.instructions", Kind::Tool("instructions"), "Your own files, skills and texts for the session PR Watch starts on a ticket of yours, on top of its own skill. A repo's own win over Every repo's. Each change counts at once, with no Save."),
    one!("Permission rules", "claude", true, "tools.permission_rules", Kind::Tool("permission_rules"), "Lets Claude Code run PR Watch's prw without asking you, so a coding agent in auto mode can change PR Watch's switches. Add them for me puts the rule in permissions.allow of ~/.claude/settings.json after a backup."),
    // Phone
    one!("Open on your phone", "phone", false, "tools.phone", Kind::Tool("phone"), "See your PRs and press their buttons from your phone, on the same Wi-Fi as this Mac. It turns on and off at once, with no Save. Nothing is opened to the internet. It is plain http, so use it at home, not on public Wi-Fi."),
    // Advanced
    one!("Update from branch", "advanced", false, "update_branch", Kind::Text, "Only for a copy of PR Watch run from a git clone. It installs the releases on this branch, e.g. main or origin/main. Empty means the branch the clone tracks. The installed app ignores this field."),
];

pub fn of_section(section: &str) -> impl Iterator<Item = &'static Setting> + '_ {
    SETTINGS.iter().filter(move |s| s.section == section)
}

/// What the page calls the thing a check's key points at: a repo by its `owner/name` (`repos.<n>`, or "Repo <n+1>"
/// while the row has none), any other key by its setting's name. A key no setting holds stays as it is.
pub fn named(key: &str, raw: &Value) -> String {
    let row = key
        .strip_prefix("repos.")
        .and_then(|rest| rest.split('.').next()?.parse::<usize>().ok());
    if let Some(row) = row {
        return match raw["repos"][row]["repo"].as_str() {
            Some(repo) if !repo.is_empty() => repo.to_string(),
            _ => format!("Repo {}", row + 1),
        };
    }
    SETTINGS
        .iter()
        .find(|s| {
            s.parts
                .iter()
                .any(|p| key == p.key || key.starts_with(&format!("{}.", p.key)))
        })
        .map_or(key, |s| s.name)
        .to_string()
}

/// The id a setting is linked by (`/settings/reviews#goes-first-after-waiting`) and the tour stops at.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

impl Kind {
    /// Whether the window edits this kind one key at a time, saved at once (`Apply::set`). The rest are the page's tools:
    /// repos, rules, lines, its look and its buttons; a tool has a press of its own.
    pub fn is_plain(self) -> bool {
        matches!(
            self,
            Kind::Switch
                | Kind::Text
                | Kind::Number
                | Kind::Time(_)
                | Kind::Status(_)
                | Kind::Clock
                | Kind::Pick(_)
        )
    }

    /// Whether the window draws this kind: the plain ones and the tools, not the look (part 37) nor a button of the page.
    pub fn in_window(self) -> bool {
        !matches!(self, Kind::Look | Kind::Action(_))
    }
}

/// The part that keeps `key`, when it is one `Kind::is_plain` says the window saves by itself.
pub fn editable(key: &str) -> Option<&'static Part> {
    SETTINGS
        .iter()
        .flat_map(|setting| setting.parts)
        .find(|part| part.key == key && part.kind.is_plain())
}
