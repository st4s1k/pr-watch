//! One word table per session kind. From it come the permission rules, the guard's words and the "Your words" block
//! of the first prompt, so the three cannot drift apart. A kind's table is never empty.

/// One word of `prw` a session may run: its name, the forms after it (`""`: it runs bare) and what it says.
pub struct Word {
    pub name: &'static str,
    pub forms: &'static [&'static str],
    pub says: &'static str,
}

const fn word(name: &'static str, forms: &'static [&'static str], says: &'static str) -> Word {
    Word { name, forms, says }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Review,
    Fix,
    Conflict,
    Check,
    Plan,
    Build,
    Chat,
}

/// What one kind of session may. A deliberate difference between kinds is a field here, with its reason.
pub struct Spec {
    pub name: &'static str,
    pub words: &'static [Word],
    /// The skills its first prompt names: all allowed.
    pub skills: &'static [&'static str],
    /// git commands that change its folder, besides the reads every kind has (PR Watch commits and pushes).
    pub git_writes: &'static [&'static str],
    /// The `gh` reads it may do, as `<noun> <verb>`; `api` is a GET only.
    pub gh: &'static [&'static str],
    /// May run the repo's own build and test commands (a review only reads).
    pub builds: bool,
    /// The public sites it may fetch pages from (`WebFetch`), by domain; any other page is refused.
    pub web: &'static [&'static str],
    /// A later job reopens the PR's ended session of this kind. A review pass does not: each pass is new work on a
    /// new head, so it needs the whole first prompt, which a resumed chat never hears again.
    pub resumes: bool,
}

/// The OpenAPI spec pages: a review quotes the rule it cites from them.
const SPEC_SITES: [&str; 2] = ["swagger.io", "spec.openapis.org"];

