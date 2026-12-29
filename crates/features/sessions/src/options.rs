use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::runson::RunsOn;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_types::chatid::ChatId;
use std::path::PathBuf;

use prw_core::session::Kind;
use prw_types::prkey::PrKey;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use rusqlite::types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::compose::Compose;
use crate::keepgoing::{self, Nudges};
use crate::listfault::ListFault;
use crate::InstructionsError;
use prw_guard::StepKind;

const PAGE: &str = "Your step's page is in your system prompt: follow it.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pass {
    #[default]
    Full,
    Recheck,
    MineFirst,
    MineRecheck,
    Description,
}

impl Pass {
    const ALL: [Pass; 5] = [
        Pass::Full,
        Pass::Recheck,
        Pass::MineFirst,
        Pass::MineRecheck,
        Pass::Description,
    ];

    pub fn row(self) -> &'static str {
        match self {
            Pass::Full => "full",
            Pass::Recheck => "recheck",
            Pass::MineFirst => "mine_first",
            Pass::MineRecheck => "mine_recheck",
            Pass::Description => "description",
        }
    }

    pub fn mine(self) -> bool {
        matches!(
            self,
            Pass::MineFirst | Pass::MineRecheck | Pass::Description
        )
    }
}

impl ToSql for Pass {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.row().into())
    }
}

impl FromSql for Pass {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let row = value.as_str()?;
        let kept = Self::ALL.into_iter().find(|pass| pass.row() == row);
        Ok(kept.unwrap_or_default())
    }
}

#[derive(Clone, Default)]
pub struct Job<'a> {
    pub kind: Kind,
    pub repo: &'a str,
    pub pr: &'a str,
    pub ticket: &'a str,
    pub folder: Option<PathBuf>,
    pub input: &'a str,
    pub short: bool,
    pub pass: Pass,
    pub model: Option<RunsOn>,
}

impl Job<'_> {
    pub fn pr_key(&self) -> String {
        self.repo
            .parse()
            .ok()
            .zip(self.pr.parse().ok())
            .map_or(String::new(), |(repo, pr)| PrKey::new(repo, pr).to_string())
    }

    fn stage(&self) -> &'static str {
        if self.kind != Kind::Chat {
            return self.kind.word();
        }
        if !self.pr.is_empty() {
            "pr-chat"
        } else if !self.ticket.is_empty() && ChatId::parse(self.ticket).is_none() {
            "ticket-chat"
        } else {
            "chat"
        }
    }

    pub fn step(&self) -> Option<StepKind> {
        StepKind::of(self.kind, self.pass.mine())
    }

    fn compose<'a>(&'a self, state_dir: &'a StateDir) -> Option<Compose<'a>> {
        self.step().map(|step| Compose {
            state_dir,
            kind: self.kind,
            step,
            repo: self.repo,
        })
    }

    pub fn ready(&self, state_dir: &StateDir) -> Result<(), InstructionsError> {
        self.compose(state_dir).map_or(Ok(()), |compose| {
            ListFault { state_dir }.follow(compose.page(None)).map(drop)
        })
    }

    pub fn page(&self, state_dir: &StateDir) -> Result<Option<PathBuf>, InstructionsError> {
        self.compose(state_dir)
            .map(|compose| ListFault { state_dir }.follow(compose.write()))
            .transpose()
    }

    pub fn name(&self) -> String {
        let ticket = self.ticket.replace('@', "-");
        let repo = if self.ticket.contains('@') {
            ""
        } else {
            self.repo
        };
        let mut parts = vec![
            SessionId::part(&ticket),
            SessionId::repo_part(repo),
            SessionId::part(self.pr),
            SessionId::part(self.stage()),
        ];
        parts.retain(|part| !part.is_empty());
        parts.join("-")
    }
}

pub struct Options {
    pub prompt: String,
    pub system: Option<PathBuf>,
    pub model: RunsOn,
    pub words: Kind,
    pub folder: PathBuf,
}

impl Options {
    pub fn end_standing(&mut self, job: &Job) {
        if Nudges::stands(job, &self.model.name) {
            self.prompt.push('\n');
            self.prompt.push_str(keepgoing::STANDING);
            self.prompt.push('\n');
        }
    }

    fn row_and_task(kind: Kind, pass: Pass) -> (&'static str, &'static str) {
        match kind {
            Kind::Review => (pass.row(), "review"),
            Kind::Fix => (kind.model_row(), "fix the findings and comments of"),
            Kind::Conflict => (kind.model_row(), "solve the conflict with main of"),
            Kind::Check => (kind.model_row(), "fix the failing check of"),
            Kind::Plan => (kind.model_row(), "read and plan"),
            Kind::Build => (kind.model_row(), "build"),
            Kind::Local => (kind.model_row(), "do the part by hand of"),
            Kind::Chat => (kind.model_row(), ""),
            Kind::Watch => (kind.model_row(), "look at"),
            Kind::Mine => unreachable!("your own session is not a job PR Watch starts"),
        }
    }

    fn first_prompt(job: &Job, task: &str, cli: Cli) -> String {
        let subject = [job.pr_key(), job.ticket.to_string(), job.repo.to_string()]
            .into_iter()
            .find(|subject| !subject.is_empty())
            .unwrap_or_else(|| "the work PR Watch names".into());
        let mut prompt = format!("PR Watch started this session to {task} {subject}. ");
        if job.step().is_some() {
            prompt.push_str(PAGE);
        } else {
            let skill = cli.provider().info().skill_name(
                prw_guard::spec(job.kind)
                    .skills
                    .first()
                    .copied()
                    .unwrap_or("prw-writing-std"),
            );
            prompt.push_str("Use the ");
            prompt.push_str(&skill);
            prompt.push_str(" skill.");
        }
        prompt.push('\n');
        if !job.input.is_empty() {
            prompt.push_str(job.input);
            prompt.push('\n');
        }
        prompt.push('\n');
        prompt.push_str(&prw_guard::KindWords(job.kind).block());
        if job.kind.on_ticket() {
            prompt.push_str(&cli.provider().info().refused_line(job.kind.binary()));
            prompt.push('\n');
        }
        prompt
    }

    pub fn model(job: &Job, settings: &Settings, cli: Cli, state_dir: &StateDir) -> RunsOn {
        let (row, _) = Self::row_and_task(job.kind, job.pass);
        Pick::plain(cli).runs_on(settings, state_dir, row)
    }

    pub fn chosen(job: &Job, state_dir: &StateDir, pick: &Pick) -> RunsOn {
        let (row, _) = Self::row_and_task(job.kind, job.pass);
        let mut chosen = pick.runs_on(&Settings::of(state_dir), state_dir, row);
        if let Some(own) = &job.model {
            chosen =
                Models::of(pick.cli, state_dir).over(chosen, &own.name, &own.effort, &own.executor);
        }
        chosen
    }

    pub fn of(job: &Job, state_dir: &StateDir, id: &str, pick: &Pick) -> Options {
        let (_, task) = Self::row_and_task(job.kind, job.pass);
        let prompt = if job.kind == Kind::Chat {
            job.input.to_string()
        } else {
            Self::first_prompt(job, task, pick.cli)
        };
        let model = Self::chosen(job, state_dir, pick);
        Options {
            prompt,
            system: None,
            model,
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
