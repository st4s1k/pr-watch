use prw_action::action::TicketButton;
use prw_answers::refusal::Refusal;
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_answers::tickets::{
    ClaimQuestion, Comments, StatusesAnswer, TicketGroupsAnswer, TicketPress, TicketPressOutcome,
    TicketPressRefusal, Tickets,
};
use prw_core::log::OrLog;
use prw_store::power::Power;
use prw_store::store::{Db, Store};
use prw_store::DbChange;
use prw_types::statedir::StateDir;
use prw_types::{clock, StateVersion};
use serde_json::json;

use crate::lane::RuntimeLane;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct TicketRoutes;

impl TicketRoutes {
    pub fn tab_typed(state_dir: &StateDir, parts: &dyn BackendParts) -> Result<Tickets, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let tickets = prw_tickets::Tab::tickets(state_dir, &conn, parts.board())
            .map_err(|why| Refusal::failed(why.to_string()))?;
        Ok(Tickets {
            checking: Power::of(state_dir).checking(clock::now()),
            ..tickets
        })
    }

    fn reading<'a>(
        parts: &'a dyn BackendParts,
        state_dir: &'a StateDir,
    ) -> prw_tickets::TicketRun<'a> {
        prw_tickets::TicketRun {
            git: None,
            branches: None,
            reads: None,
            ..parts.ticket_run(state_dir, None)
        }
    }

    pub fn tab_read_typed(runtime: &AppRuntime, now: bool) -> Result<Tickets, Refusal> {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "jira",
            part = "tab_read"
        )
        .entered();
        let clock_now = clock::now();
        let kept = runtime
            .reader()
            .map(|conn| prw_tickets::Check::read_kept(&conn))
            .unwrap_or_default();
        if now || !prw_tickets::Check::is_young(&kept, clock_now) {
            let run = Self::reading(&*runtime.parts, &runtime.state_dir);
            let check = prw_tickets::Check {
                run: &run,
                now: clock_now,
            };
            if let Some(fetched) = check.fetch_now(kept, runtime.parts.board()) {
                let got = TicketsFetched {
                    state_dir: runtime.state_dir.clone(),
                    now: clock_now,
                    fetched,
                };
                if !runtime.is_stopped() {
                    if let Err(err) = runtime.write_blocking_quiet(got) {
                        if !runtime.is_stopped() {
                            Err::<(), _>(err).or_log("apply fetched tickets");
                        }
                    }
                }
            }
        }
        if now {
            runtime.nudge();
        }
        Self::tab_typed(&runtime.state_dir, &*runtime.parts)
    }

    pub fn moves_read_only_typed(state_dir: &StateDir) -> Result<StatusesAnswer, Refusal> {
        let mut conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let value = prw_tickets::Statuses {
            state_dir,
            board: None,
        }
        .shown(&mut conn, false);
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn moves_typed(runtime: &AppRuntime, fresh: bool) -> Result<StatusesAnswer, Refusal> {
        let board = runtime.parts.board();
        let statuses = prw_tickets::Statuses {
            state_dir: &runtime.state_dir,
            board: board.signed_in().then_some(board),
        };
        let value = statuses
            .shown_in(&RuntimeLane(runtime), fresh)
            .map_err(|why| Refusal::failed(why.to_string()))?;
        if fresh {
            runtime.nudge();
        }
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn groups_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        asked: &[&str],
    ) -> Result<TicketGroupsAnswer, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let value = prw_tickets::Tab::groups_of(state_dir, &conn, parts.board(), asked);
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn comments_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        key: &str,
    ) -> Result<Comments, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let (code, value) = prw_tickets::Comments {
            key,
            board: parts.board().ready(),
        }
        .listed(&conn);
        if code >= 400 {
            return Err(Refusal::from_reply(code, &value));
        }
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn pictures_typed(
        parts: &dyn BackendParts,
        key: &str,
    ) -> Result<Vec<TicketPicture>, Refusal> {
        Self::pictures(parts)
            .listed(key)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn picture_typed(
        parts: &dyn BackendParts,
        id: &str,
        size: PictureSize,
    ) -> Result<Vec<u8>, Refusal> {
        Self::pictures(parts)
            .bytes(id, size)
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    fn pictures(parts: &dyn BackendParts) -> prw_tickets::Pictures<'_> {
        prw_tickets::Pictures {
            board: parts.board().ready(),
        }
    }

    pub fn claim_ask_typed(state_dir: &StateDir, key: &str) -> Result<ClaimQuestion, Refusal> {
        let conn =
            Store::open_read(&state_dir.db()).map_err(|why| Refusal::failed(why.to_string()))?;
        let value = prw_tickets::ClaimAsk::of(&conn, key)
            .map_err(|why| Refusal::bad_input(why.to_string()))?;
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn press_typed(
        runtime: &AppRuntime,
        button: TicketButton<'_>,
        version: Option<StateVersion>,
    ) -> Result<TicketPressOutcome, TicketPressRefusal> {
        let key = button.key().to_string();
        let word = button.word().as_str();
        let _guard = if key.is_empty() {
            None
        } else {
            match runtime.inflight.try_enter(&key) {
                Some(guard) => Some(guard),
                None => {
                    return Err(TicketPressRefusal {
                        refusal: Refusal::conflict(format!("{key}: already running")),
                        answer: Box::new(
                            Self::tab_typed(&runtime.state_dir, &*runtime.parts)
                                .unwrap_or_default(),
                        ),
                    });
                }
            }
        };
        let run = runtime.parts.ticket_run(&runtime.state_dir, None);
        let outcome = prw_tickets::Press {
            run: &run,
            reg: &runtime.registry,
            now: clock::now(),
        }
        .run_in(
            &RuntimeLane(runtime),
            runtime.parts.board(),
            button,
            version,
        );
        let answer = Self::tab_typed(&runtime.state_dir, &*runtime.parts).unwrap_or_default();
        match outcome {
            Ok(message) => {
                runtime.nudge();
                Ok(TicketPressOutcome { message, answer })
            }
            Err(why) => {
                let line = why.to_string();
                prw_core::log::action(&format!("tickets: {key} {word} refused: {line}"));
                let refusal = if matches!(why, prw_tickets::Error::Stale) {
                    Refusal::conflict(line)
                } else {
                    Refusal::bad_input(line)
                };
                Err(TicketPressRefusal {
                    refusal,
                    answer: Box::new(answer),
                })
            }
        }
    }

    pub fn press_ui_typed(
        runtime: &AppRuntime,
        key: &str,
        version: Option<StateVersion>,
        press: &TicketPress,
    ) -> Result<String, Refusal> {
        let asked;
        let button = match press {
            TicketPress::Stop => TicketButton::Stop(key),
            TicketPress::Start { full } => TicketButton::Start { key, full: *full },
            TicketPress::Unclaim => TicketButton::Unclaim(key),
            TicketPress::Mine => TicketButton::Mine(key),
            TicketPress::Unblock => TicketButton::Unblock(key),
            TicketPress::JiraMove { point, yes } => TicketButton::JiraMove {
                key,
                point,
                yes: *yes,
            },
            TicketPress::Auto { on } => TicketButton::Auto { key, on: *on },
            TicketPress::Build => TicketButton::Build(key),
            TicketPress::Answer { text } => TicketButton::Answer { key, text },
            TicketPress::Choose {
                id,
                question,
                choice,
            } => {
                asked = json!({"id": id, "question": question, "choice": choice});
                TicketButton::Choose { key, asked }
            }
            TicketPress::Steps { does, step } => TicketButton::Steps { key, does, step },
            TicketPress::QuestionDismiss { id } => TicketButton::QuestionDismiss { key, id },
            TicketPress::Mark { marks } => TicketButton::Mark {
                key,
                marks: marks.clone(),
            },
        };
        Self::press_typed(runtime, button, version)
            .map(|outcome| outcome.message)
            .map_err(|err| err.refusal)
    }
}

struct TicketsFetched {
    state_dir: StateDir,
    now: i64,
    fetched: prw_tickets::Fetched,
}

impl DbChange for TicketsFetched {
    type Answer = ();

    fn apply(self, db: &mut Db) {
        prw_tickets::Check::apply_fetched_at(&self.state_dir, self.now, db, self.fetched);
    }
}

#[cfg(test)]
#[path = "tests/tickets.rs"]
mod tests;
