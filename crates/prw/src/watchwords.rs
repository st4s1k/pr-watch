//! `prw watch log|note|tell|close|resume <session>` and `prw watch log|note|your-call|unblock|give-up-rebase|review
//! <key>`: the words of the judge PR Watch wakes for a stuck session or key. It reads the watch log (`log`), then asks
//! for one move; the app makes it (prw-sessions' `judge` for a session, the rebase and review crates for a key). A
//! session that is closed here sends its PR or its ticket's step to Your call, where all the crates are in reach, and
//! the watch parks nothing: a PR goes to Your call through the door, as the app's own move. The call is parsed in
//! prw-core (`Watch`).

use prw_core::action::{Parsed, Watch, WatchMove};
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure, Reply};
use prw_core::{clock, door, log, pass::Pass, store};
use prw_fix::unblocked::Blocked;
use prw_pr::engine::PR;
use prw_pr::pr::Pr;
use prw_pr::reread::Reread;
use prw_push::yourcall::YourCall;
use prw_rebase::Worktree;
use prw_reviews::Press;
use prw_sessions::judge::{Judge, Resumed};
use prw_sessions::record::Record;
use prw_tickets::STEP_TABLE;

use crate::app::App;

/// The words the judge takes on a key, besides `log`, per table.
const STEP_WORDS: &str = "log, note and your-call";
const PR_WORDS: &str = "log, note, your-call, unblock, give-up-rebase and review";

/// The state folder and the connection of one `prw watch` word.
pub struct WatchWords<'a> {
    app: &'a App,
    state_dir: &'a StateDir,
    conn: store::Connection,
}

