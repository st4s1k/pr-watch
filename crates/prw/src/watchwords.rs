//! `prw watch log|note|tell|close|resume <session>`: the words of the judge PR Watch wakes for a stuck session. It reads
//! the session's watch log (`log`), then asks for one move; the app makes it (prw-sessions' `judge`). A session that
//! is closed here sends its PR or its ticket's step to Your call, where both crates are in reach.
use std::path::Path;

use prw_core::session::Kind;
use prw_core::wire::{usage, Reply};
use prw_core::{clock, door, paths, store};
use prw_pr::engine::PR;
use prw_sessions::judge::{Judge, Resumed};
use prw_sessions::record::Record;
use prw_tickets::STEP_TABLE;

const USAGE: &str =
    "prw watch log <session>, prw watch note|tell|close <session> \"<text>\", prw watch resume <session>";

/// The state folder and the connection of one `prw watch` word.
struct Words<'a> {
    state_dir: &'a Path,
    conn: store::Connection,
}

impl Words<'_> {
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
    fn judges(&self, id: &str) -> Result<(), prw_core::wire::Failure> {
        let caller = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let judge = prw_sessions::record::get(&self.conn, &caller)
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

    fn run(&mut self, rest: &[&str]) -> Reply {
        let now = clock::now();
        if let [_, id, ..] = rest {
            self.judges(id)?;
        }
        match rest {
            ["log", id] => self.judge().log_text(id).map_err(usage),
            ["note", id, why @ ..] if !why.is_empty() => {
                self.judge().note(id, &why.join(" "), now).map_err(usage)?;
                Ok(format!("{id}: left as it is\n"))
            }
            ["tell", id, text @ ..] if !text.is_empty() => {
                self.judge().tell(id, &text.join(" "), now).map_err(usage)?;
                Ok(format!("{id}: told\n"))
            }
            ["resume", id] => match self.judge().resume(id, now).map_err(usage)? {
                Resumed::Again => Ok(format!("{id}: closed, started again\n")),
                Resumed::YourCall => {
                    let session = prw_sessions::record::get(&self.conn, id)
                        .map_err(usage)?
                        .ok_or_else(|| usage(format!("no session {id} is kept")))?;
                    let line = format!("{id} was stuck again after a restart: your call");
                    self.your_call(&session, &line);
                    Ok(format!("{id}: stuck again after a restart: Your call\n"))
                }
            },
            ["close", id, why @ ..] if !why.is_empty() => {
                let why = why.join(" ");
                let session = self.judge().close(id, &why, now).map_err(usage)?;
                self.your_call(&session, &format!("{id} was closed by the watch: {why}"));
                Ok(format!("{id}: closed, Your call\n"))
            }
            _ => Err(usage(USAGE)),
        }
    }
}

pub fn run(state_dir: &Path, rest: &[&str]) -> Reply {
    let conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    Words { state_dir, conn }.run(rest)
}
