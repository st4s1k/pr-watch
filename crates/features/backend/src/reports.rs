use prw_activity::logs::Ask;
use prw_activity::sheet::Sheet;
use prw_answers::activity::{ActivityAnswer, ActivityAsk, ActivityKind, ModelLine};
use prw_answers::errors::{Acknowledge, ErrorsAnswer, ErrorsPanel, Summary};
use prw_answers::health::HealthReport;
use prw_answers::logs::{LogsAnswer, LogsAsk};
use prw_answers::refusal::Refusal;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_errors::Record;
use prw_sessions::learned::LearnedRules;
use prw_store::registry::Registry;
use prw_store::store::{Db, SqlResult, Store};
use prw_store::DbChange;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::error::Read;
use crate::learnedwrite::{LearnedEdit, LearnedWrite};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct Reports;

impl Reports {
    fn panel_typed(state_dir: &StateDir, message: Option<String>) -> Result<ErrorsPanel, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let records = prw_errors::Record::list(&conn, true)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        let (open, worst) = prw_errors::Record::summary(&records);
        let now = clock::now();
        let errors = records.iter().map(|record| record.row(now)).collect();
        Ok(ErrorsPanel {
            ok: true,
            message,
            answer: ErrorsAnswer {
                summary: Summary {
                    open,
                    worst: worst.map(String::from),
                },
                errors,
            },
            path: state_dir.db().display().to_string(),
        })
    }

    pub fn errors_typed(state_dir: &StateDir) -> Result<ErrorsPanel, Refusal> {
        Self::panel_typed(state_dir, None)
    }

    pub fn summary_typed(
        state_dir: &StateDir,
        runtime: Option<&AppRuntime>,
    ) -> Result<Summary, Refusal> {
        if let Some(slice) = runtime.and_then(|rt| rt.slices.load().errors.clone()) {
            return Ok(slice.errors);
        }
        Self::errors_typed(state_dir).map(|panel| panel.answer.summary)
    }

    pub fn acknowledge_typed(
        runtime: &AppRuntime,
        which: &Acknowledge,
    ) -> Result<ErrorsPanel, Refusal> {
        let ids = match which {
            Acknowledge::All => None,
            Acknowledge::These(ids) => Some(ids.clone()),
        };
        let done = runtime
            .write_blocking(Acknowledged { ids })
            .map_err(|why| Refusal::failed(why.to_string()))?
            .map_err(|why| Refusal::failed(why.to_string()))?;
        runtime.nudge();
        let message = match done {
            0 => "Nothing to acknowledge".to_string(),
            1 => "Acknowledged 1 error".to_string(),
            count => format!("Acknowledged {count} errors"),
        };
        Self::panel_typed(&runtime.state_dir, Some(message))
    }

    pub fn health_typed(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        fresh: bool,
    ) -> HealthReport {
        if fresh {
            Providers::look_again();
        }
        prw_health::Health::answer_typed(
            state_dir,
            registry,
            parts.host_or(),
            parts.sessions(),
            |dir| {
                prw_updates::Updates::of(
                    dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .failure()
            },
            fresh,
        )
    }

    pub(crate) fn activity_query(
        state_dir: &StateDir,
        kind: &str,
        repo: &str,
        page: &str,
    ) -> ActivityAnswer {
        let now = clock::now();
        let used = Providers::new(state_dir).used_clis();
        let repos = Settings::of(state_dir).watched();
        let learned = LearnedRules::activity_rows_typed(state_dir, &repos);
        let mut sheet = Sheet { kind, repo, page }.answer_typed(state_dir, now, &learned);
        sheet.models = Self::models_of_week(state_dir, now, &used);
        sheet.has_claude = used.contains(&Cli::Claude);
        sheet
    }

    pub fn activity_typed(state_dir: &StateDir, ask: &ActivityAsk) -> ActivityAnswer {
        Self::activity_query(
            state_dir,
            ask.kind.map_or("", ActivityKind::key),
            ask.repo.as_deref().unwrap_or(""),
            &ask.page.to_string(),
        )
    }

    fn apply_learned(
        runtime: &AppRuntime,
        rev_id: &str,
        build: impl FnOnce(String) -> LearnedEdit,
        words: &str,
        empty_words: Option<&str>,
    ) -> Result<String, Refusal> {
        let rev_id = rev_id.trim().to_string();
        if rev_id.is_empty() {
            return Err(Refusal::bad_input("rev_id is required"));
        }
        match runtime.write_blocking(LearnedWrite {
            state_dir: runtime.state_dir.clone(),
            edit: build(rev_id),
        }) {
            Ok(Ok(value)) => {
                runtime.nudge();
                Ok(match (value, empty_words) {
                    (None, Some(alt)) => alt.into(),
                    _ => words.into(),
                })
            }
            Ok(Err(why)) => Err(Refusal::bad_input(why.line)),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    pub fn learned_undo_typed(runtime: &AppRuntime, rev_id: &str) -> Result<String, Refusal> {
        Self::apply_learned(
            runtime,
            rev_id,
            |id| LearnedEdit::Undo { rev_id: id },
            "Undid learned rule change.",
            None,
        )
    }

    pub fn learned_promote_typed(
        runtime: &AppRuntime,
        rev_id: &str,
        accept: bool,
    ) -> Result<String, Refusal> {
        Self::apply_learned(
            runtime,
            rev_id,
            |id| LearnedEdit::Promote { rev_id: id, accept },
            "Moved rule to Every repo.",
            Some("Dismissed."),
        )
    }

    fn models_of_week(state_dir: &StateDir, now: i64, allowed: &[Cli]) -> Vec<ModelLine> {
        let passes = Store::open_read(&state_dir.db())
            .ok()
            .and_then(|conn| prw_sessions::usage::SessionUsage::passes(&conn).ok())
            .unwrap_or_default();
        prw_usage::week::Group::lines_typed(&passes, now, allowed)
    }

    pub(crate) fn logs_sheet_ask(state_dir: &StateDir, ask: &Ask) -> Result<LogsAnswer, Refusal> {
        let conn = Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        ask.answer_typed(state_dir, &conn, clock::now())
            .map_err(Read::from)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn logs_sheet_typed(state_dir: &StateDir, ask: &LogsAsk) -> Result<LogsAnswer, Refusal> {
        Self::logs_sheet_ask(state_dir, &Ask::of_typed(ask))
    }
}

struct Acknowledged {
    ids: Option<Vec<String>>,
}

impl DbChange for Acknowledged {
    type Answer = SqlResult<usize>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Record::acknowledge(db, self.ids.as_deref(), clock::now())
    }
}
