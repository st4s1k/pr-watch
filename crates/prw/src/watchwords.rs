//! `prw watch log|note|tell|close|resume <session>`: the words of the judge PR Watch wakes for a stuck session. It reads
//! the session's watch log (`log`), then asks for one move; the app makes it (prw-sessions' `judge`). A session that
//! is closed here sends its PR or its ticket's step to Your call, where both crates are in reach. The call is parsed
//! in prw-core (`Watch`).

use prw_core::action::{Parsed, Watch, WatchMove};
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure, Reply};
use prw_core::{clock, door, store};
use prw_pr::engine::PR;
use prw_sessions::judge::{Judge, Resumed};
use prw_sessions::record::Record;
use prw_tickets::STEP_TABLE;

use crate::app::App;

/// The state folder and the connection of one `prw watch` word.
pub struct WatchWords<'a> {
    state_dir: &'a StateDir,
    conn: store::Connection,
}

impl WatchWords<'_> {
    /// The words over `app`'s state folder and its database, opened.
    pub fn of(app: &App) -> Result<WatchWords<'_>, Failure> {
        Ok(WatchWords {
            state_dir: app.state_dir(),
            conn: app.open()?,
        })
    }

    /// Parks what the closed session worked on: its ticket's step (a plan or build), else its PR (a review only reads,
    /// its pass ends by itself), with `line` as the why.
    fn your_call(&mut self, session: &Record, line: &str) {
        let target = if session.kind.on_ticket() && !session.key.is_empty() {
            Some((STEP_TABLE, session.key.as_str()))
        } else if !session.pr.is_empty() && session.kind != Kind::Review {
            Some((PR, session.pr.as_str()))
        } else {
            None
        };
        if let Some((table, key)) = target {
            let _ = door::park(&mut self.conn, table, key, line);
        }
    }

    /// A judge looks at the one session it was woken for (its key), nobody else's.
    fn judges(&self, id: &str) -> Result<(), Failure> {
        let caller = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let judge = prw_sessions::record::Record::get(&self.conn, &caller)
            .ok()
            .flatten();
        match judge {
            Some(judge) if judge.kind == Kind::Watch && judge.key != id => Err(usage(format!(
                "{caller} was started to look at {}, not {id}",
                judge.key
            ))),
            Some(_) | None => Ok(()),
        }
    }

    fn judge(&mut self) -> Judge<'_> {
        Judge {
            state_dir: self.state_dir,
            conn: &mut self.conn,
        }
    }

    /// A call in a wrong shape says its line once the judge is checked against the session it names.
    pub fn run(&mut self, said: Parsed<Watch>) -> Reply {
        let now = clock::now();
        let Watch { id, asks } = said?;
        self.judges(id)?;
        match asks? {
            WatchMove::Log => self.judge().log_text(id).map_err(usage),
            WatchMove::Note(why) => {
                self.judge().note(id, &why.join(" "), now).map_err(usage)?;
                Ok(format!("{id}: left as it is\n"))
            }
            WatchMove::Tell(text) => {
                self.judge().tell(id, &text.join(" "), now).map_err(usage)?;
                Ok(format!("{id}: told\n"))
            }
            WatchMove::Resume => match self.judge().resume(id, now).map_err(usage)? {
                Resumed::Again => Ok(format!("{id}: closed, started again\n")),
                Resumed::YourCall => {
                    let session = prw_sessions::record::Record::get(&self.conn, id)
                        .map_err(usage)?
                        .ok_or_else(|| usage(format!("no session {id} is kept")))?;
                    let line = format!("{id} was stuck again after a restart: your call");
                    self.your_call(&session, &line);
                    Ok(format!("{id}: stuck again after a restart: Your call\n"))
                }
            },
            WatchMove::Close(why) => {
                let why = why.join(" ");
                let session = self.judge().close(id, &why, now).map_err(usage)?;
                self.your_call(&session, &format!("{id} was closed by the watch: {why}"));
                Ok(format!("{id}: closed, Your call\n"))
            }
        }
    }
}
