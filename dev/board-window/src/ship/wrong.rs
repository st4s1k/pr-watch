use super::cargo::Checks;
use super::lints::Lints;
use super::push::Broke;
use super::undoes::UndoesMain;
use crate::program::Program;

const NAMED: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Failing {
    Cargo(Checks),
    Dev,
}

pub struct Wrong {
    pub check: &'static str,
    pub said: String,
    pub todo: String,
    pub still: String,
    pub log: String,
}

impl Wrong {
    pub fn not_parsing(sha: &str, bad: &[String], log: &str) -> Wrong {
        Wrong {
            check: "parse",
            said: format!("Scripts of commit {sha} do not parse (log: {log})."),
            todo: "fix the syntax there and amend the commit there; run no tests (the tests job tests each release)".to_string(),
            still: format!("it still does not parse after a fix session ({}; log {log})", Self::first(bad)),
            log: log.to_string(),
        }
    }

    pub fn undoes_main(sha: &str, undoes: &UndoesMain, log: &str) -> Wrong {
        let line = undoes.line();
        Wrong {
            check: "undoes",
            said: format!("{line} (commit {sha}; log: {log})."),
            todo: "put your own edits on main with `git rebase origin/main` instead of resetting onto main; keep no reverted files from other commits".to_string(),
            still: format!("it still puts main's files back after a fix session ({line}; log {log})"),
            log: log.to_string(),
        }
    }

    pub fn of(broke: &Broke) -> Wrong {
        Self::failing(&broke.sha, &broke.bad, &broke.log, &broke.failing)
    }

    pub fn failing(sha: &str, bad: &[String], log: &str, failing: &Failing) -> Wrong {
        match failing {
            Failing::Cargo(checks) => Self::cargo_failing(sha, bad, log, checks),
            Failing::Dev => Self::dev_failing(sha, bad, log),
        }
    }

    fn dev_failing(sha: &str, bad: &[String], log: &str) -> Wrong {
        let parts = bad.join(" ");
        let private = if bad.iter().any(|part| part == "strings") {
            " Private words must leave the commit; no test changes for them."
        } else {
            ""
        };
        Wrong {
            check: "dev",
            said: format!(
                "The dev checks fail on commit {sha} ({parts}; log: {log}).{private} This runs them again: `{}`.",
                Program::check_line("dev/", &parts)
            ),
            todo: "fix what the log names and amend the commit there; copy no private word from the log into a file, a commit message or your answer; run only that command again".to_string(),
            still: format!("its dev checks still fail after a fix session ({parts}; log {log})"),
            log: log.to_string(),
        }
    }

    pub fn cargo_failing(sha: &str, bad: &[String], log: &str, checks: &Checks) -> Wrong {
        let bad = bad.join("; ");
        Wrong {
            check: "cargo",
            said: format!("Cargo fails on commit {sha} ({bad}; log: {log})."),
            todo: format!(
                "fix the code or the test there and amend the commit there; {}; of the tests only the failing ones by name \
                 (`$HOME/.cargo/bin/cargo nextest run <name>`, a doctest `$HOME/.cargo/bin/cargo test --doc <name>`), never the whole suite: the check runs it again after you",
                Self::lints(checks)
            ),
            still: format!("its cargo check still fails after a fix session ({bad}; log {log})"),
            log: log.to_string(),
        }
    }

    pub fn page_tested(sha: &str, missing: &[String]) -> Wrong {
        Wrong {
            check: "pagetest",
            said: format!("Commit {sha} adds or changes a page test ({}).", Self::first(missing)),
            todo: format!(
                "a bug or tools commit has no page test (BUILDING.md's Tests): take the browser:: tests out of these files, and move \
                 any plain test that must stay into a file without browser::; amend the commit there: {}",
                missing.join(" ")
            ),
            still: format!("it still adds or changes a page test after a fix session ({})", Self::first(missing)),
            log: String::new(),
        }
    }

    pub fn uncovered(sha: &str, missing: &[String]) -> Wrong {
        Wrong {
            check: "covered",
            said: format!("Commit {sha} is not fully covered by its own tests ({}{}).", Self::first(missing), if missing.len() > NAMED { " ..." } else { "" }),
            todo: format!(
                "a feature ships fully covered by its own tests: add Rust tests (crates/*/tests/ or dev/board-window/tests/) that \
                 fail without the change, for these: {} (a dashboard/ui component is covered when a changed test \
                 names it by its file name); amend the commit there; run only the tests you added or changed there (the tests job \
                 tests each release)",
                missing.join(" ")
            ),
            still: format!("its tests still leave code untested after a fix session ({})", Self::first(missing)),
            log: String::new(),
        }
    }

    pub fn joined(sha: &str, title: &str, text: &str) -> Wrong {
        let said = if text.starts_with("Item words changed:") {
            format!(
                "The item \"{title}\" had its words changed while commit {sha} was in its check:\n{text}"
            )
        } else {
            format!(
                "The item \"{title}\" gained a new part (the maintainer's yes) while commit {sha} was in its check: {text}"
            )
        };
        Wrong {
            check: "joined",
            said,
            todo: "build that part on top of the commit there, by the item's rules and with its tests; amend the commit there, its subject unchanged; run only the tests you added or changed".to_string(),
            still: "its new part did not build after a fix session".to_string(),
            log: String::new(),
        }
    }

    pub fn fix_prompt(&self, fix: &str, dev: &str, dropped: Option<&str>) -> String {
        let dropped = dropped
            .map(|line| format!(" Tried and dropped: {line}."))
            .unwrap_or_default();
        format!(
            "{}{dropped} You are a fresh pr-watch session started by the queue runner; nobody is watching. Read BUILDING.md's Rules for building. \
             The commit is checked out in {fix}: {}. Do not touch {dev}: the next item is being built in it, nor ../pr-watch-work/dev or \
             ../pr-watch-work/bugs (the two runners build there). Never end your reply while something of yours runs. End with \
             exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>.",
            self.said, self.todo
        )
    }

    fn lints(checks: &Checks) -> String {
        let gate = Lints::command_line();
        let mut runs: Vec<String> = vec![];
        if checks.app || checks.crates.is_empty() {
            runs.push(format!(
                "at the root run `$HOME/.cargo/bin/cargo fmt --check`, and `{gate} .` there"
            ));
        }
        runs.extend(checks.crates.iter().map(|dir| {
            format!(
                "run `$HOME/.cargo/bin/cargo fmt --manifest-path {dir}/Cargo.toml --check` and \
                 `{gate} {dir}`"
            )
        }));
        runs.join("; ")
    }

    fn first(names: &[String]) -> String {
        names
            .iter()
            .take(NAMED)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }
}
