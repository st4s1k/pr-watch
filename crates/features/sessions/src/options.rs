//! What a kind of session gives its launch, as one typed value: its prompt, its model, its word table and its folder.
//! Everything else is the same for every kind (`launch`). A difference between kinds is a row of a table here, with
//! its reason.
use std::path::PathBuf;

use prw_core::{paths, settings};
use prw_guard::Kind;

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
}

impl Job<'_> {
    /// `<repo>#<number>`, or empty when the job has no PR yet.
    pub fn pr_key(&self) -> String {
        match self.pr {
            "" => String::new(),
            pr => format!("{}#{pr}", self.repo),
        }
    }

    /// `<job>-<ticket>-<repo>-<pr>`: no PR yet, no PR part; no ticket, no ticket part. The ticket keeps its case. A
    /// part of a ticket in another repo (`<KEY>@<repo>`) names its repo once. A space, `.` or `:` becomes `-`: tmux
    /// refuses them in a name.
    pub fn name(&self) -> String {
        let repo = self.repo.to_lowercase();
        let ticket = self.ticket.replace('@', "-");
        let repo = if self.ticket.contains('@') { "" } else { &repo };
        let parts = [self.kind.spec().name, &ticket, repo, self.pr];
        parts
            .iter()
            .filter(|part| !part.is_empty())
            .map(|part| part.replace([' ', '.', ':'], "-"))
            .collect::<Vec<_>>()
            .join("-")
    }
}

/// Last line of a plan or build prompt: one refused command (a path outside its folders, say) ended a plan session that
/// took it for a shut shell (API-4849, 2026-11-05).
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
    }
}

/// The skills a ticket's plan or build session has from its first message: the `skills.md` its start wrote in the
/// ticket's folder. A part in another repo (`<KEY>@<repo>`) has none of its own.
fn skills_file(job: &Job, state_dir: &std::path::Path) -> Option<PathBuf> {
    let on_ticket = matches!(job.kind, Kind::Plan | Kind::Build) && !job.ticket.contains('@');
    let file = paths::ticket_work(state_dir, job.ticket).join("skills.md");
    (on_ticket && !job.ticket.is_empty() && file.is_file()).then_some(file)
}

pub fn of(job: &Job, state_dir: &std::path::Path, id: &str) -> Options {
    let (row, task) = row_and_task(job.kind);
    let (name, effort) = settings::model_of(state_dir, row);
    let subject = [job.pr_key(), job.ticket.to_string(), job.repo.to_string()]
        .into_iter()
        .find(|subject| !subject.is_empty())
        .unwrap_or_else(|| "the work PR Watch names".into());
    let skill = job
        .kind
        .spec()
        .skills
        .first()
        .copied()
        .unwrap_or("writing-std");
    let mut prompt =
        format!("PR Watch started this session to {task} {subject}. Use the {skill} skill.\n");
    if !job.input.is_empty() {
        prompt.push_str(job.input);
        prompt.push('\n');
    }
    prompt.push('\n');
    prompt.push_str(&prw_guard::block(job.kind));
    if job.kind.on_ticket() {
        prompt.push_str(REFUSED);
        prompt.push('\n');
    }
    Options {
        prompt,
        system: skills_file(job, state_dir),
        model: Model { name, effort },
        words: job.kind,
        folder: job
            .folder
            .clone()
            .unwrap_or_else(|| state_dir.join("jobs").join(id)),
    }
}
