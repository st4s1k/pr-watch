use std::path::{Path, PathBuf};

use prw_activity::sessionlog::SessionLog;
use prw_answers::refusal::Refusal;
use prw_answers::sessions::{ExportTarget, Exported};
use prw_core::cli::log::SessionLog as CliLog;
use prw_core::config::Settings;
use prw_core::open::Target;
use prw_sessions::record::Record;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::asked::Asked;

pub struct ExportPress;

impl ExportPress {
    pub fn export_typed(state_dir: &StateDir, target: &ExportTarget) -> Result<Exported, Refusal> {
        let file = Export::of(state_dir, target).write(clock::now())?;
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let shown = if Target(&file).reveal().is_ok() {
            ", shown".to_string()
        } else {
            format!(" in {}", file.parent().unwrap_or(&file).display())
        };
        let message = format!("Saved {}{shown}", name.unwrap_or_default());
        Ok(Exported {
            path: file,
            message,
        })
    }
}

fn place(session: &Record) -> String {
    match session.pr.parse::<PrKey>() {
        Ok(pr) => pr.shown(),
        Err(_) if !session.key.is_empty() => session.key.to_string(),
        Err(_) => session.id.to_string(),
    }
}

struct Export<'a> {
    state_dir: &'a StateDir,
    target: &'a ExportTarget,
}

impl<'a> Export<'a> {
    fn of(state_dir: &'a StateDir, target: &'a ExportTarget) -> Self {
        Self { state_dir, target }
    }

    fn facts_of(&self, session: &Record, now: i64) -> (String, Vec<(&'static str, String)>) {
        let url = session.pr.parse::<PrKey>().ok().and_then(|pr| {
            let repos = Settings::of(self.state_dir).watched();
            let one = repos.iter().find(|one| one.name.as_str() == pr.repo())?;
            Some(one.pr_url(pr.number()))
        });
        let mut kind = session.kind.word().chars();
        let title = format!(
            "{}{} session: {}",
            kind.next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            kind.as_str(),
            place(session)
        );
        let facts = vec![
            ("PR", url.unwrap_or_else(|| place(session))),
            ("Ticket", session.key.to_string()),
            (
                "Session",
                session
                    .conversation
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string),
            ),
            ("Started", clock::stamp(session.since)),
            ("Exported", clock::stamp(now)),
        ];
        (title, facts)
    }

    fn write(&self, now: i64) -> Result<PathBuf, Refusal> {
        let conn = Store::open_read(&self.state_dir.db())
            .map_err(|why| Refusal::failed(why.to_string()))?;
        let session = Asked::pick(&conn, self.target)?;
        let log = session
            .conversation
            .as_ref()
            .and_then(|id| CliLog::of(session.cli, Path::new(&session.folder), id))
            .ok_or_else(|| {
                Refusal::not_found(format!(
                    "{}: nothing to export: {} no longer has its session",
                    place(&session),
                    session.cli.name()
                ))
            })?;
        let (title, facts) = self.facts_of(&session, now);
        SessionLog {
            name: session.id.as_str(),
            cli: session.cli,
            log: log.path(),
            title: &title,
            facts: &facts,
        }
        .export(self.state_dir, now)
        .map_err(|why| Refusal::failed(format!("The export failed: {why}")))
    }
}
