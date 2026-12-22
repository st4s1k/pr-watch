use std::time::Duration;

use prw_action::action::{Read, REFS_USAGE};
use prw_core::session::Tool;
use prw_reads::github::GitHubRead;
use prw_store::store::Db;
use prw_types::failure::{Failure, Reply};
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;
use crate::passread::PassRead;

const REFS_FORMS: &str = REFS_USAGE.split_at("usage: {bin} read ".len()).1;

const READ_FORMS: [(&str, &str); 18] = [
    ("list", "list"),
    ("/api/", "<address>"),
    ("repo", "repo [<name>]"),
    (
        "pr",
        "pr <repo> <n> [diff [<from-line>] | range <old> <new> | file <path> | grep <pattern>]",
    ),
    (
        "prs",
        "prs [all|<repo>] [--state open|merged|all] [--search <q>]",
    ),
    ("checks", "checks <repo> <n> [--required] [--watch]"),
    (
        "runs",
        "runs <repo> [<run-id> [--attempt <n>] | [--branch <b>] [--workflow <w>] [--head <sha>]]",
    ),
    ("run-log", "run-log <repo> <run-id> <file>"),
    ("comments", "comments <repo> [<n> | --page <p>]"),
    ("ticket", "ticket <KEY>"),
    ("board", "board [open|<words>]"),
    ("log", "log <repo> [<path>]"),
    (
        "code",
        "code <repo>[@<commit>] <pattern> [<path>] | code <repo>[@<commit>] show <path>",
    ),
    ("job", "job <repo> <job-id> <file>"),
    ("save", "save <repo> <pr> <path> <file>"),
    ("session", "session <id> [--last <n>]"),
    ("card", "card <KEY|repo#n>"),
    ("refs", REFS_FORMS),
];

pub fn read_usage(bin: &str, allowed: Option<&[&str]>) -> String {
    let calls: Vec<String> = READ_FORMS
        .iter()
        .filter(|(form, _)| allowed.is_none_or(|forms| forms.contains(form)))
        .map(|(form, call)| match *form {
            "refs" => call.replace(" | ", " | refs "),
            _ => (*call).to_string(),
        })
        .collect();
    format!("usage: {bin} read {}", calls.join(" | "))
}

pub struct SharedRead<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub tool: Tool,
}

impl SharedRead<'_> {
    pub fn run(&self, said: &Read, open: impl Fn() -> Result<Db, Failure>) -> Option<Reply> {
        let session = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let pass = PassRead {
            state_dir: self.state_dir,
            session: &session,
            open,
        };
        let github = |name| GitHubRead {
            state_dir: self.state_dir,
            name,
            reads: self.adapters.host_or(),
            branches: self.adapters.host_or(),
            git: self.adapters.git_or(),
            tool: self.tool,
        };
        match said {
            Read::Repo(name) => Some(GitHubRead::repo_name(
                self.state_dir,
                *name,
                self.adapters.git_or(),
            )),
            Read::Pr { repo, n } => Some(github(repo).pr(n).map(|(text, words)| {
                pass.keep(repo, n, words);
                text
            })),
            Read::PrDiff { repo, n, from } => {
                Some(github(repo).pr_diff(n, *from, pass.head(repo, n).as_deref()))
            }
            Read::PrRange { repo, n, old, new } => Some(github(repo).pr_range(n, old, new)),
            Read::PrFile { repo, n, path } => {
                Some(github(repo).pr_file(n, path, pass.head(repo, n).as_deref()))
            }
            Read::PrSave {
                repo,
                n,
                path,
                file,
            } => Some(github(repo).pr_save(n, path, file, pass.head(repo, n).as_deref())),
            Read::PrGrep { repo, n, pattern } => {
                Some(github(repo).pr_grep(n, pattern, pass.head(repo, n).as_deref()))
            }
            Read::Checks {
                repo,
                n,
                required,
                watch,
            } => Some(github(repo).checks(n, *required, *watch, Duration::from_secs(30))),
            Read::Runs {
                repo,
                branch,
                workflow,
                head,
            } => Some(github(repo).runs(branch.as_deref(), workflow.as_deref(), head.as_deref())),
            Read::RunJobs { repo, run, attempt } => Some(github(repo).run_jobs(run, *attempt)),
            Read::RunLog { repo, run, file } => Some(github(repo).run_log(run, file)),
            Read::Prs {
                which,
                state,
                search,
            } => Some(GitHubRead::prs(
                self.state_dir,
                which.unwrap_or("all"),
                state.as_deref(),
                search.as_deref(),
                self.adapters.host_or(),
            )),
            Read::Comments { repo, n, page } => Some(github(repo).comments(n.as_deref(), *page)),
            Read::Log { repo, path } => Some(github(repo).log(*path)),
            Read::Code {
                repo,
                pattern,
                path,
            } => Some(github(repo).code(pattern, *path)),
            Read::CodeShow { repo, path } => Some(github(repo).show(path)),
            Read::Job { repo, id, file } => Some(github(repo).job(id, file)),
            Read::List
            | Read::Address(_)
            | Read::Ticket(_)
            | Read::Board(_)
            | Read::Session { .. }
            | Read::Card(_) => None,
        }
    }
}
