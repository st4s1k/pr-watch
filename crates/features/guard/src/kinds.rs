use prw_action::action::Word;
use prw_core::session::Kind;

macro_rules! ticket_text {
    ($bin:expr) => {
        concat!(
            "`",
            $bin,
            " jira text <KEY>...` prints the description and comments; `description <KEY> get <file>` only saves the backup before a `put`"
        )
    };
}

pub struct Allowed {
    pub name: Word,
    pub forms: &'static [&'static str],
    pub says: &'static str,
}

impl Allowed {
    pub fn command(&self, binary: &str, form: &str) -> String {
        match form {
            "" => format!("{binary} {}", self.name),
            form => format!("{binary} {} {form}", self.name),
        }
    }

    pub fn commands(&self, binary: &str) -> Vec<String> {
        self.forms
            .iter()
            .map(|form| self.command(binary, form))
            .collect()
    }

    pub fn says_for(&self, binary: &str, form: &str) -> std::borrow::Cow<'static, str> {
        form_says(binary, self.name, form).unwrap_or(std::borrow::Cow::Borrowed(self.says))
    }
}

fn form_says(binary: &str, name: Word, form: &str) -> Option<std::borrow::Cow<'static, str>> {
    use std::borrow::Cow::Borrowed;
    if (name, form) == (Word::Jira, "description") {
        return Some(std::borrow::Cow::Owned(format!(
            "`{binary} jira text <KEY>...` prints the description and comments; `description <KEY> get <file>` only saves the backup before a `put`"
        )));
    }
    Some(Borrowed(match (name, form) {
        (Word::Jira, "fetch") => "fetch a ticket to XML: `<KEY> [<file>]`",
        (Word::Jira, "search") => "search tickets by text: `<text>`",
        (Word::Jira, "root") => "print the root parent key of a ticket: `<KEY>...`",
        (Word::Jira, "text") => "print a ticket's description and comments: `<KEY>...`",
        (Word::Jira, "render") => "render a fetched ticket XML to plain text: `<file.xml>`",
        (Word::Jira, "attachments") => "download a ticket's attachments: `<KEY> <dir>`",
        (Word::Jira, "changes") => "show what changed on a ticket since the last check: `<KEY>...`",
        (Word::Jira, "comment") => "post or update a comment on a ticket: `<KEY> <file>`",
        (Word::Jira, "qa") => "replace the story's For QA section: `<KEY> <file>`",
        (Word::Jira, "row") => "update or remove one PR row in the Pull requests table: `<KEY> <PR> <file>|--remove`",
        (Word::Jira, "line") => "update or remove one line under a heading: `<KEY> <section> <match> <file>|--remove`",
        (Word::Jira, "transition") => "move a ticket to another status: `<KEY> [<id>]`",
        (Word::Read, "refs") => "read the reference repos at their latest main",
        (Word::Read, "repo") => "print a repo's owner/repo slug: `[<name>]`",
        (Word::Read, "code") => "search or show a file in a repo: `<repo> <pattern> [<path>]` or `<repo> show <path>`",
        (Word::Read, "pr") => "read a PR, its diff, range-diff, file or grep: `<repo> <pr> [diff [<from-line>]|range|file|grep ...]`",
        (Word::Read, "prs") => "list PRs: `[<which>] [--state open|merged|all] [--search <q>]`",
        (Word::Read, "checks") => "list a PR's checks: `<repo> <pr> [--required] [--watch]`",
        (Word::Read, "runs") => "list workflow runs or a run's jobs: `<repo> [<run> [--attempt <n>]|--branch <b>|--workflow <w>|--head <sha>]`",
        (Word::Read, "run-log") => "save a run's failed job logs to a file: `<repo> <run> <file>`",
        (Word::Read, "comments") => "read a PR's line comments or the repo's recent review comments: `<repo> [<pr>|--page <p>]`",
        (Word::Read, "log") => "show a repo's git log: `<repo> [<path>]`",
        (Word::Read, "job") => "save a CI job's log to a file: `<repo> <id> <file>`",
        (Word::Read, "save") => "save a PR's file to disk: `<repo> <pr> <path> <file>`",
        (Word::Review, "claim") => "claim and lock the PR for review: `<repo> <pr>`",
        (Word::Review, "start-pass") => "start a review pass and print the head: `<repo> <pr>`",
        (Word::Review, "heartbeat") => "extend the review lock while working: `<repo> <pr>`",
        (Word::Review, "ask") => "record a review question before checking: `<repo> <pr> <source> <question>`",
        (Word::Review, "answer") => "record the answer to a review question: `<repo> <pr> <n> yes|no <answer>`",
        (Word::Review, "searched") => "record the files, lines and findings checked: `<repo> <pr> <files> <lines> <found>`",
        (Word::Review, "limit") => "record what this pass could not check: `<repo> <pr> <what>`",
        (Word::Review, "threads") => "list the PR's review threads with their ids: `<repo> <pr>`",
        (Word::Review, "reply") => "reply in a review thread: `<repo> <pr> <thread-id> <file>`",
        (Word::Review, "resolve") => "resolve a review thread by id: `<repo> <thread-id>`",
        (Word::Review, "hide") => "hide a previous review comment: `<repo> <pr> <review-id>`",
        (Word::Review, "post") => "post the review findings from a file: `<repo> <pr> <file>`",
        (Word::Review, "edit") => "edit a posted review comment: `<repo> <pr> <comment-id> <file>`",
        (Word::Review, "tidy") => "clean up expired review locks",
        (Word::Review, "end-pass") => "end the review pass and record its result: `<repo> <pr>`",
        (Word::Review, "release") => "release the review lock without ending a pass: `<repo> <pr>`",
        (Word::Review, "status") => "show the review lock and pass status: `<repo> <pr>`",
        (Word::Review, "self-start") => "start a private review on your own PR: `<repo> <pr>`",
        (Word::Review, "self-end") => "end a private review on your own PR: `<repo> <pr>`",
        (Word::Review, "settle") => "settle a private review finding: `<repo> <pr> <finding> <verdict>`",
        (Word::Review, "conflict-start") => "start a short conflict-check pass: `<repo> <pr>`",
        (Word::Review, "conflict-end") => "end a short conflict-check pass: `<repo> <pr>`",
        (Word::Review, "checks-start") => "start a short checks-only pass: `<repo> <pr>`",
        (Word::Review, "checks-end") => "end a short checks-only pass: `<repo> <pr>`",
        (Word::Watch, "log") => "read the watch log of a session or key: `<session or key>`",
        (Word::Watch, "note") => "add a note to a session or key: `<session or key> \"<text>\"`",
        (Word::Watch, "tell") => "send a message to a stuck session: `<session> \"<text>\"`",
        (Word::Watch, "close") => "close a stuck session: `<session> \"<why>\"`",
        (Word::Watch, "resume") => "resume a stopped session: `<session>`",
        (Word::Watch, "unblock") => "unblock a waiting ticket key: `<key>`",
        (Word::Watch, "give-up-rebase") => "stop retrying a stuck rebase: `<key>`",
        (Word::Watch, "review") => "trigger a review for a ticket key: `<key>`",
        (Word::Watch, "your-call") => "hand a stuck key to the maintainer: `<key> \"<why>\"`",
        _ => return None,
    }))
}

