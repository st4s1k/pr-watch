//! PR Watch's own command, `prw`, run only with the words of the kind's table.
use prw_core::action::{GrepWords, Word, REFS_USAGE};
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::Args;

use crate::tools::ToolCall;
use crate::Error;

const FLAGS: [&str; 1] = ["--state-dir"];

/// A call of `prw`: the program as named, the words after it, and the limits of its kind.
pub(crate) struct PrwCall<'a> {
    pub(crate) program: &'a str,
    pub(crate) args: &'a [String],
    pub(crate) call: &'a ToolCall<'a>,
}

impl PrwCall<'_> {
    pub(crate) fn check(&self) -> Result<(), Error> {
        let (program, args, limits) = (self.program, self.args, self.call.limits);
        if program.contains(['/', '\\']) && program != limits.prw {
            return Err(Error::Refused(format!("run `prw`, not {program}")));
        }
        if let Some(flag) = args.iter().find(|arg| FLAGS.contains(&arg.as_str())) {
            return Err(Error::Refused(format!(
                "{flag} points prw at another state; leave it out"
            )));
        }
        let Some(name) = args.first() else {
            return Err(Error::Refused(format!(
                "`prw` needs a word: {}",
                self.names()
            )));
        };
        if self.asks_usage() {
            return Ok(());
        }
        let said = Word::parse(name);
        if said == Some(Word::Guard) {
            return self.guard_words();
        }
        if said.is_some_and(|word| limits.spec.is_retired(word)) {
            return Ok(());
        }
        let Some(word) = limits
            .spec
            .words
            .iter()
            .find(|word| Some(word.name) == said)
        else {
            return Err(Error::Refused(format!(
                "prw {name} is not a word of a {} session. Your words: {}",
                limits.kind.word(),
                self.names()
            )));
        };
        if self.asks_help() {
            return Ok(());
        }
        let form = args
            .get(1)
            .map(String::as_str)
            .filter(|arg| !arg.starts_with('-'))
            .unwrap_or("");
        if word.name == Word::Sessions {
            return self.sessions();
        }
        // a word with no forms takes its own arguments after it; one with forms takes one of them first. A form that
        // ends in `/` stands for every address that starts with it.
        let has_forms = word.forms.iter().any(|form| !form.is_empty());
        let fits = word.forms.contains(&form)
            || word
                .forms
                .iter()
                .any(|one| one.ends_with('/') && form.starts_with(one));
        if has_forms && !fits {
            if word.name == Word::Read {
                if let Some(line) = self.under_refs(form) {
                    return Err(Error::WrongForm(line));
                }
            }
            let forms: Vec<&str> = word
                .forms
                .iter()
                .copied()
                .filter(|form| !form.is_empty())
                .collect();
            return Err(Error::WrongForm(format!(
                "prw {name} takes {}",
                forms.join(", ")
            )));
        }
        if word.name == Word::Jira {
            return self.jira();
        }
        if word.name == Word::Read && form == "job" {
            return self.job();
        }
        Ok(())
    }

    /// Bare `prw help`, `prw --help` and `prw -h` only print prw's usage, for any kind.
    fn asks_usage(&self) -> bool {
        matches!(self.args, [one] if matches!(one.as_str(), "help" | "--help" | "-h"))
    }

    /// `prw <word> --help` only reads: prw answers it before any action. Read as prw reads it, so a `--help` after `--`
    /// or as a flag's value is none.
    fn asks_help(&self) -> bool {
        Args::parse(self.args).is_ok_and(|args| args.has("--help"))
    }

    /// `prw guard words <own kind> [--json]` prints the kind's table, as prw's help tells a session; the hook form
    /// `prw guard <limits>` stays refused.
    fn guard_words(&self) -> Result<(), Error> {
        let rest: Vec<&str> = self.args[1..].iter().map(String::as_str).collect();
        match rest.as_slice() {
            ["words", kind] | ["words", kind, "--json"] | ["words", "--json", kind]
                if *kind == self.call.limits.kind.word() =>
            {
                Ok(())
            }
            _ => Err(Error::Refused(format!(
                "prw guard takes words {}",
                self.call.limits.kind.word()
            ))),
        }
    }

    /// `prw sessions <chat> list | read <who> | tell <who> "<text>"`: a chat talks to the sessions of its card, never
    /// starts or ends one (PR Watch's own `sessions start` is not a chat's word).
    fn sessions(&self) -> Result<(), Error> {
        let args = self.args;
        let id = args
            .get(1)
            .is_some_and(|id| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        if id && ["list", "read", "tell"].contains(&args.get(2).map_or("", String::as_str)) {
            return Ok(());
        }
        Err("prw sessions takes <chat> list | read <who> | tell <who> \"<text>\"".into())
    }

    /// `prw read job <repo> <job-id> <file>` writes a file: only into the session's own scratchpad.
    fn job(&self) -> Result<(), Error> {
        let call = self.call;
        match self.args.get(4) {
            Some(file) if call.limits.is_own_scratchpad(file, &call.cwd, call.session) => Ok(()),
            _ => Err("prw read job writes only into your session's scratchpad: prw read job <repo> <job-id> <scratchpad>/<job-id>.log".into()),
        }
    }

    /// `prw jira`: a comment, the QA note (bare, each only prints its usage), or a move with an id, only on the ticket, its story and the story's subtasks;
    /// `description put` and `changes --mark` write the ticket or your folders, so no session makes them; the other
    /// words only read.
    fn jira(&self) -> Result<(), Error> {
        let args = self.args;
        let form = args.get(1).map_or("", String::as_str);
        let operands: Vec<&str> = args[1..]
            .iter()
            .map(String::as_str)
            .filter(|arg| !arg.starts_with('-'))
            .collect();
        let key = operands.get(1).copied().unwrap_or("");
        let writes = match form {
            "comment" | "qa" | "row" | "line" => operands.len() > 1,
            "transition" => operands.len() > 2,
            "description" if operands.contains(&"put") => {
                return Err(
                    "a session never replaces a description: PR Watch's own Create and Edit do"
                        .into(),
                )
            }
            "changes" if args.iter().any(|arg| arg == "--mark") => {
                return Err(
                    "a session never marks changes seen: that writes your ticket folders".into(),
                )
            }
            _ => false,
        };
        let jira_keys = &self.call.limits.jira_keys;
        if !writes || jira_keys.iter().any(|one| one.eq_ignore_ascii_case(key)) {
            return Ok(());
        }
        Err(Error::Refused(format!(
            "you may write to Jira only on {}, not on {}",
            jira_keys.join(", "),
            if key.is_empty() {
                "a key it cannot read"
            } else {
                key
            }
        )))
    }

    /// The refusal of `prw read <form>` for a form that lives under `refs`: the call that does it, or, on the session's
    /// own repo, its checkout. None for any other form.
    fn under_refs(&self, form: &str) -> Option<String> {
        let usage = REFS_USAGE.strip_prefix("usage: prw read refs ")?;
        let part = usage
            .split(" | ")
            .find(|part| part.split(' ').next() == Some(form))
            .filter(|_| !matches!(form, "sync" | "status"))?;
        let repo = self.named_repo(form);
        let own = self.own_repo();
        let called = repo.and_then(|named| self.called(named));
        let is_own = |named: &str, own: &str| {
            let short = named.rsplit('/').next().unwrap_or(named);
            named.eq_ignore_ascii_case(own)
                || short.eq_ignore_ascii_case(own)
                || called
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(own))
        };
        let Some(repo) = repo.filter(|named| own.as_deref().is_some_and(|own| is_own(named, own)))
        else {
            return Some(format!(
                "prw read {form} is under refs: prw read refs {part}"
            ));
        };
        let mut line = format!("{repo} is your own repo. Read it in your checkout");
        if self.call.limits.spec.has_form(Word::Read, "code") {
            line.push_str(&format!(
                ", or run `prw read code {repo} <pattern>` or `prw read code {repo} show <path>`"
            ));
        }
        Some(line)
    }

    /// The repo a `prw read <form>` names: the first argument after the form, for `grep` the optional one after the
    /// pattern (`[<option>...] <pattern> [<repo>]`).
    fn named_repo(&self, form: &str) -> Option<&str> {
        let rest = self.args.get(1..)?.get(1..)?;
        if form == "grep" {
            let words: Vec<&str> = rest.iter().map(String::as_str).collect();
            let split = GrepWords::of(&words);
            return match split.repos[..] {
                [repo] if !split.patterns.is_empty() => Some(repo),
                _ => None,
            };
        }
        rest.first()
            .map(String::as_str)
            .filter(|arg| !arg.starts_with('-'))
    }

    /// The short name of the watched repo `named` points at (its name, full name or `owner/name`), as the config has it.
    fn called(&self, named: &str) -> Option<String> {
        let state_dir = StateDir::find(None).ok()?;
        Settings::of(&state_dir)
            .repo_called(named)
            .map(|repo| repo.name)
    }

    /// The repo of the calling session's row, read as `prw` reads it. A direct query: `prw-sessions` depends on this
    /// crate, so its `Record::get` would be a cycle; one column, no new state. None with no row or no PR.
    fn own_repo(&self) -> Option<String> {
        let id = std::env::var("PR_WATCH_BACKGROUND").ok()?;
        let state_dir = StateDir::find(None).ok()?;
        let db = prw_core::store::open(&state_dir.db()).ok()?;
        let pr: String = db
            .query_row("SELECT pr FROM sessions WHERE id = ?1", [&id], |row| {
                row.get(0)
            })
            .ok()?;
        PrKey::repo_of(&pr).map(str::to_string)
    }

    /// The kind's words, comma between, for a refusal.
    fn names(&self) -> String {
        self.call
            .limits
            .spec
            .words
            .iter()
            .map(|word| word.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}
