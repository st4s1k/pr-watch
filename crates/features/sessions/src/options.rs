//! What a kind of session gives its launch, as one typed value: its prompt, its model, its word table and its folder.
//! Everything else is the same for every kind (`launch`). A difference between kinds is a row of a table here, with
//! its reason.
use prw_core::config::Settings;
use std::path::PathBuf;

use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;

use crate::keepgoing::{self, Nudges};

/// What a job is about: the PR, the ticket, where it works and what it was told.
pub struct Job<'a> {
    pub kind: Kind,
    pub repo: &'a str,
    pub pr: &'a str,
    pub ticket: &'a str,
    /// The folder it works in; none: a folder of its own under the state folder.
    pub folder: Option<PathBuf>,
    /// The job's own input, written in its prompt after the first line.
    pub input: &'a str,
    /// A short pass (a conflict or failing-check look): it runs a moment and posts one comment, so it is never told to
    /// keep going.
    pub short: bool,
}

impl Job<'_> {
    /// `<repo>#<number>`, or empty when the job has no PR yet.
    pub fn pr_key(&self) -> String {
        self.pr
            .parse()
            .map_or(String::new(), |pr| PrKey::new(self.repo, pr).to_string())
    }

    /// `<ticket>-<repo>-<pr>-<job>`, from the widest scope to the narrowest: no PR yet, no PR part; no ticket, no
    /// ticket part. The ticket keeps its case. A part of a ticket in another repo (`<KEY>@<repo>`) names its repo once. A space, `.`, `:` or `#` becomes `-`:
    /// tmux refuses them in a name, and a watch on a PR is named by its key.
    pub fn name(&self) -> String {
        let repo = self.repo.to_lowercase();
        let ticket = self.ticket.replace('@', "-");
        let repo = if self.ticket.contains('@') { "" } else { &repo };
        let parts = [&ticket, repo, self.pr, self.kind.word()];
        parts
            .iter()
            .filter(|part| !part.is_empty())
            .map(|part| part.replace([' ', '.', ':', '#'], "-"))
            .collect::<Vec<_>>()
            .join("-")
    }
}

/// Last line of a plan or build prompt: one refused command (a path outside its folders, say) ended a plan session that
/// took it for a shut shell (PRJ-1849, 2026-11-05).
const REFUSED: &str = "A refused shell command is one command, not a shut shell. Try the `prw` word, or the Read and Glob tools, before you stop.";

/// The model and the effort of a session; "" is Claude Code's own (no flag).
pub struct Model {
    pub name: String,
    pub effort: String,
}

pub struct Options {
    pub prompt: String,
    /// A file added to the session's system prompt (`--append-system-prompt-file`): the skills a ticket's start wrote.
    pub system: Option<PathBuf>,
    pub model: Model,
    pub words: Kind,
    pub folder: PathBuf,
}

impl Options {
    /// A session that runs alone on Opus ends its first prompt with Anthropic's standing paragraph (`keepgoing`), after
    /// a blank line.
    pub fn end_standing(&mut self, job: &Job) {
        if Nudges::stands(job, &self.model.name) {
            self.prompt.push('\n');
            self.prompt.push_str(keepgoing::STANDING);
            self.prompt.push('\n');
        }
    }

    /// Per kind: the row of Settings › Model per kind (`auto_review.models.<row>`, the keys the page saves) and what the
    /// first line of its prompt asks. A review reads; fix, conflict and check change the PR's worktree and stage; plan
    /// and build work on a ticket; a chat answers the maintainer.
    fn row_and_task(kind: Kind) -> (&'static str, &'static str) {
        match kind {
            Kind::Review => ("full", "review"),
            Kind::Fix => ("fix", "fix the findings and comments of"),
            Kind::Conflict => ("conflict", "solve the conflict with main of"),
            Kind::Check => ("checks", "fix the failing check of"),
            Kind::Plan => ("planning", "read and plan"),
            Kind::Build => ("building", "build"),
            Kind::Chat => ("chat", "answer the maintainer about"),
            Kind::Watch => ("watch", "look at"),
            Kind::Mine => unreachable!("your own session is not a job PR Watch starts"),
        }
    }

    /// The skills a ticket's plan or build session has from its first message: the `skills.md` its start wrote in the
    /// ticket's folder. A part in another repo (`<KEY>@<repo>`) has none of its own.
    fn skills_file(job: &Job, state_dir: &StateDir) -> Option<PathBuf> {
        let on_ticket = matches!(job.kind, Kind::Plan | Kind::Build) && !job.ticket.contains('@');
        let file = state_dir.ticket_work(job.ticket).join("skills.md");
        (on_ticket && !job.ticket.is_empty() && file.is_file()).then_some(file)
    }

    pub fn of(job: &Job, state_dir: &StateDir, id: &str) -> Options {
        let (row, task) = Self::row_and_task(job.kind);
        let (mut name, effort) = Settings::of(state_dir).model_of(row);
        // the judge of a stuck session is a cheap look (DECISIONS 2026-11-08): Sonnet, with no Settings row to change it
        if job.kind == Kind::Watch && name.is_empty() {
            name = "sonnet".into();
        }
        let subject = [job.pr_key(), job.ticket.to_string(), job.repo.to_string()]
            .into_iter()
            .find(|subject| !subject.is_empty())
            .unwrap_or_else(|| "the work PR Watch names".into());
        let skill = prw_guard::KindWords::skill_name(
            prw_guard::spec(job.kind)
                .skills
                .first()
                .copied()
                .unwrap_or("prw-writing-std"),
        );
        let mut prompt =
            format!("PR Watch started this session to {task} {subject}. Use the {skill} skill.\n");
        if !job.input.is_empty() {
            prompt.push_str(job.input);
            prompt.push('\n');
        }
        prompt.push('\n');
        prompt.push_str(&prw_guard::KindWords(job.kind).block());
        if job.kind.on_ticket() {
            prompt.push_str(REFUSED);
            prompt.push('\n');
        }
        Options {
            prompt,
            system: Self::skills_file(job, state_dir),
            model: Model { name, effort },
            words: job.kind,
            folder: job
                .folder
                .clone()
                .unwrap_or_else(|| state_dir.join("jobs").join(id)),
        }
    }
}

#[cfg(test)]
#[path = "tests/options.rs"]
mod tests;
