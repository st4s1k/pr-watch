//! What a kind of session gives its launch, as one typed value: its prompt, its model, its word table and its folder.
//! Everything else is the same for every kind (`launch`). A difference between kinds is a row of a table here, with
//! its reason.
use prw_core::config::Settings;
use std::path::PathBuf;

use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;

use crate::keepgoing;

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
    /// ticket part. The ticket keeps its case. A part of a ticket in another repo (`<KEY>@<repo>`) names its repo once. A space, `.` or `:` becomes `-`: tmux
    /// refuses them in a name.
    pub fn name(&self) -> String {
        let repo = self.repo.to_lowercase();
        let ticket = self.ticket.replace('@', "-");
        let repo = if self.ticket.contains('@') { "" } else { &repo };
        let parts = [&ticket, repo, self.pr, self.kind.word()];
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
        Kind::Watch => ("watch", "look at the stuck session"),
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
    let (row, task) = row_and_task(job.kind);
    let (mut name, effort) = Settings::of(state_dir).model_of(row);
    // the judge of a stuck session is a cheap look (DECISIONS 2026-11-08): Sonnet, with no Settings row to change it
    if job.kind == Kind::Watch && name.is_empty() {
        name = "sonnet".into();
    }
    let subject = [job.pr_key(), job.ticket.to_string(), job.repo.to_string()]
        .into_iter()
        .find(|subject| !subject.is_empty())
        .unwrap_or_else(|| "the work PR Watch names".into());
    let skill = prw_guard::skill_name(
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

impl Options {
    /// A session that runs alone on Opus ends its first prompt with Anthropic's standing paragraph (`keepgoing`), after
    /// a blank line.
    pub fn end_standing(&mut self, job: &Job) {
        if keepgoing::stands(job, &self.model.name) {
            self.prompt.push('\n');
            self.prompt.push_str(keepgoing::STANDING);
            self.prompt.push('\n');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_with_no_pr_yet_has_no_pr_key() {
        let job = |pr| Job {
            kind: Kind::Build,
            repo: "acme-orders",
            pr,
            ticket: "SHOP-12",
            folder: None,
            input: "",
            short: false,
        };
        assert_eq!(job("").pr_key(), "");
        assert_eq!(job("171").pr_key(), "acme-orders#171");
    }

    fn name(kind: Kind, ticket: &str, repo: &str, pr: &str) -> String {
        Job {
            kind,
            repo,
            pr,
            ticket,
            folder: None,
            input: "",
            short: false,
        }
        .name()
    }

    #[test]
    fn a_fix_is_named_ticket_repo_pr_stage() {
        assert_eq!(
            name(Kind::Fix, "API-4790", "accounts", "171"),
            "API-4790-accounts-171-fix"
        );
    }

    #[test]
    fn a_review_is_named_ticket_repo_pr_stage() {
        assert_eq!(
            name(Kind::Review, "API-4791", "accounts", "172"),
            "API-4791-accounts-172-review"
        );
    }

    #[test]
    fn a_conflict_is_named_ticket_repo_pr_stage() {
        assert_eq!(
            name(Kind::Conflict, "API-4791", "accounts", "172"),
            "API-4791-accounts-172-conflict"
        );
    }

    #[test]
    fn a_check_is_named_ticket_repo_pr_stage() {
        assert_eq!(
            name(Kind::Check, "ORD-5", "orders", "167"),
            "ORD-5-orders-167-check"
        );
    }

    #[test]
    fn a_plan_has_no_pr_part() {
        assert_eq!(
            name(Kind::Plan, "API-4934", "trading", ""),
            "API-4934-trading-plan"
        );
    }

    #[test]
    fn a_build_is_named_like_its_plan_with_its_own_stage() {
        assert_eq!(
            name(Kind::Build, "API-4934", "trading", ""),
            "API-4934-trading-build"
        );
    }

    #[test]
    fn a_plan_with_no_repo_yet_has_no_repo_part() {
        assert_eq!(name(Kind::Plan, "API-4843", "", ""), "API-4843-plan");
    }

    #[test]
    fn a_review_with_no_ticket_has_no_ticket_part() {
        assert_eq!(
            name(Kind::Review, "", "accounts", "175"),
            "accounts-175-review"
        );
    }

    #[test]
    fn a_chat_is_named_by_its_id() {
        assert_eq!(name(Kind::Chat, "69a79bad", "", ""), "69a79bad-chat");
    }

    #[test]
    fn a_repo_with_a_dot_or_capitals_is_lowered_and_dashed() {
        assert_eq!(
            name(Kind::Review, "API-4790", "acme.Svc", "171"),
            "API-4790-acme-svc-171-review"
        );
    }

    #[test]
    fn a_part_of_a_ticket_in_another_repo_names_its_repo_once() {
        assert_eq!(
            name(Kind::Build, "API-4934@trading", "trading", ""),
            "API-4934-trading-build"
        );
    }

    fn options(prompt: &str, model: &str) -> Options {
        Options {
            prompt: prompt.into(),
            system: None,
            model: Model {
                name: model.into(),
                effort: String::new(),
            },
            words: Kind::Review,
            folder: PathBuf::new(),
        }
    }

    fn job(kind: Kind, short: bool) -> Job<'static> {
        Job {
            kind,
            repo: "orders",
            pr: "201",
            ticket: "",
            folder: None,
            input: "",
            short,
        }
    }

    #[test]
    fn the_standing_paragraph_ends_a_review_s_first_prompt_on_opus() {
        for kind in [Kind::Review, Kind::Plan, Kind::Build] {
            let mut ready = options(
                "first line\n\nthe words\nA refused shell command.\n",
                "opus",
            );
            ready.end_standing(&job(kind, false));
            let expected = format!(
                "first line\n\nthe words\nA refused shell command.\n\n{}\n",
                keepgoing::STANDING
            );
            assert_eq!(ready.prompt, expected, "{kind:?}");
        }
    }

    #[test]
    fn none_on_sonnet_or_for_a_short_pass_or_a_fix() {
        let mut sonnet = options("words\n", "sonnet");
        sonnet.end_standing(&job(Kind::Review, false));
        assert_eq!(sonnet.prompt, "words\n");
        let mut short = options("words\n", "opus");
        short.end_standing(&job(Kind::Review, true));
        assert_eq!(short.prompt, "words\n");
        let mut fix = options("words\n", "opus");
        fix.end_standing(&job(Kind::Fix, false));
        assert_eq!(fix.prompt, "words\n");
    }
}
