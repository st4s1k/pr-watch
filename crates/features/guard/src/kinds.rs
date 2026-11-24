//! One word table per session kind. From it come the permission rules, the guard's words and the "Your words" block
//! of the first prompt, so the three cannot drift apart. A kind's table is never empty.

use prw_core::action::Word;
use prw_core::session::Kind;

/// One word of `prw` a session may run: its name, the forms after it (`""`: it runs bare) and what it says.
pub struct Allowed {
    pub name: Word,
    pub forms: &'static [&'static str],
    pub says: &'static str,
}

impl Allowed {
    /// Each way to run the word: `prw read pr`, or `prw ack` where it runs bare.
    pub fn commands(&self) -> Vec<String> {
        self.forms
            .iter()
            .map(|form| match *form {
                "" => format!("prw {}", self.name),
                form => format!("prw {} {form}", self.name),
            })
            .collect()
    }
}

const fn word(name: Word, forms: &'static [&'static str], says: &'static str) -> Allowed {
    Allowed { name, forms, says }
}

/// What one kind of session may. A deliberate difference between kinds is a field here, with its reason.
pub struct Spec {
    pub words: &'static [Allowed],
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
    /// Old words of the kind that `prw` itself answers with the one line naming the new word, and does nothing. They
    /// pass the guard and are not in the list, so a session started before the change still hears that line.
    pub retired: &'static [Word],
}

impl Spec {
    /// Is this an old word of the kind, one that `prw` answers itself?
    pub fn is_retired(&self, name: Word) -> bool {
        self.retired.contains(&name)
    }

    /// Does the kind's `name` word take `form`?
    pub fn has_form(&self, name: Word, form: &str) -> bool {
        self.words
            .iter()
            .any(|word| word.name == name && word.forms.contains(&form))
    }
}

/// The OpenAPI spec pages: a review quotes the rule it cites from them.
const SPEC_SITES: [&str; 2] = ["swagger.io", "spec.openapis.org"];