const fn word(name: Word, forms: &'static [&'static str], says: &'static str) -> Allowed {
    Allowed { name, forms, says }
}

pub(crate) const MAIN: &str = "origin/main";

#[derive(Clone, Copy)]
pub enum PutBack {
    Head,
    HeadOrMain,
    HeadOrASide,
}

impl PutBack {
    pub fn takes(self, source: &str) -> bool {
        matches!(
            (self, source),
            (_, "HEAD") | (Self::HeadOrMain, MAIN) | (Self::HeadOrASide, "--ours" | "--theirs")
        )
    }

    pub fn line(self) -> &'static str {
        match self {
            Self::Head => "git checkout runs only as `git checkout HEAD -- <path>` and git restore only as `git restore <path>`, each path in your folder",
            Self::HeadOrMain => "git checkout runs only as `git checkout HEAD -- <path>` or `git checkout origin/main -- <path>`, and git restore only as `git restore <path>` or `git restore --source origin/main <path>`, each path in your folder",
            Self::HeadOrASide => "git checkout runs only as `git checkout HEAD -- <path>`, `git checkout --ours -- <path>` or `git checkout --theirs -- <path>`, and git restore only as `git restore <path>`, each path in your folder",
        }
    }
}

pub struct Spec {
    pub words: &'static [Allowed],
    pub skills: &'static [&'static str],
    pub git_writes: &'static [&'static str],
    pub put_back: PutBack,
    pub gh: &'static [&'static str],
    pub builds: bool,
    pub scripts: bool,
    pub web: &'static [&'static str],
    pub resumes: bool,
    pub retired: &'static [Word],
}

impl Spec {
    pub fn is_retired(&self, name: Word) -> bool {
        self.retired.contains(&name)
    }

    pub fn has_form(&self, name: Word, form: &str) -> bool {
        self.words
            .iter()
            .any(|word| word.name == name && word.forms.contains(&form))
    }
}

