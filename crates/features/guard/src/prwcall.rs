use prw_action::action::{GrepWords, Word, REFS_USAGE};
use prw_action::wire::Args;
use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use std::fmt::Write as _;

use crate::keptoff::KeptOff;
use crate::tools::ToolCall;
use crate::Error;

const FLAGS: [&str; 1] = ["--state-dir"];

pub(crate) struct PrwCall<'a> {
    pub(crate) program: &'a str,
    pub(crate) args: &'a [String],
    pub(crate) call: &'a ToolCall<'a>,
}

impl PrwCall<'_> {
    pub(crate) fn check(&self) -> Result<(), Error> {
        let (program, args, limits) = (self.program, self.args, self.call.limits);
        let bin = limits.kind.binary();
        if program.contains(['/', '\\']) && program != limits.prw {
            return Err(Error::Refused(format!("run `{bin}`, not {program}")));
        }
        if let Some(flag) = args.iter().find(|arg| FLAGS.contains(&arg.as_str())) {
            return Err(Error::Refused(format!(
                "{flag} points {bin} at another state; leave it out"
            )));
        }
        let Some(name) = args.first() else {
            return Err(Error::Refused(format!(
                "`{bin}` needs a word: {}",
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
            let key = args.get(1).map(String::as_str);
            if let Some(chat_only) = said.and_then(|word| KeptOff::chat_word(word, key)) {
                return Err(chat_only);
            }
            if let Some(full) = self.bare_form(name) {
                return Err(full);
            }
            return Err(Error::Refused(format!(
                "{bin} {name} is not a word of a {} session. Your words: {}",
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
                "{bin} {name} takes {}",
                forms.join(", ")
            )));
        }
        if word.name == Word::Jira {
            return self.jira();
        }
        if word.name == Word::Read && form == "job" {
            return self.job();
        }
        if word.name == Word::Read && form == "run-log" {
            return self.run_log();
        }
        if word.name == Word::Read && form == "save" {
            return self.save();
        }
        if word.name == Word::PrComment && self.call.limits.kind == prw_core::session::Kind::Fix {
            return self.pr_comment();
        }
        Ok(())
    }

    fn bare_form(&self, name: &str) -> Option<Error> {
        let bin = self.call.limits.kind.binary();
        let word = self
            .call
            .limits
            .spec
            .words
            .iter()
            .find(|word| !name.is_empty() && word.forms.contains(&name))?;
        let full = word.name.as_str();
        let tail = if word.name == Word::Review {
            " <repo> <pr> ..."
        } else {
            " ..."
        };
        Some(Error::WrongForm(format!(
            "{bin} {name} is a form of {bin} {full}: run {bin} {full} {name}{tail}"
        )))
    }

    fn asks_usage(&self) -> bool {
        matches!(self.args, [one] if matches!(one.as_str(), "help" | "--help" | "-h"))
    }

    fn asks_help(&self) -> bool {
        Args::parse(self.args).is_ok_and(|args| args.has("--help"))
    }

    fn guard_words(&self) -> Result<(), Error> {
        let bin = self.call.limits.kind.binary();
        let rest: Vec<&str> = self.args[1..].iter().map(String::as_str).collect();
        match rest.as_slice() {
            ["words", kind] | ["words", kind, "--json"] | ["words", "--json", kind]
                if *kind == self.call.limits.kind.word() =>
            {
                Ok(())
            }
            _ => Err(Error::Refused(format!(
                "{bin} guard takes words {}",
                self.call.limits.kind.word()
            ))),
        }
    }

    fn job(&self) -> Result<(), Error> {
        let call = self.call;
        let bin = call.limits.kind.binary();
        match self.args.get(4) {
            Some(file)
                if call
                    .limits
                    .is_own_scratchpad(file, &call.cwd, call.session.as_ref()) =>
            {
                Ok(())
            }
            _ => Err(Error::WrongForm(format!(
                "{bin} read job writes only into your session's scratchpad: {bin} read job <repo> <job-id> {}/<job-id>.log",
                self.scratchpad()
            ))),
        }
    }

    fn run_log(&self) -> Result<(), Error> {
        let call = self.call;
        let bin = call.limits.kind.binary();
        match self.args.get(4) {
            Some(file)
                if call
                    .limits
                    .is_own_scratchpad(file, &call.cwd, call.session.as_ref()) =>
            {
                Ok(())
            }
            _ => Err(Error::WrongForm(format!(
                "{bin} read run-log writes only into your session's scratchpad: {bin} read run-log <repo> <run-id> {}/<run-id>.log",
                self.scratchpad()
            ))),
        }
    }

    fn pr_comment(&self) -> Result<(), Error> {
        let bin = self.call.limits.kind.binary();
        if Args::parse(self.args).is_ok_and(|parsed| parsed.words().len() > 2) {
            return Err(Error::WrongForm(format!(
                "{bin} pr-comment in a fix session only posts a new comment: {bin} pr-comment <repo#number> --body-file <file>"
            )));
        }
        Ok(())
    }

    fn save(&self) -> Result<(), Error> {
        let call = self.call;
        let bin = call.limits.kind.binary();
        match self.args.get(5) {
            Some(file)
                if call
                    .limits
                    .is_own_scratchpad(file, &call.cwd, call.session.as_ref()) =>
            {
                Ok(())
            }
            _ => Err(Error::WrongForm(format!(
                "{bin} read save writes only into your session's scratchpad: {bin} read save <repo> <pr> <path> {}/<name>",
                self.scratchpad()
            ))),
        }
    }

    fn scratchpad(&self) -> String {
        self.call
            .limits
            .scratchpad_folder(&self.call.cwd, self.call.session.as_ref())
            .map_or_else(
                || "<scratchpad>".to_string(),
                |folder| folder.display().to_string(),
            )
    }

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

    fn under_refs(&self, form: &str) -> Option<String> {
        let bin = self.call.limits.kind.binary();
        let (_, usage) = REFS_USAGE.split_once(" read refs ")?;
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
                "{bin} read {form} is under refs: {bin} read refs {part}"
            ));
        };
        let mut line = format!("{repo} is your own repo. Read it in your checkout");
        if self.call.limits.spec.has_form(Word::Read, "code") {
            let _ = write!(
                line,
                ", or run `{bin} read code {repo} <pattern>` or `{bin} read code {repo} show <path>`"
            );
        }
        Some(line)
    }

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

    fn called(&self, named: &str) -> Option<String> {
        Settings::of(self.call.state_dir?)
            .repo_called(named)
            .map(|repo| repo.name.to_string())
    }

    fn own_repo(&self) -> Option<String> {
        let id = std::env::var("PR_WATCH_BACKGROUND").ok()?;
        let db = prw_store::store::open(&self.call.state_dir?.db()).ok()?;
        let pr: String = db
            .rx()
            .query_row("SELECT pr FROM sessions WHERE id = ?1", [&id], |row| {
                row.get(0)
            })
            .ok()?;
        PrKey::repo_of(&pr).map(str::to_string)
    }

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

#[cfg(test)]
#[path = "tests/prwcall.rs"]
mod tests;