const REPORT: Allowed = word(
    Word::Report,
    &[""],
    "tell the maintainer about a problem you cannot solve",
);
const LIBFILE: Allowed = word(Word::Libfile, &[""], "read a file of a pinned library");
const READ_REFS: Allowed = word(
    Word::Read,
    &["refs"],
    "read the reference repos at their latest main",
);
const STEP: Allowed = word(Word::Step, &[""], "say which step of the ticket you are on");
const ASK: Allowed = word(
    Word::Ask,
    &[""],
    "ask the maintainer a question on PR Watch's page",
);
const UNASK: Allowed = word(Word::Unask, &[""], "take a question back");
const TICKET_NEEDED: Allowed = word(Word::TicketNeeded, &[""], "ask for a ticket");
const TICKET_NEEDED_DONE: Allowed = word(
    Word::TicketNeededDone,
    &[""],
    "take back your own ask for a ticket (`<KEY> <id> --why \"<line>\"`)",
);
const QUESTION: Allowed = word(
    Word::Question,
    &[""],
    "list the questions waiting for an answer",
);
const DECIDED: Allowed = word(Word::Decided, &[""], "record a choice the rules settled");
const CHANGE: Allowed = word(Word::Change, &[""], "hand a change to the PR's fix session");
const CONFIG: Allowed = word(
    Word::Config,
    &[""],
    "read one value of the settings: `<key>`",
);
const WRITING: Allowed = word(
    Word::Writing,
    &["check"],
    "check a text against the writing rules: the sentences over 25 words and the reading grade",
);
const WAIT_BUILD: Allowed = word(
    Word::WaitBuild,
    &[""],
    "wait until no other session's build is running",
);
const NOW: Allowed = word(Word::Now, &[""], "set the line the card shows");
const YIELD: Allowed = word(
    Word::Yield,
    &[""],
    "hand back a ticket with nothing to code as your own task, with `prw yield`: `<KEY> \"<why>\"`, last, after plan.md and `prw now`; it ends this session",
);
const OPEN: Allowed = word(Word::Open, &[""], "list the open items of the PR");
const WAITING: Allowed = word(
    Word::Waiting,
    &[""],
    "say what the PR still has to post or push: `<repo> <pr>`",
);
const WAIT: Allowed = word(Word::Wait, &[""], "wait for something");
const UNWAIT: Allowed = word(Word::Unwait, &[""], "stop waiting");
const CHAT_SAY: Allowed = word(
    Word::Chat,
    &[""],
    "show a message in the chat: `<id> say|ask|changed|working \"<text>\"`",
);
/// A ticket read, never written: a write is a word of the kinds that may make one (JIRA, JIRA_CHAT).
const JIRA_READS: Allowed = word(
    Word::Jira,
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
/// A Ticket chat's words: the reads, and on its user's ask its ticket's move and its story's status comment.
const JIRA_CHAT: Allowed = word(
    Word::Jira,
    &[
        "transition",
        "line",
        "row",
        "qa",
        "fetch",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    "read a ticket; on your user's ask only, move your ticket or change a line, a row or the For QA part of its story's status comment",
);
const JIRA: Allowed = word(
    Word::Jira,
    &[
        "comment",
        "qa",
        "row",
        "line",
        "transition",
        "fetch",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    "comment on your ticket, change or remove a line of its status comment, move it, or read any ticket",
);

const REVIEW: Spec = Spec {
    words: &[
        WAITING,
        REPORT,
        LIBFILE,
        CONFIG,
        WRITING,
        JIRA_READS,
        word(
            Word::Read,
            &["refs", "code", "pr", "prs", "log", "job"],
            "read the reference repos, the code, the PRs and their history, and save a CI job's log",
        ),
        word(
            Word::Review,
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
    skills: &[
        "prw-pr-review",
        "prw-check-reference",
        "prw-jira-ticket",
        "code-style-rules",
        "prw-writing-std",
    ],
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
    retired: &[],
};

const FIX: Spec = Spec {
    words: &[
        word(Word::Ack, &[""], "mark a finding as read"),
        word(
            Word::Settled,
            &[""],
            "close an item: `<repo> <pr> <id> fixed|no-code|no-change|not-mine \"<why>\"` [--reply <text>] [--folder <path> | --diff <file>]",
        ),
        word(
            Word::YourCall,
            &[""],
            "hand a teammate's comment to your user: `<repo> <pr> <id> \"<why>\"`",
        ),
        OPEN,
        WAITING,
        word(
            Word::Reply,
            &[""],
            "draft the reply to a teammate's comment, or take it back with --drop",
        ),
        word(
            Word::PrEdit,
            &[""],
            "ask PR Watch to edit your PR: `<repo#number> --title <text>` or `--body-file <file>`, never `--base`",
        ),
        CHANGE,
        word(
            Word::FixesStaged,
            &[""],
            "say your fixes are staged, for PR Watch to push",
        ),
        word(Word::Claim, &[""], "take a finding"),
        word(Word::Unclaim, &[""], "give a finding back"),
        word(Word::PostReplies, &[""], "post the replies you wrote"),
        word(Word::Threads, &[""], "list the PR's threads with their ids"),
        word(Word::Resolve, &[""], "resolve a thread you fixed"),
        word(Word::NetFailed, &[""], "say a step failed on the network"),
        word(Word::Unask, &[""], "take a question back"),
        NOW,
        word(Word::TicketNeeded, &[""], "ask for a ticket"),
        word(Word::TicketNeededDone, &[""], "say the ticket was made"),
        WAIT,
        UNWAIT,
        STEP,
        CONFIG,
        WRITING,
        WAIT_BUILD,
        JIRA_READS,
        QUESTION,
        DECIDED,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "prw-pr-fix",
        "prw-tests",
        "prw-diagnose",
        "prw-check-reference",
        "prw-jira-ticket",
        "code-style-rules",
        "prw-verify-changes",
        "prw-writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
    gh: &[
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
    retired: &[Word::Comment, Word::ChangeDone, Word::NotMine],
};

const CONFLICT: Spec = Spec {
    words: &[
        word(
            Word::ConflictsSolved,
            &[""],
            "say every conflict is solved and staged",
        ),
        word(
            Word::ConflictsCall,
            &[""],
            "ask the maintainer to decide a conflict",
        ),
        NOW,
        WRITING,
        WAIT_BUILD,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &["prw-pr-conflict", "prw-writing-std"],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
    gh: &["pr view", "pr diff"],
    builds: true,
    web: &[],
    resumes: true,
    retired: &[],
};

const CHECK: Spec = Spec {
    words: &[
        word(
            Word::CheckStaged,
            &[""],
            "say your fix is staged, for PR Watch to push",
        ),
        word(
            Word::CheckCall,
            &[""],
            "ask the maintainer to decide a failing check",
        ),
        NOW,
        WRITING,
        WAIT_BUILD,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "prw-pr-check",
        "prw-tests",
        "prw-diagnose",
        "prw-verify-changes",
        "prw-writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
    gh: &["pr view", "pr checks", "run view", "run list", "api"],
    builds: true,
    web: &[],
    resumes: true,
    retired: &[],
};

const PLAN: Spec = Spec {
    words: &[
        STEP,
        ASK,
        UNASK,
        TICKET_NEEDED,
        TICKET_NEEDED_DONE,
        QUESTION,
        DECIDED,
        NOW,
        YIELD,
        CHAT_SAY,
        CONFIG,
        WRITING,
        word(Word::Repo, &[""], "name the one repo the ticket belongs to"),
        JIRA,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "prw-pr-implement",
        "prw-tests",
        "prw-jira-ticket",
        "prw-check-reference",
        "prw-ticket-workflow",
        "prw-writing-std",
    ],
    git_writes: &[],
    gh: &[
        "pr view",
        "pr diff",
        "pr list",
        "issue view",
        "run list",
        "search code",
        "api",
    ],
    builds: false,
    web: &[],
    resumes: true,
    retired: &[],
};

const BUILD: Spec = Spec {
    words: &[
        STEP,
        ASK,
        UNASK,
        TICKET_NEEDED,
        TICKET_NEEDED_DONE,
        QUESTION,
        DECIDED,
        word(Word::Repo, &[""], "name the one repo the ticket belongs to"),
        CHANGE,
        word(
            Word::PrStaged,
            &[""],
            "say your change is staged for the ticket's first PR: `<KEY> --title \"<title>\" --message-file <file> --body-file <file>`; PR Watch branches, commits, pushes and opens it",
        ),
        word(
            Word::FixesStaged,
            &[""],
            "say your change is staged, for PR Watch to push",
        ),
        word(
            Word::PrEdit,
            &[""],
            "ask PR Watch to edit your PR: `<repo#number> --title <text>`, `--body-file <file>` or `--base <branch>`",
        ),
        JIRA,
        NOW,
        YIELD,
        CHAT_SAY,
        OPEN,
        WAITING,
        WAIT,
        UNWAIT,
        CONFIG,
        WRITING,
        WAIT_BUILD,
        REPORT,
        LIBFILE,
        READ_REFS,
    ],
    skills: &[
        "prw-pr-implement",
        "prw-pr-fix",
        "prw-tests",
        "prw-diagnose",
        "prw-jira-ticket",
        "prw-check-reference",
        "prw-ticket-workflow",
        "code-style-rules",
        "prw-verify-changes",
        "prw-writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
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
    retired: &[],
};

const CHAT: Spec = Spec {
    words: &[
        WAITING,
        CHAT_SAY,
        word(
            Word::Sessions,
            &[""],
            "your card's sessions: `<id> list`, `<id> read <who> [--last <n>]`, `<id> tell <who> \"<text>\"`",
        ),
        word(
            Word::TicketDraft,
            &[""],
            "keep the draft of a ticket: `<id> set|body|edit|needs|like|show`",
        ),
        word(
            Word::TicketReopen,
            &[""],
            "reopen the ticket in Jira, on your user's ask only",
        ),
        word(
            Word::TicketStart,
            &[""],
            "start the fix session of the ticket, on your user's ask only",
        ),
        CONFIG,
        WRITING,
        JIRA_CHAT,
        word(
            Word::Read,
            &["list", "/api/", "refs", "code", "log", "board", "prs", "pr", "ticket"],
            "read the app's pages (`list` names them), GitHub, Jira, the code and the reference repos",
        ),
        LIBFILE,
    ],
    skills: &[
        "prw-write-ticket",
        "ticket-briefing",
        "ticket-workflow",
        "prw-check-reference",
        "prw-jira-ticket",
        "prw-writing-std",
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
    retired: &[],
};

/// The judge PR Watch wakes for one stuck session or key: it reads the watch log and calls one move. The app makes
/// the move, so the judge gets no change of anything else.
const WATCH: Spec = Spec {
    words: &[word(
        Word::Watch,
        &[
            "log",
            "note",
            "tell",
            "close",
            "resume",
            "unblock",
            "give-up-rebase",
            "review",
            "your-call",
        ],
        "read the stuck session's or key's watch log, then ask for one move: `log <session or key>`, `note|tell|close|resume <session> [\"<text>\"]`, or for a key `note|your-call <key> \"<why>\"`, `unblock|give-up-rebase|review <key>`",
    )],
    skills: &["prw-session-watch"],
    git_writes: &[],
    gh: &[],
    builds: false,
    web: &[],
    resumes: false,
    retired: &[],
};

/// Your own session: no guard runs in it, so its table allows nothing.
const YOURS: Spec = Spec {
    words: &[],
    skills: &[],
    git_writes: &[],
    gh: &[],
    builds: false,
    web: &[],
    resumes: true,
    retired: &[],
};

/// What the kind may: every kind has a table, so a new kind does not compile until it has one.
pub fn spec(kind: Kind) -> &'static Spec {
    match kind {
        Kind::Review => &REVIEW,
        Kind::Fix => &FIX,
        Kind::Conflict => &CONFLICT,
        Kind::Check => &CHECK,
        Kind::Plan => &PLAN,
        Kind::Build => &BUILD,
        Kind::Chat => &CHAT,
        Kind::Watch => &WATCH,
        Kind::Mine => &YOURS,
    }
}

/// The kinds the guard watches: all but your own.
pub fn guarded() -> impl Iterator<Item = Kind> {
    Kind::ALL.into_iter().filter(|kind| *kind != Kind::Mine)
}

/// The guarded kind named `word`; None: no such kind, or your own session.
pub fn parse(word: &str) -> Option<Kind> {
    guarded().find(|kind| kind.word() == word)
}

pub fn names() -> String {
    guarded().map(Kind::word).collect::<Vec<_>>().join(", ")
}

/// Whether the kind's table has the `prw` word `name`.
pub fn has_word(kind: Kind, name: Word) -> bool {
    spec(kind).words.iter().any(|word| word.name == name)
}

/// What a word says it does, from the first kind whose table has it: for `prw <word> --help`.
pub fn says(word: Word) -> Option<&'static str> {
    Kind::ALL
        .into_iter()
        .flat_map(|kind| spec(kind).words)
        .find(|one| one.name == word)
        .map(|one| one.says)
}