const SPEC_SITES: [&str; 2] = ["swagger.io", "spec.openapis.org"];

const REPORT: Allowed = word(
    Word::Report,
    &[""],
    "tell the maintainer about a problem you cannot solve",
);
const LIBFILE: Allowed = word(Word::Libfile, &[""], "read a file of a pinned library");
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
const DECISION: Allowed = word(
    Word::Decision,
    &[""],
    "record a decision on the ticket: `<KEY> \"<decision>\"`",
);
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
    "hand back a ticket with nothing to code as your own task, with `ticket-workflow yield`: `<KEY> \"<why>\"`, last, after plan.md and `ticket-workflow now`; it ends this session",
);
const OPEN: Allowed = word(Word::Open, &[""], "list the open items of the PR");
const WAITING: Allowed = word(
    Word::Waiting,
    &[""],
    "say what the PR still has to post or push: `<repo> <pr>`",
);
const WAIT: Allowed = word(
    Word::Wait,
    &[""],
    "wait for something; `--after <pr>` holds Merge until that PR merges",
);
const MERGE_AFTER: Allowed = word(
    Word::MergeAfter,
    &[""],
    "say which ticket must be deployed before this PR merges: `<repo> <pr> <KEY>|none`; the card shows it and Merge is not held",
);
const UNWAIT: Allowed = word(Word::Unwait, &[""], "stop waiting");
const CHAT_SAY: Allowed = word(
    Word::Chat,
    &[""],
    "show a message in the chat: `<id> say|ask|changed|working \"<text>\"`",
);
const JIRA_READS_REVIEW: Allowed = word(
    Word::Jira,
    &[
        "fetch",
        "search",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    concat!("read a ticket: ", ticket_text!("pr-watch")),
);
const JIRA_READS: Allowed = word(
    Word::Jira,
    &[
        "fetch",
        "search",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    concat!("read a ticket: ", ticket_text!("ticket-workflow")),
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
        "search",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    concat!(
        "comment on your ticket, change or remove a line of its status comment, move it, or read any ticket: ",
        ticket_text!("ticket-workflow")
    ),
);

const JIRA_NOTES: Allowed = word(
    Word::Jira,
    &[
        "comment",
        "fetch",
        "search",
        "root",
        "text",
        "render",
        "attachments",
        "changes",
        "description",
    ],
    concat!(
        "comment on your ticket, or read any ticket: ",
        ticket_text!("ticket-workflow")
    ),
);

const REVIEW: Spec = Spec {
    words: &[
        WAITING,
        MERGE_AFTER,
        REPORT,
        LIBFILE,
        CONFIG,
        WRITING,
        JIRA_READS_REVIEW,
        word(
            Word::Read,
            &[
                "refs",
                "repo",
                "code",
                "pr",
                "prs",
                "checks",
                "runs",
                "run-log",
                "comments",
                "log",
                "job",
                "save",
            ],
            "read the reference repos, the code, the PRs, checks, runs, comments and history, save a CI job's or run's log and a PR's file",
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
                "reply",
                "hide",
                "post",
                "edit",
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
    put_back: PutBack::Head,
    gh: &[
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "run view",
        "run list",
        "repo view",
        "release list",
        "release view",
        "search prs",
        "search code",
        "api",
    ],
    builds: false,
    scripts: false,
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
            "close an item: `<repo> <pr> <id> fixed|no-code|no-change|not-mine \"<why>\"` [--reply <text>] [--message-file <file>] [--folder <path> | --diff <file>]",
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
        word(
            Word::PrComment,
            &[""],
            "post a comment on your PR: `<repo#number> --body-file <file>`",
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
        MERGE_AFTER,
        STEP,
        CONFIG,
        WRITING,
        WAIT_BUILD,
        JIRA_READS,
        QUESTION,
        DECIDED,
        REPORT,
        LIBFILE,
        word(
            Word::Read,
            &[
                "refs",
                "pr",
                "prs",
                "checks",
                "runs",
                "run-log",
                "job",
                "comments",
            ],
            "read the reference repos, PRs, checks, runs, failed job logs and review comments",
        ),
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
    put_back: PutBack::HeadOrMain,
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
    scripts: true,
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
        MERGE_AFTER,
        REPORT,
        LIBFILE,
        word(
            Word::Read,
            &["refs", "pr"],
            "read the reference repos and the PR",
        ),
    ],
    skills: &["prw-pr-conflict", "prw-writing-std"],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
    put_back: PutBack::HeadOrASide,
    gh: &["pr view", "pr diff"],
    builds: true,
    scripts: false,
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
        MERGE_AFTER,
        REPORT,
        LIBFILE,
        word(
            Word::Read,
            &["refs", "pr", "checks", "runs", "run-log", "job"],
            "read the reference repos, the PR, its checks, runs and job logs",
        ),
    ],
    skills: &[
        "prw-pr-check",
        "prw-tests",
        "prw-diagnose",
        "prw-verify-changes",
        "prw-writing-std",
    ],
    git_writes: &["add", "rm", "mv", "update-index", "checkout", "restore"],
    put_back: PutBack::Head,
    gh: &["pr view", "pr checks", "run view", "run list", "api"],
    builds: true,
    scripts: false,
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
        DECISION,
        NOW,
        YIELD,
        CHAT_SAY,
        CONFIG,
        WRITING,
        word(Word::Repo, &[""], "name the one repo the ticket belongs to"),
        JIRA,
        MERGE_AFTER,
        REPORT,
        LIBFILE,
        word(
            Word::Read,
            &["refs", "repo", "pr", "prs", "runs", "code", "comments"],
            "read the reference repos, repo slugs, PRs, runs, code and review comments",
        ),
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
    put_back: PutBack::Head,
    gh: &[
        "pr view",
        "pr diff",
        "pr list",
        "issue view",
        "run list",
        "search code",
        "search prs",
        "api",
    ],
    builds: false,
    scripts: false,
    web: &[],
    resumes: true,
    retired: &[],
};

const LOCAL: Spec = Spec {
    words: &[
        STEP,
        NOW,
        WRITING,
        CONFIG,
        REPORT,
        word(
            Word::Read,
            &["refs", "pr", "runs"],
            "read the reference repos, a PR and workflow runs",
        ),
        JIRA_NOTES,
    ],
    skills: &[
        "prw-local-work",
        "prw-jira-ticket",
        "prw-check-reference",
        "prw-writing-std",
    ],
    git_writes: &[],
    put_back: PutBack::Head,
    gh: &["pr view", "pr diff", "run list", "api"],
    builds: true,
    scripts: false,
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
        DECISION,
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
        MERGE_AFTER,
        CONFIG,
        WRITING,
        WAIT_BUILD,
        REPORT,
        LIBFILE,
        word(
            Word::Read,
            &[
                "refs",
                "repo",
                "pr",
                "prs",
                "checks",
                "runs",
                "run-log",
                "job",
                "code",
                "comments",
            ],
            "read the reference repos, repo slugs, PRs, checks, runs, job logs, code and review comments",
        ),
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
    put_back: PutBack::Head,
    gh: &[
        "pr view",
        "pr diff",
        "pr checks",
        "pr list",
        "run view",
        "run list",
        "run watch",
        "issue view",
        "search code",
        "search prs",
        "api",
    ],
    builds: true,
    scripts: true,
    web: &[],
    resumes: true,
    retired: &[],
};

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
    put_back: PutBack::Head,
    gh: &[],
    builds: false,
    scripts: false,
    web: &[],
    resumes: false,
    retired: &[],
};

const YOURS: Spec = Spec {
    words: &[],
    skills: &[],
    git_writes: &[],
    put_back: PutBack::Head,
    gh: &[],
    builds: false,
    scripts: false,
    web: &[],
    resumes: false,
    retired: &[],
};

const CHAT: Spec = Spec {
    skills: &["prw-writing-std", "prw-chat-widgets"],
    ..YOURS
};

pub fn spec(kind: Kind) -> &'static Spec {
    match kind {
        Kind::Review => &REVIEW,
        Kind::Fix => &FIX,
        Kind::Conflict => &CONFLICT,
        Kind::Check => &CHECK,
        Kind::Plan => &PLAN,
        Kind::Build => &BUILD,
        Kind::Local => &LOCAL,
        Kind::Chat => &CHAT,
        Kind::Mine => &YOURS,
        Kind::Watch => &WATCH,
    }
}

pub fn guarded() -> impl Iterator<Item = Kind> {
    Kind::ALL
        .into_iter()
        .filter(|kind| !matches!(kind, Kind::Mine | Kind::Chat))
}

pub fn parse(word: &str) -> Option<Kind> {
    guarded().find(|kind| kind.word() == word)
}

pub fn names() -> String {
    guarded().map(Kind::word).collect::<Vec<_>>().join(", ")
}

pub fn has_word(kind: Kind, name: Word) -> bool {
    spec(kind).words.iter().any(|word| word.name == name)
}

pub fn says(word: Word) -> Option<&'static str> {
    Kind::ALL
        .into_iter()
        .flat_map(|kind| spec(kind).words)
        .find(|one| one.name == word)
        .map(|one| one.says)
}