impl WatchWords<'_> {
    /// The words over `app`'s state folder and its database, opened.
    pub fn of(app: &App) -> Result<WatchWords<'_>, Failure> {
        Ok(WatchWords {
            app,
            state_dir: app.state_dir(),
            conn: app.open()?,
        })
    }

    /// Sends what the closed session worked on to Your call: its ticket's step (a plan or build), else its PR (a
    /// review only reads, its pass ends by itself), with `line` as the why.
    fn your_call(&mut self, session: &Record, line: &str) {
        let target = if session.kind.on_ticket() && !session.key.is_empty() {
            Some((STEP_TABLE, session.key.as_str()))
        } else if !session.pr.is_empty() && session.kind != Kind::Review {
            Some((PR, session.pr.as_str()))
        } else {
            None
        };
        if let Some((table, key)) = target {
            if let Err(why) = self.key_to_your_call(table, key, line) {
                log::action(&format!("{key}: not sent to Your call: {}", why.line));
            }
        }
    }

    /// A PR goes to Your call through the door as the app's own move, never parked; a ticket's step is parked, which
    /// is its Your call.
    fn key_to_your_call(&mut self, table: &str, key: &str, line: &str) -> Reply {
        if table != PR {
            door::ParkedLine {
                tbl: table,
                key,
                line,
            }
            .park(&mut self.conn)?;
            return Ok(format!("{key}: Your call\n"));
        }
        let mut ctx = self.app.ctx(&mut self.conn);
        let sent = YourCall {
            key,
            job: "",
            word: Pr::YourCall.id(),
            because: line,
            moves: true,
        }
        .send(&mut ctx)?;
        Ok(format!("{key}: {}\n", sent.why))
    }

    /// A judge looks at the one session or key it was woken for, nobody else's.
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

    /// The table `id` is a key of, when it is no session: a PR or a ticket's step.
    fn table_of(&self, id: &str) -> Option<&'static str> {
        if Record::get(&self.conn, id).ok().flatten().is_some() {
            return None;
        }
        [PR, STEP_TABLE].into_iter().find(|table| {
            door::Kept::read(&self.conn, table, id)
                .ok()
                .flatten()
                .is_some()
        })
    }

    /// A call in a wrong shape says its line once the judge is checked against the session or key it names.
    pub fn run(&mut self, said: Parsed<Watch>) -> Reply {
        let now = clock::now();
        let Watch { id, asks } = said?;
        self.judges(id)?;
        let asks = asks?;
        match self.table_of(id) {
            Some(table) => self.key_move(table, id, asks),
            None => self.session_move(id, asks, now),
        }
    }

    /// One move of the judge on a key.
    fn key_move(&mut self, table: &'static str, key: &str, asks: WatchMove) -> Reply {
        let is_pr = table == PR;
        let done = match asks {
            WatchMove::Log => return self.judge().log_text(key).map_err(usage),
            WatchMove::Note(why) => {
                let why = why.join(" ");
                self.leave_alone(table, key)?;
                log::action(&format!("{key}: left as it is by the watch: {why}"));
                return Ok(format!("{key}: left as it is\n"));
            }
            WatchMove::YourCall(why) => {
                let line = format!("the watch: {}", why.join(" "));
                ("your call", self.key_to_your_call(table, key, &line)?)
            }
            WatchMove::Unblock if is_pr => ("unblock", self.unblock(key)?),
            WatchMove::GiveUpRebase if is_pr => ("give-up-rebase", self.give_up_rebase(key)?),
            WatchMove::Review if is_pr => ("review", self.review(key)?),
            WatchMove::Tell(_)
            | WatchMove::Resume
            | WatchMove::Close(_)
            | WatchMove::Unblock
            | WatchMove::GiveUpRebase
            | WatchMove::Review => {
                let words = if is_pr { PR_WORDS } else { STEP_WORDS };
                return Err(usage(format!("{key} takes {words}")));
            }
        };
        let (word, said) = done;
        log::action(&format!("{key}: the watch {word}: {}", said.trim_end()));
        Ok(said)
    }

    /// A note leaves the key as it is: its stay counts as read, so no check reads it again and starts another look.
    fn leave_alone(&mut self, table: &str, key: &str) -> Result<(), Failure> {
        let Some(kept) = door::Kept::read(&self.conn, table, key)? else {
            return Ok(());
        };
        let found = Reread::said(&self.conn, table, key, kept.since)
            .unwrap_or_else(|| "not read in this stay".into());
        Reread::keep(&mut self.conn, table, key, kept.since, &found)
    }

    fn pr_key(key: &str) -> Result<PrKey, Failure> {
        key.parse().map_err(usage)
    }

    fn unblock(&mut self, key: &str) -> Reply {
        let pr = Self::pr_key(key)?;
        let mut ctx = self.app.ctx(&mut self.conn);
        let said = Worktree {
            state_dir: self.state_dir,
            pr: &pr,
        }
        .unblock(&mut ctx)
        .map_err(usage)?;
        Ok(format!("{key}: {said}\n"))
    }

    fn give_up_rebase(&mut self, key: &str) -> Reply {
        let pr = Self::pr_key(key)?;
        let mut ctx = self.app.ctx(&mut self.conn);
        let said = Worktree {
            state_dir: self.state_dir,
            pr: &pr,
        }
        .give_up_rebase(&ctx);
        // the card of a fix start that a stopped rebase blocked leaves Your call now, not at a check that finds no rebase
        let back = said == "given up"
            && (Blocked {
                state_dir: self.state_dir,
            })
            .send_one(&mut ctx, key)?;
        let more = if back { ", back in Fixing" } else { "" };
        Ok(format!("{key}: {said}{more}\n"))
    }

    /// One more review pass, as Review now asks for it. A pass coming already is the answer; a refusal sends the PR to
    /// Your call with its words.
    fn review(&mut self, key: &str) -> Reply {
        let pr = Self::pr_key(key)?;
        if Pass::kept(&self.conn, key)?.is_some_and(Pass::is_coming) {
            return Ok(format!("{key}: a review is asked for already\n"));
        }
        let mut ctx = self.app.ctx(&mut self.conn);
        let said = Press::now(&mut ctx, self.state_dir, &pr);
        if said.ok {
            return Ok(format!("{key}: {}\n", said.message));
        }
        let line = format!("the watch asked for a review again: {}", said.message);
        self.key_to_your_call(PR, key, &line)
    }

    /// One move of the judge on a session.
    fn session_move(&mut self, id: &str, asks: WatchMove, now: i64) -> Reply {
        match asks {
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
            WatchMove::YourCall(_)
            | WatchMove::Unblock
            | WatchMove::GiveUpRebase
            | WatchMove::Review => Err(usage(format!(
                "{id} is no PR or step that is kept: these words take a key"
            ))),
        }
    }
}
