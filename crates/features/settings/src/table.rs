use crate::fields::{LEVELS, METHODS, WHEN_BUSY};
use prw_core::cli::Cli;
use serde_json::Value;

pub type Choices = &'static [(&'static str, &'static str)];

#[derive(Clone, Copy)]
pub enum Kind {
    Switch,
    Text,
    Number,
    Time(&'static str),
    Status(&'static str),
    Look,
    Clock,
    Pick(Choices),
    Model,
    Effort,
    Executor,
    Groups,
    Repos,
    Action(&'static str),
    Rules,
    ProviderRules,
    Tool(&'static str),
}

#[derive(Clone, Copy)]
pub struct Part {
    pub label: &'static str,
    pub key: &'static str,
    pub kind: Kind,
    pub gate: &'static str,
}

#[derive(Clone, Copy)]
pub struct Setting {
    pub name: &'static str,
    pub section: &'static str,
    pub advanced: bool,
    pub fold: &'static str,
    pub group: &'static str,
    pub jira: bool,
    pub help: &'static str,
    pub more: &'static str,
    pub parts: &'static [Part],
}

impl Setting {
    pub fn matches(&self, find: &str) -> bool {
        let hay = format!(
            "{} {} {} {} {}",
            self.name,
            self.help,
            self.more,
            self.fold,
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

    pub fn is_plus(&self) -> bool {
        if self.jira || matches!(self.section, "tickets" | "mine") {
            return true;
        }
        self.parts.iter().any(|part| {
            matches!(
                part.key,
                "jira_site"
                    | "jira_team"
                    | "tools.jira_email"
                    | "tools.jira_token"
                    | "auto_review.mine.on"
                    | "auto_fix.on"
                    | "auto_push.on"
                    | "auto_rebase.on"
                    | "auto_merge.on"
                    | "post_every_reply.on"
                    | "ask_again.on"
                    | "solve_conflicts.on"
                    | "auto_review.at_once.mine"
                    | "tickets_dir"
                    | "tools.ticket_workflow"
                    | "tools.instructions"
                    | "tools.mine"
            ) || part.key.starts_with("tickets.")
                || part
                    .key
                    .strip_prefix("auto_review.models.")
                    .and_then(|rest| rest.split('.').next())
                    .is_some_and(|kind| {
                        matches!(
                            kind,
                            "mine_first"
                                | "mine_recheck"
                                | "channel"
                                | "planning"
                                | "building"
                                | "local"
                                | "fix"
                        )
                    })
        })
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

const fn gated(part: Part, gate: &'static str) -> Part {
    Part { gate, ..part }
}

macro_rules! one {
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $kind:expr, $help:expr, $more:expr) => {
        Setting {
            name: $name,
            section: $section,
            advanced: $advanced,
            fold: "",
            group: "",
            jira: false,
            help: $help,
            more: $more,
            parts: &[Part {
                label: "",
                key: $key,
                kind: $kind,
                gate: "",
            }],
        }
    };
}

macro_rules! counted {
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $unit:expr, $help:expr, $more:expr) => {
        Setting {
            name: $name,
            section: $section,
            advanced: $advanced,
            fold: "",
            group: "",
            jira: false,
            help: $help,
            more: $more,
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
    ($name:expr, $section:expr, $advanced:expr, $key:expr, $help:expr, $more:expr) => {
        one!($name, $section, $advanced, $key, Kind::Switch, $help, $more)
    };
}

const fn folded(setting: Setting, fold: &'static str) -> Setting {
    Setting { fold, ..setting }
}

const fn jira_only(setting: Setting) -> Setting {
    Setting {
        jira: true,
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
const MODEL_HELP: &str = "Each kind starts with its row's model and effort.";
const MODEL_MORE: &str = "Each provider keeps its own values.";
const HOW: Choices = &[("auto", "By itself"), ("ask", "Ask me")];
const SUBTASK_HAND: Choices = &[
    ("close", "Close it, checks to its story"),
    ("row", "Move it as this row"),
];

macro_rules! model_row {
    ($kind:literal, $name:literal) => {
        model_row!($kind, $name, "", "")
    };
    ($kind:literal, $name:literal, $help:expr, $more:expr) => {
        Setting {
            name: $name,
            section: "claude",
            advanced: false,
            fold: "Model per kind",
            group: "",
            jira: false,
            help: $help,
            more: $more,
            parts: &[
                part(
                    "Model",
                    concat!("auto_review.models.", $kind, ".model"),
                    Kind::Model,
                ),
                part(
                    "Effort",
                    concat!("auto_review.models.", $kind, ".effort"),
                    Kind::Effort,
                ),
                part(
                    "Executor",
                    concat!("auto_review.models.", $kind, ".executor"),
                    Kind::Executor,
                ),
            ],
        }
    };
}

macro_rules! jira_moves {
    ($($when:literal $label:literal),*; $($extra:expr),+) => {
        &[$(
            part(concat!($label, " · status"), concat!("tickets.jira_moves.", $when, ".status"), Kind::Status("— (no move)")),
            part(concat!($label, " · how"), concat!("tickets.jira_moves.", $when, ".how"), Kind::Pick(HOW)),
        )* $($extra),+]
    };
}

pub static SETTINGS: &[Setting] = &[
    Setting {
        name: "Theme",
        section: "general",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "How every page looks.",
        more: "A pick applies at once, with no Save.",
        parts: &[part("", "ui.theme", Kind::Look)],
    },
    Setting {
        name: "Reduce animations",
        section: "general",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "Stills what moves on every page.",
        more: if cfg!(target_os = "macos") {
            "Not set, it follows Reduce motion in macOS."
        } else {
            "Not set, it follows Reduce motion in your system."
        },
        parts: &[part("", "ui.motion", Kind::Look)],
    },
    one!(
        "Check PRs every",
        "general",
        false,
        "check_interval",
        Kind::Time("check"),
        "How often PR Watch checks GitHub for PR events.",
        "Manual: only when you press Check now."
    ),
    switch!(
        "Notifications",
        "general",
        false,
        "notifications.on",
        "Notify on each new PR event and error.",
        "Off: only a critical error still notifies."
    ),
    Setting {
        name: "Working hours",
        section: "general",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "Pause reviews, plans and builds outside these hours.",
        more: "Outside these hours checks slow down and only critical errors notify. Local time, 24 h (HH:MM).",
        parts: &[
            part("", "working_hours.on", Kind::Switch),
            gated(part("From", "working_hours.from", Kind::Clock), "working_hours.on"),
            gated(part("to", "working_hours.to", Kind::Clock), "working_hours.on"),
        ],
    },
    switch!(
        "Install updates automatically",
        "general",
        false,
        "auto_update",
        "Install new releases automatically when safe.",
        "Tells you what changed after each update."
    ),
    Setting {
        name: "Outside the hours",
        section: "general",
        advanced: true,
        fold: "",
        group: "",
        jira: false,
        help: "Check interval outside working hours.",
        more: "Only a critical error notifies then. Manual: none by itself.",
        parts: &[gated(part("", "after_hours_interval", Kind::Time("after")), "working_hours.on")],
    },
    counted!(
        "Still failing after",
        "general",
        true,
        "errors.still_failing_minutes",
        "(min)",
        "Repeat error notifications after this long.",
        "Stops once you acknowledge the error. 0: only the first time."
    ),
    switch!(
        "Beta updates",
        "general",
        true,
        "update_beta",
        "Offer each version as soon as it builds.",
        "Before its full tests have run."
    ),
    switch!(
        "Show What's new",
        "general",
        true,
        "update_show_whats_new",
        "Open the list of changes after each update.",
        ""
    ),
    one!(
        "Look for updates every",
        "general",
        true,
        "update_check_interval",
        Kind::Time("update"),
        "How often to check for new releases.",
        "Off: only Check for updates."
    ),
    one!(
        "Merged PRs stay for",
        "general",
        true,
        "merged_keep",
        Kind::Time("merged"),
        "How long merged PRs stay on the dashboard.",
        "Off: merged PRs leave at once."
    ),
    counted!(
        "Keep logs for",
        "general",
        true,
        "keep_logs_days",
        "(days)",
        "How many days of packed logs to keep.",
        "Each log holds today; older days are kept packed. 1 to 90."
    ),
    one!(
        "Update from branch",
        "general",
        true,
        "update_branch",
        Kind::Text,
        "Install releases from a git branch.",
        "Only for a copy run from a git clone, e.g. main or origin/main. Empty means the tracked branch. Installed app ignores this."
    ),
    Setting {
        name: "Check GitHub access",
        section: "accounts",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "Verify your GitHub login and repo access.",
        more: "Asks GitHub who you are and whether each repo reads.",
        parts: &[part("Check", "github.access", Kind::Action("/settings/github/access"))],
    },
    one!(
        "Site",
        "accounts",
        false,
        "jira_site",
        Kind::Text,
        "Your Jira address.",
        "My tickets, ticket switches and ticket-aware reviews need it with your login."
    ),
    one!(
        "Work email",
        "accounts",
        false,
        "tools.jira_email",
        Kind::Tool("jira_email"),
        "The email address you sign in to Jira with.",
        "A personal address fails even with a good token. Kept with the token, never in config.json."
    ),
    one!(
        "API token",
        "accounts",
        false,
        "tools.jira_token",
        Kind::Tool("jira_token"),
        "Atlassian API token for Jira access.",
        "Made on Atlassian's token page. Test asks Jira and saves nothing. Empty box tries the saved token. Never in config.json."
    ),
    one!(
        "Jira team",
        "accounts",
        false,
        "jira_team",
        Kind::Text,
        "Your team's value in Jira's Team field.",
        "PR Watch keeps another team's tickets in a folder of their own. Optional."
    ),
    switch!(
        "Read Slack",
        "accounts",
        false,
        "slack.on",
        "Read watched Slack channels, DMs and mentions.",
        "Off by default. Read-only: PR Watch never posts to Slack."
    ),
    one!(
        "Watched channels",
        "accounts",
        false,
        "slack.channels",
        Kind::Text,
        "Slack channel names or IDs to watch.",
        "Comma-separated channel names or IDs. Direct messages are always read when Slack is on."
    ),
    one!(
        "Read Slack every",
        "accounts",
        false,
        "slack.interval",
        Kind::Time("slack"),
        "How often to read Slack, at least 60 s.",
        "Default is 5 minutes."
    ),
    one!(
        "Slack Client ID",
        "accounts",
        false,
        "slack.client_id",
        Kind::Text,
        "Internal Slack app Client ID for sign-in.",
        "Needed for browser OAuth sign-in. Optional when pasting a user token."
    ),
    switch!(
        "Auto review",
        "reviews",
        false,
        "auto_review.on",
        "Review teammates' new PRs and pushes automatically.",
        "Uses your AI provider plan and comments in your name."
    ),
    switch!(
        "Approve when clear",
        "reviews",
        false,
        "auto_approve.on",
        "Approve a PR when review finds nothing open.",
        "Only with Full review. With Comments only, it never approves."
    ),
    one!(
        "What a review may do",
        "reviews",
        false,
        "review_level",
        Kind::Pick(LEVELS),
        "Default review level for teammates' PRs.",
        "Comments only: comments and a lock, never an approval. Full review: also its verdict. Not reviewed: no review by itself."
    ),
    one!(
        "Auto review up to (lines)",
        "reviews",
        false,
        "auto_review.max_lines",
        Kind::Number,
        "Skip automatic review for larger PRs.",
        "A bigger PR gets no automatic review and Review now refuses it. Empty means no limit."
    ),
    one!(
        "Auto reviews per day",
        "reviews",
        false,
        "auto_review.max_per_day",
        Kind::Number,
        "Maximum reviews started per day.",
        "Every review counts, private ones too. At the limit the rest wait until midnight. Empty means no limit."
    ),
    switch!(
        "Suggest conflict fixes",
        "reviews",
        true,
        "suggest_conflicts.on",
        "Suggest how to resolve conflicts on teammates' PRs.",
        ""
    ),
    switch!(
        "Look into failing checks",
        "reviews",
        true,
        "investigate_checks.on",
        "Investigate required checks that fail on teammates' PRs.",
        ""
    ),
    counted!(
        "Wait while the author answers",
        "reviews",
        true,
        "auto_review.quiet_minutes",
        "(min)",
        "Pause background review while the author replies.",
        "Gives the author time to work through comments for one review. 0: never waits."
    ),
    one!(
        "Goes first after waiting",
        "reviews",
        true,
        "auto_review.max_wait",
        Kind::Time("wait"),
        "Move big PRs to front after waiting.",
        "Prevents smaller PRs from keeping a big PR waiting indefinitely."
    ),
    one!(
        "PR review workers",
        "reviews",
        true,
        "auto_review.at_once.prs",
        Kind::Number,
        "Teammates' PRs reviewed side by side.",
        "1 to 8 workers. Each uses usage at the same time."
    ),
    one!(
        "When every worker is busy",
        "reviews",
        true,
        "auto_review.when_busy",
        Kind::Pick(WHEN_BUSY),
        "What Review now, Go first or Move up does then.",
        "Move up counts when it brings the PR to the top. Resume always waits for the next free worker."
    ),
    switch!(
        "Review in the background",
        "reviews",
        true,
        "auto_review.background",
        "Start review sessions automatically per worker.",
        "Off: only Review now starts a session."
    ),
    counted!(
        "Time limit per pass",
        "reviews",
        true,
        "auto_review.session_minutes",
        "(min)",
        "Stop a review pass after this long.",
        "A review still running is stopped and its lock comes off."
    ),
    counted!(
        "Open for questions",
        "reviews",
        true,
        "auto_review.stay_open_minutes",
        "(min)",
        "Keep review session open after a pass.",
        "0: closes at once."
    ),
    switch!(
        "Private review",
        "mine",
        false,
        "auto_review.mine.on",
        "Privately review each new PR and push of yours.",
        "Auto review off stops these too."
    ),
    switch!(
        "Auto-fix",
        "mine",
        false,
        "auto_fix.on",
        "Send findings, comments and failing checks to fix.",
        "Goes to the PR's session to fix automatically. Each PR's own switch must be on too."
    ),
    switch!(
        "Auto-push",
        "mine",
        false,
        "auto_push.on",
        "Push fixes once review has checked them.",
        "Each PR's own switch must be on too."
    ),
    switch!(
        "Auto-rebase",
        "mine",
        false,
        "auto_rebase.on",
        "Rebase and push PRs that fall behind main.",
        ""
    ),
    switch!(
        "Auto-merge",
        "mine",
        false,
        "auto_merge.on",
        "Merge approved PRs with green checks automatically.",
        "Merges only into main, when approved, checks are green and nothing is open."
    ),
    one!(
        "Merge my PRs with",
        "mine",
        false,
        "auto_merge.method",
        Kind::Pick(METHODS),
        "GitHub merge method for Auto-merge.",
        "Squash makes one commit; Merge commit and Rebase keep commits. The repo must allow it. Does nothing while Auto-merge is off."
    ),
    one!(
        "My PRs workers",
        "mine",
        true,
        "auto_review.at_once.mine",
        Kind::Number,
        "Private reviews of your PRs side by side.",
        "1 to 8 workers, in a queue of their own."
    ),
    switch!(
        "Ask for reviewers",
        "mine",
        true,
        "tickets.ask_reviewers",
        "Ask reviewers for PRs a session of PR Watch built.",
        "Asks the repo's group once, else the default group, else one recent reviewer. For a PR you made by hand, ask on its card."
    ),
    switch!(
        "Post every reply",
        "mine",
        true,
        "post_every_reply.on",
        "Post a reply that changes no code at once.",
        "Off: such a reply waits for your Post."
    ),
    switch!(
        "Ask again after fixes",
        "mine",
        true,
        "ask_again.on",
        "Re-request review once fixes are pushed.",
        "Asks a teammate again once a push ends their approval or change request and their comments are answered."
    ),
    switch!(
        "Solve conflicts by itself",
        "mine",
        true,
        "solve_conflicts.on",
        "Start a session for a PR in conflict with main.",
        "It solves the conflict and PR Watch pushes. Off: a conflict waits for your Solve."
    ),
    jira_only(switch!(
        "Plan by itself",
        "tickets",
        false,
        "tickets.auto_plan",
        "Start a planning session for To Do tickets.",
        "To Do and In Progress tickets of active sprints that nobody is on and nothing outside their story blocks."
    )),
    jira_only(switch!(
        "Build by itself",
        "tickets",
        false,
        "tickets.auto_build",
        "Build ready plans with tests and a PR.",
        "Adds a test per criterion and opens a PR."
    )),
    jira_only(switch!(
        "Fully automatic",
        "tickets",
        false,
        "tickets.auto_full",
        "Auto-fix, auto-push and auto-move started tickets.",
        "Started tickets' PRs get Auto-fix and Auto-push; their Jira moves ask nothing."
    )),
    Setting {
        name: "Jira moves",
        section: "tickets",
        advanced: false,
        fold: "Jira moves",
        group: "",
        jira: true,
        help: "Target status and automation per ticket step.",
        more: "With Fully automatic on, every move is made by itself.",
        parts: jira_moves!("start" "Start", "pr" "PR opened", "merge" "Merged", "story" "Story done", "hand" "A part by hand is left"; part("A part by hand is left · a subtask", "tickets.jira_moves.hand.subtask", Kind::Pick(SUBTASK_HAND)), part("", "tools.statuses", Kind::Tool("statuses"))),
    },
    jira_only(one!(
        "Open groups up to",
        "tickets",
        false,
        "tickets.open_up_to",
        Kind::Status(""),
        "Expand active sprint groups up to this status.",
        "In the board's order. Groups after this start folded."
    )),
    jira_only(switch!(
        "Finish in Jira",
        "tickets",
        true,
        "tickets.finish_in_jira",
        "Keep the story's status comment true, with its QA note.",
        "Starts with the first PR. With a teammate's subtask in the story, also decides whether your merged subtask takes the story's move, waits or stays."
    )),
    one!(
        "Testing statuses",
        "tickets",
        true,
        "tickets.testing_statuses",
        Kind::Text,
        "Extra Jira statuses that stay on My tickets.",
        "Statuses with \"test\" or \"QA\" count automatically. Split extra names by commas."
    ),
    one!(
        "Sessions at once",
        "tickets",
        true,
        "tickets.at_once",
        Kind::Number,
        "Planning and building sessions side by side.",
        "1 to 4. Only Plan by itself waits for it; a ticket you start does not."
    ),
    counted!(
        "Remind after",
        "tickets",
        true,
        "tickets.remind_hours",
        "(h)",
        "Notify again when a ticket waits for you.",
        "Applies to waiting states like Plan ready or Asks you. 1 to 168 hours."
    ),
    one!(
        "Start in my session",
        "tickets",
        true,
        "tools.mine",
        Kind::Tool("mine"),
        "Skill used by Start in my session.",
        "Pick a skill like ticket-workflow. Opens your own session and PR Watch keeps off the ticket. Saved at once."
    ),
    one!(
        "Tickets folder",
        "tickets",
        true,
        "tickets_dir",
        Kind::Text,
        "Folder for ticket notes and review records.",
        ""
    ),
    one!(
        "Repos",
        "repos",
        false,
        "repos",
        Kind::Repos,
        "Watched repos and their automatic review switches.",
        "Expand Details for short name, host, local folder and Auto-rebase check."
    ),
    folded(
        one!(
            "Reference repos",
            "repos",
            false,
            "tools.refs",
            Kind::Tool("refs"),
            "Repos, folders or Confluence pages for review context.",
            "Git repos are read at latest main and never changed. Confluence uses your Jira login."
        ),
        "Reference repos",
    ),
    one!(
        "Rules",
        "repos",
        false,
        "rules",
        Kind::Rules,
        "Override review level and switches per repo or author.",
        "Higher wins everywhere. Reviews settings are the lowest fallback."
    ),
    folded(
        one!(
            "Effective settings",
            "repos",
            false,
            "tools.effective",
            Kind::Tool("effective"),
            "Final rule outcome for every repo and author.",
            "Hover or focus a cell to see the winning rule. Updates before you save."
        ),
        "Effective settings",
    ),
    one!(
        "Groups",
        "repos",
        false,
        "groups",
        Kind::Groups,
        "Named lists of GitHub logins for rules and reviewers.",
        "Use in rules as author, or with Ask for reviewers."
    ),
    one!(
        "Team presets",
        "repos",
        false,
        "tools.presets",
        Kind::Tool("presets"),
        "Reusable sets of repos, hours and rules.",
        "Use saves at once and never removes a repo. Undo last save puts it back."
    ),
    one!(
        "Sessions run on",
        "claude",
        false,
        "sessions.cli",
        Kind::Pick(Cli::CHOICES),
        "Default AI CLI for new sessions.",
        "A running session keeps the CLI it started on."
    ),
    switch!(
        "When usage runs out, go on with the other provider",
        "claude",
        false,
        "sessions.usage_fallback",
        "Switch to the other signed-in provider on limit.",
        "Starts or continues sessions on the other signed-in provider when usage runs out."
    ),
    switch!(
        "Use Google AI credits when quota runs out",
        "claude",
        false,
        "sessions.agy_use_credits",
        "Let Antigravity spend Google AI credits after quota ends.",
        "Off by default so credits are never spent by surprise."
    ),
    one!(
        "Provider rules",
        "claude",
        false,
        "sessions.provider_rules",
        Kind::ProviderRules,
        "",
        ""
    ),
    one!(
        "Your instructions",
        "claude",
        false,
        "tools.instructions",
        Kind::Tool("instructions"),
        "Extra files, skills and texts for ticket sessions.",
        "Repo instructions win over Every repo. Saved at once."
    ),
    model_row!("full", "Full review of others' PRs", MODEL_HELP, MODEL_MORE),
    model_row!("recheck", "Recheck of others' PRs"),
    model_row!("mine_first", "Your first private review"),
    model_row!("mine_recheck", "Your private recheck"),
    model_row!("description", "Description-only pass"),
    model_row!("conflict", "Conflict pass"),
    model_row!("checks", "Failing-check pass"),
    model_row!("channel", "Answering your session"),
    model_row!("planning", "Planning a ticket"),
    model_row!("building", "Building a ticket"),
    model_row!("local", "Local work on a ticket"),
    model_row!("chat", "Chat (default for new chats)"),
    model_row!("fix", "Fix"),
    folded(
        one!(
            "Review skills",
            "claude",
            false,
            "tools.review_skills",
            Kind::Tool("review_skills"),
            "Skills PR Watch uses to review, fix and rebase.",
            "Your edits stay and updates merge them. Keep on while PR Watch reviews, fixes or builds for you."
        ),
        "Skills & hooks",
    ),
    folded(
        one!(
            "Ticket-workflow skill",
            "claude",
            false,
            "tools.ticket_workflow",
            Kind::Tool("ticket_workflow"),
            "Run tickets from plan to merge in your session.",
            "Installs prw-ticket-workflow. Your own ticket-workflow skill holds team rules and is never overwritten."
        ),
        "Skills & hooks",
    ),
    folded(
        one!(
            "Show waiting PRs when you start Claude",
            "claude",
            false,
            "tools.waiting_prs",
            Kind::Tool("waiting_prs"),
            "Show waiting PRs when opening Claude in a repo.",
            "On adds one hook to ~/.claude/settings.json after a backup; off removes it."
        ),
        "Skills & hooks",
    ),
    folded(
        one!(
            "Permission rules",
            "claude",
            false,
            "tools.permission_rules",
            Kind::Tool("permission_rules"),
            "Let Claude Code run pr-watch commands without asking.",
            "Add them for me writes permissions.allow in ~/.claude/settings.json after a backup."
        ),
        "Skills & hooks",
    ),
    switch!(
        "Read my plan's usage",
        "usage",
        false,
        "usage.read",
        "Read /usage numbers from your local Claude login.",
        "Read only; nothing is sent anywhere else. Turning on with no limit picks both stops at 90 %."
    ),
    Setting {
        name: "Your plan's usage",
        section: "usage",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "",
        more: "",
        parts: &[part("", "tools.usage_numbers", Kind::Tool("usage_numbers"))],
    },
    Setting {
        name: "PR Watch may use",
        section: "usage",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "PR Watch's share of your plan budget.",
        more: "The week's share starts small and is whole about a day before reset.",
        parts: &[
            gated(part("5-hour window", "usage.window", Kind::Pick(SHARES)), "usage.read"),
            gated(part("Week", "usage.week", Kind::Pick(SHARES)), "usage.read"),
        ],
    },
    Setting {
        name: "Stop PR Watch when I'm at",
        section: "usage",
        advanced: false,
        fold: "",
        group: "",
        jira: false,
        help: "Pause PR Watch when total usage hits limit.",
        more: "Counts everything: your sessions, web and phone. A pass starts only if it fits under each.",
        parts: &[
            gated(part("5-hour window", "usage.stop_window", Kind::Pick(STOPS)), "usage.read"),
            gated(part("Week", "usage.stop_week", Kind::Pick(STOPS)), "usage.read"),
        ],
    },
    Setting {
        name: "Resume and its gap",
        section: "usage",
        advanced: true,
        fold: "",
        group: "",
        jira: false,
        help: "Resume once usage drops under the budget line.",
        more: "Passes stop at the week's budget line and resume once use is the gap (% of week) under it.",
        parts: &[
            part("Resume", "usage.resume", Kind::Switch),
            gated(part("Gap", "usage.gap", Kind::Number), "usage.resume"),
        ],
    },
    one!(
        "Open on your phone",
        "phone",
        false,
        "tools.phone",
        Kind::Tool("phone"),
        "View and act on PRs from your phone.",
        "Same Wi-Fi only, plain http, saved at once. Use at home, not on public Wi-Fi."
    ),
];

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
                | Kind::Model
                | Kind::Effort
                | Kind::Executor
                | Kind::ProviderRules
        )
    }

    pub fn in_window(self) -> bool {
        !matches!(self, Kind::Look | Kind::Action(_))
    }
}

pub fn editable(key: &str) -> Option<&'static Part> {
    SETTINGS
        .iter()
        .flat_map(|setting| setting.parts)
        .find(|part| part.key == key && part.kind.is_plain())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelKindRow {
    pub kind: &'static str,
    pub label: &'static str,
}

pub fn model_kind_rows(plus: bool) -> Vec<ModelKindRow> {
    SETTINGS
        .iter()
        .filter(|setting| setting.fold == "Model per kind" && (plus || !setting.is_plus()))
        .filter_map(|setting| {
            let kind = setting
                .parts
                .first()?
                .key
                .strip_prefix("auto_review.models.")?
                .strip_suffix(".model")?;
            Some(ModelKindRow {
                kind,
                label: setting.name,
            })
        })
        .collect()
}