const REPORT: Word = word(
    "report",
    &[""],
    "tell the maintainer about a problem you cannot solve",
);
const LIBFILE: Word = word("libfile", &[""], "read a file of a pinned library");
const READ_REFS: Word = word(
    "read",
    &["refs"],
    "read the reference repos at their latest main",
);
const STEP: Word = word("step", &[""], "say which step of the ticket you are on");
const ASK: Word = word(
    "ask",
    &[""],
    "ask the maintainer a question on PR Watch's page",
);
const UNASK: Word = word("unask", &[""], "take a question back");
const TICKET_NEEDED: Word = word("ticket-needed", &[""], "ask for a ticket");
const TICKET_NEEDED_DONE: Word = word(
    "ticket-needed-done",
    &[""],
    "take back your own ask for a ticket (`<KEY> <id> --why \"<line>\"`)",
);
const QUESTION: Word = word(
    "question",
    &[""],
    "list the questions waiting for an answer",
);
const DECIDED: Word = word("decided", &[""], "record a choice the rules settled");
const CHANGE: Word = word("change", &[""], "hand a change to the PR's fix session");
const CONFIG: Word = word("config", &[""], "read one value of the settings: `<key>`");
const WRITING: Word = word(
    "writing",
    &["check"],
    "check a text against the writing rules: the sentences over 25 words and the reading grade",
);
const NOW: Word = word("now", &[""], "set the line the card shows");
const OWN: Word = word(
    "own",
    &[""],
    "hand back a ticket with nothing to code as your own task: `<KEY> \"<why>\"`, last, after plan.md and `prw now`; it ends this session",
);
const OPEN: Word = word("open", &[""], "list the open items of the PR");
const WAITING: Word = word(
    "waiting",
    &[""],
    "say what the PR still has to post or push: `<repo> <pr>`",
);
const WAIT: Word = word("wait", &[""], "wait for something");
const UNWAIT: Word = word("unwait", &[""], "stop waiting");
const CHAT_SAY: Word = word(
    "chat",
    &[""],
    "show a message in the chat: `<id> say|ask|changed|working \"<text>\"`",
);
/// A ticket read, never written: a write is a word of the kinds that may make one (JIRA).
const JIRA_READS: Word = word(
    "jira",
    &[
        "fetch",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    "read a ticket",
);
const JIRA: Word = word(
    "jira",
    &[
        "comment",
        "qa",
        "transition",
        "fetch",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    "comment on your ticket, move it, or read any ticket",
);

const REVIEW: Spec = Spec {
    name: "review",
    words: &[
        WAITING,
        REPORT,
        LIBFILE,
        CONFIG,
        WRITING,
        JIRA_READS,
        word(
            "read",
            &["refs", "code", "pr", "prs", "log"],
            "read the reference repos, the code, the PRs and their history",
        ),
        word(
            "review",
            &[
                "claim",
                "start-pass",
                "heartbeat",
                "ask",
                "answer",
                "searched",
                "limit",
                "threads",
                "resolve",
                "hide",
                "post",
                "tidy",
                "end-pass",
                "release",
                "status",
                "self-start",
                "self-end",
                "settle",
                "conflict-start",
                "conflict-end",
                "checks-start",
                "checks-end",
            ],
            "claim and lock the PR, post the findings, end the pass; on your own PR the private review; the short passes' two words",
        ),
    ],
    skills: &["pr-review", "check-reference", "jira-ticket", "writing-std"],
    git_writes: &[],
    gh: &[
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "run view",
        "run list",
        "repo view",
        "api",
    ],
    builds: false,
    web: &SPEC_SITES,
    resumes: false,
};

const FIX: Spec = Spec {
    name: "fix",
    words: &[
        word("ack", &[""], "mark a finding as read"),
        word(
            "not-mine",
            &[""],
            "say a finding or a comment is not for this PR",
        ),
        OPEN,
        WAITING,
        word("reply", &[""], "answer a finding or a teammate's comment"),
        word("comment", &[""], "give your word on a teammate's comment"),
        CHANGE,
        word("change-done", &[""], "say a requested change is made"),
        word(
            "fixes-staged",
            &[""],
            "say your fixes are staged, for PR Watch to push",
        ),
        word("claim", &[""], "take a finding"),
        word("unclaim", &[""], "give a finding back"),
        word("post-replies", &[""], "post the replies you wrote"),
        word("threads", &[""], "list the PR's threads with their ids"),
        word("resolve", &[""], "resolve a thread you fixed"),
        word("net-failed", &[""], "say a step failed on the network"),
        word("unask", &[""], "take a question back"),
        NOW,
        word("ticket-needed", &[""], "ask for a ticket"),
        word("ticket-needed-done", &[""], "say the ticket was made"),
        WAIT,
        UNWAIT,
        STEP,
        CONFIG,
        WRITING,
        JIRA_READS,
        QUESTION,
        DECIDED,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "pr-fix",
        "tests",
        "diagnose",
        "check-reference",
        "jira-ticket",
        "code-style-rules",
        "prw-verify-changes",
        "verify-changes",
        "writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index"],
    gh: &[
        "pr edit",
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "run view",
        "run list",
        "api",
    ],
    builds: true,
    web: &[],
    resumes: true,
};

const CONFLICT: Spec = Spec {
    name: "conflict",
    words: &[
        word(
            "conflicts-solved",
            &[""],
            "say every conflict is solved and staged",
        ),
        word(
            "conflicts-call",
            &[""],
            "ask the maintainer to decide a conflict",
        ),
        NOW,
        WRITING,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &["pr-conflict", "writing-std"],
    git_writes: &["add", "rm", "mv", "update-index"],
    gh: &["pr view", "pr diff"],
    builds: true,
    web: &[],
    resumes: true,
};

const CHECK: Spec = Spec {
    name: "check",
    words: &[
        word(
            "check-staged",
            &[""],
            "say your fix is staged, for PR Watch to push",
        ),
        word(
            "check-call",
            &[""],
            "ask the maintainer to decide a failing check",
        ),
        NOW,
        WRITING,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "pr-check",
        "tests",
        "diagnose",
        "prw-verify-changes",
        "verify-changes",
        "writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index"],
    gh: &["pr view", "pr checks", "run view", "run list", "api"],
    builds: true,
    web: &[],
    resumes: true,
};

const PLAN: Spec = Spec {
    name: "plan",
    words: &[
        STEP,
        ASK,
        UNASK,
        TICKET_NEEDED,
        TICKET_NEEDED_DONE,
        QUESTION,
        DECIDED,
        NOW,
        OWN,
        CHAT_SAY,
        CONFIG,
        WRITING,
        word("repo", &[""], "name the one repo the ticket belongs to"),
        JIRA,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "pr-implement",
        "tests",
        "jira-ticket",
        "check-reference",
        "ticket-workflow",
        "prw-ticket-workflow",
        "writing-std",
    ],
    git_writes: &[],
    gh: &["pr view", "pr list", "issue view", "api"],
    builds: false,
    web: &[],
    resumes: true,
};

const BUILD: Spec = Spec {
    name: "build",
    words: &[
        STEP,
        ASK,
        UNASK,
        TICKET_NEEDED,
        TICKET_NEEDED_DONE,
        QUESTION,
        DECIDED,
        word("repo", &[""], "name the one repo the ticket belongs to"),
        CHANGE,
        word(
            "pr-staged",
            &[""],
            "say your change is staged for the ticket's first PR: `<KEY> --title \"<title>\" --message-file <file> --body-file <file>`; PR Watch branches, commits, pushes and opens it",
        ),
        word(
            "fixes-staged",
            &[""],
            "say your change is staged, for PR Watch to push",
        ),
        JIRA,
        NOW,
        OWN,
        CHAT_SAY,
        OPEN,
        WAITING,
        WAIT,
        UNWAIT,
        CONFIG,
        WRITING,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "pr-implement",
        "pr-fix",
        "tests",
        "diagnose",
        "jira-ticket",
        "check-reference",
        "ticket-workflow",
        "prw-ticket-workflow",
        "code-style-rules",
        "prw-verify-changes",
        "verify-changes",
        "writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index"],
    gh: &[
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "run view",
        "run list",
        "issue view",
        "api",
    ],
    builds: true,
    web: &[],
    resumes: true,
};

const CHAT: Spec = Spec {
    name: "chat",
    words: &[
        WAITING,
        CHAT_SAY,
        word(
            "sessions",
            &[""],
            "your card's sessions: `<id> list`, `<id> read <who> [--last <n>]`, `<id> tell <who> \"<text>\"`",
        ),
        word(
            "ticket-draft",
            &[""],
            "keep the draft of a ticket: `<id> set|body|edit|needs|like|show`",
        ),
        CONFIG,
        WRITING,
        JIRA_READS,
        word(
            "read",
            &["list", "/api/", "refs", "code", "log", "board", "prs", "pr", "ticket"],
            "read the app's pages (`list` names them), GitHub, Jira, the code and the reference repos",
        ),
        LIBFILE,
    ],
    skills: &[
        "write-ticket",
        "ticket-briefing",
        "check-reference",
        "jira-ticket",
        "writing-std",
    ],
    git_writes: &[],
    gh: &[
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "issue view",
        "run view",
        "run list",
        "api",
    ],
    builds: false,
    web: &[],
    resumes: true,
};

const ALL: [(Kind, &Spec); 7] = [
    (Kind::Review, &REVIEW),
    (Kind::Fix, &FIX),
    (Kind::Conflict, &CONFLICT),
    (Kind::Check, &CHECK),
    (Kind::Plan, &PLAN),
    (Kind::Build, &BUILD),
    (Kind::Chat, &CHAT),
];

impl Kind {
    /// Plan and build work on a ticket: they write its folder and read the skills the first prompt names.
    pub fn on_ticket(self) -> bool {
        matches!(self, Kind::Plan | Kind::Build)
    }

    pub fn parse(name: &str) -> Option<Kind> {
        ALL.iter()
            .find(|(_, spec)| spec.name == name)
            .map(|(kind, _)| *kind)
    }

    /// Whether the kind's table has the `prw` word `name`.
    pub fn has_word(self, name: &str) -> bool {
        self.spec().words.iter().any(|word| word.name == name)
    }

    pub fn spec(self) -> &'static Spec {
        ALL.iter()
            .find(|(kind, _)| *kind == self)
            .map(|(_, spec)| *spec)
            .expect("every kind has a table")
    }

    pub fn names() -> String {
        ALL.map(|(_, spec)| spec.name).join(", ")
    }
}

/// What a word says it does, from the first kind whose table has it: for `prw <word> --help`.
pub fn says(word: &str) -> Option<&'static str> {
    ALL.iter()
        .flat_map(|(_, spec)| spec.words)
        .find(|one| one.name == word)
        .map(|one| one.says)
}
