use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_types::chatid::ChatId;
use std::path::PathBuf;

use prw_core::session::Kind;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;
use rusqlite::types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::keepgoing::{self, Nudges};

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

#[derive(Default)]
pub struct Job<'a> {
    pub kind: Kind,
    pub repo: &'a str,
    pub pr: &'a str,
    pub ticket: &'a str,
    pub folder: Option<PathBuf>,
    pub input: &'a str,
    pub short: bool,
    pub pass: Pass,
    pub model: Option<Model>,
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

    pub fn name(&self) -> String {
        let repo = self.repo.to_lowercase();
        let ticket = self.ticket.replace('@', "-");
        let repo = if self.ticket.contains('@') { "" } else { &repo };
        let parts = [&ticket, repo, self.pr, self.stage()];
        parts
            .iter()
            .filter(|part| !part.is_empty())
            .map(|part| part.replace([' ', '.', ':', '#'], "-"))
            .collect::<Vec<_>>()
            .join("-")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub name: String,
    pub effort: String,
}

pub struct Options {
    pub prompt: String,
    pub system: Option<PathBuf>,
    pub model: Model,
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
            Kind::Fix => ("fix", "fix the findings and comments of"),
            Kind::Conflict => ("conflict", "solve the conflict with main of"),
            Kind::Check => ("checks", "fix the failing check of"),
            Kind::Plan => ("planning", "read and plan"),
            Kind::Build => ("building", "build"),
            Kind::Local => ("local", "do the part by hand of"),
            Kind::Chat => ("chat", ""),
            Kind::Watch => ("watch", "look at"),
            Kind::Mine => unreachable!("your own session is not a job PR Watch starts"),
        }
    }

    fn skills_file(job: &Job, state_dir: &StateDir) -> Option<PathBuf> {
        if !matches!(job.kind, Kind::Plan | Kind::Build | Kind::Local) {
            return None;
        }
        let (ticket, repo) = TicketKey::parse_unit(job.ticket).ok()?;
        let file = state_dir.ticket_work(&ticket).join("skills.md");
        (repo.is_none() && file.is_file()).then_some(file)
    }

    fn first_prompt(job: &Job, task: &str, cli: Cli) -> String {
        let subject = [job.pr_key(), job.ticket.to_string(), job.repo.to_string()]
            .into_iter()
            .find(|subject| !subject.is_empty())
            .unwrap_or_else(|| "the work PR Watch names".into());
        let skill = cli.provider().info().skill_name(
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
            prompt.push_str(cli.provider().info().refused_words);
            prompt.push('\n');
        }
        prompt
    }

    pub fn model(job: &Job, settings: &Settings, cli: Cli, state_dir: &StateDir) -> Model {
        let (row, _) = Self::row_and_task(job.kind, job.pass);
        let (name, effort) = settings.model_of(cli, row);
        let (mut name, mut effort) = Models::of(cli, state_dir).kept(&name, &effort);
        let default = cli.provider().info().default_for(row);
        if name.is_empty() {
            name = default.model.to_string();
        }
        if effort.is_empty() {
            effort = default.effort.to_string();
        }
        Model { name, effort }
    }

    fn take(model: &mut Model, state_dir: &StateDir, cli: Cli, name: &str, effort: &str) {
        let models = Models::of(cli, state_dir);
        let (name, effort) = if name.is_empty() {
            (String::new(), models.kept(&model.name, effort).1)
        } else {
            models.kept(name, effort)
        };
        if !name.is_empty() {
            model.name = name;
        }
        if !effort.is_empty() {
            model.effort = effort;
        }
    }

    pub fn chosen(job: &Job, state_dir: &StateDir, pick: &Pick) -> Model {
        let mut model = Self::model(job, &Settings::of(state_dir), pick.cli, state_dir);
        Self::take(&mut model, state_dir, pick.cli, &pick.model, &pick.effort);
        if let Some(own) = &job.model {
            Self::take(&mut model, state_dir, pick.cli, &own.name, &own.effort);
        }
        model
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
            system: Self::skills_file(job, state_dir),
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
