use prw_action::action::{Parsed, Watch, WatchMove};
use prw_core::log;
use prw_core::session::Kind;
use prw_core::ticketboard::TicketBoard;
use prw_fix::unblocked::Blocked;
use prw_pr::engine::PR;
use prw_pr::pr::Pr;
use prw_pr::reread::Reread;
use prw_push::yourcall::YourCall;
use prw_rebase::Worktree;
use prw_reviews::Press;
use prw_sessions::judge::{Judge, Resumed};
use prw_sessions::record::Record;
use prw_store::pass::Pass;
use prw_store::{door, store};
use prw_tickets::STEP_TABLE;
use prw_types::clock;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::app::App;

const STEP_WORDS: &str = "log, note and your-call";
const PR_WORDS: &str = "log, note, your-call, unblock, give-up-rebase and review";

pub struct WatchWords<'a> {
    app: &'a App,
    state_dir: &'a StateDir,
    conn: store::Connection,
}

impl WatchWords<'_> {
    pub fn of(app: &App) -> Result<WatchWords<'_>, Failure> {
        Ok(WatchWords {
            app,
            state_dir: app.state_dir(),
            conn: app.open()?,
        })
    }

    fn your_call(&mut self, session: &Record, line: &str) {
        let target = if session.kind.on_ticket() && !session.key.is_empty() {
            Some((STEP_TABLE, session.key.to_string()))
        } else if !session.pr.is_empty() && session.kind != Kind::Review {
            Some((PR, session.pr.clone()))
        } else {
            None
        };
        if let Some((table, key)) = target {
            if let Err(why) = self.key_to_your_call(table, &key, line) {
                log::action(&format!("{key}: not sent to Your call: {}", why.line));
            }
        }
    }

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
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(usage)?;
        let branches = adapters.branches_or().map_err(usage)?;
        let sent = YourCall {
            key,
            job: "",
            word: Pr::YourCall.id(),
            because: line,
            moves: true,
        }
        .send(&mut ctx, git, branches)?;
        Ok(format!("{key}: {}\n", sent.why))
    }

    fn judges(&self, id: &str) -> Result<(), Failure> {
        let caller = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default();
        let judge = caller.parse().ok().and_then(|sid| {
            prw_sessions::record::Record::get(&self.conn, &sid)
                .ok()
                .flatten()
        });
        match judge {
            Some(judge) if judge.kind == Kind::Watch && judge.key.to_string() != id => Err(usage(
                format!("{caller} was started to look at {}, not {id}", judge.key),
            )),
            Some(_) | None => Ok(()),
        }
    }

    fn judge<'a>(&'a mut self, jira: Option<&'a dyn TicketBoard>) -> Judge<'a> {
        let adapters = self.app.adapters();
        Judge {
            state_dir: self.state_dir,
            sessions: adapters.sessions(),
            programs: adapters.programs(),
            claude: adapters.claude(),
            notifier: adapters.notifier(),
            jira,
            conn: &mut self.conn,
        }
    }

    fn table_of(&self, id: &str) -> Option<&'static str> {
        if id
            .parse()
            .ok()
            .and_then(|sid| Record::get(&self.conn, &sid).ok().flatten())
            .is_some()
        {
            return None;
        }
        [PR, STEP_TABLE].into_iter().find(|table| {
            door::Kept::read(&self.conn, table, id)
                .ok()
                .flatten()
                .is_some()
        })
    }

    pub fn run(&mut self, said: Parsed<Watch>) -> Reply {
        let now = clock::now();
        let Watch { id, asks } = said?;
        self.judges(id)?;
        let asks = asks?;
        match self.table_of(id) {
            Some(table) => self.key_move(table, id, &asks),
            None => self.session_move(id, &asks, now),
        }
    }

    fn key_move(&mut self, table: &'static str, key: &str, asks: &WatchMove) -> Reply {
        let is_pr = table == PR;
        let done = match asks {
            WatchMove::Log => return self.judge(None).log_text(key).map_err(usage),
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
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(usage)?;
        let branches = adapters.branches_or().map_err(usage)?;
        let board = adapters.board();
        let mut ctx = self.app.ctx(&mut self.conn);
        let said = Worktree {
            state_dir: self.state_dir,
            pr: &pr,
            git,
            branches,
        }
        .unblock(
            &mut ctx,
            adapters.sessions(),
            adapters.programs(),
            board.signed_in().then_some(board),
        )
        .map_err(usage)?;
        Ok(format!("{key}: {said}\n"))
    }

    fn give_up_rebase(&mut self, key: &str) -> Reply {
        let pr = Self::pr_key(key)?;
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(usage)?;
        let branches = adapters.branches_or().map_err(usage)?;
        let mut ctx = self.app.ctx(&mut self.conn);
        let said = Worktree {
            state_dir: self.state_dir,
            pr: &pr,
            git,
            branches,
        }
        .give_up_rebase(&ctx);
        let back = said == "given up"
            && (Blocked {
                state_dir: self.state_dir,
                git,
                branches,
            })
            .send_one(&mut ctx, key)?;
        let more = if back { ", back in Fixing" } else { "" };
        Ok(format!("{key}: {said}{more}\n"))
    }

    fn review(&mut self, key: &str) -> Reply {
        let pr = Self::pr_key(key)?;
        if Pass::kept(&self.conn, key)?.is_some_and(Pass::is_coming) {
            return Ok(format!("{key}: a review is asked for already\n"));
        }
        let mut ctx = self.app.ctx(&mut self.conn);
        let adapters = self.app.adapters();
        let mut press = Press::of(
            self.state_dir,
            adapters.sessions(),
            adapters.programs(),
            adapters.claude(),
            adapters.notifier(),
        )
        .with_account(adapters.account());
        if let (Some(reads), Some(writes), Some(branches)) =
            (adapters.reads(), adapters.writes(), adapters.branches())
        {
            press = press.with_github(reads, writes, branches, adapters.git());
        }
        let said = press.now(&mut ctx, &pr);
        if said.ok {
            return Ok(format!("{key}: {}\n", said.message));
        }
        let line = format!("the watch asked for a review again: {}", said.message);
        self.key_to_your_call(PR, key, &line)
    }

    fn session_move(&mut self, id: &str, asks: &WatchMove, now: i64) -> Reply {
        let board = self.app.adapters().board();
        let jira = board.signed_in().then_some(board);
        match asks {
            WatchMove::Log => self.judge(jira).log_text(id).map_err(usage),
            WatchMove::Note(why) => {
                self.judge(jira)
                    .note(id, &why.join(" "), now)
                    .map_err(usage)?;
                Ok(format!("{id}: left as it is\n"))
            }
            WatchMove::Tell(text) => {
                self.judge(jira)
                    .tell(id, &text.join(" "), now)
                    .map_err(usage)?;
                Ok(format!("{id}: told\n"))
            }
            WatchMove::Resume => match self.judge(jira).resume(id, now).map_err(usage)? {
                Resumed::Again => Ok(format!("{id}: closed, started again\n")),
                Resumed::YourCall => {
                    let sid: prw_types::SessionId = id
                        .parse()
                        .map_err(|_| usage(format!("no session {id} is kept")))?;
                    let session = prw_sessions::record::Record::get(&self.conn, &sid)
                        .map_err(usage)?
                        .ok_or_else(|| usage(format!("no session {id} is kept")))?;
                    let line = format!("{id} was stuck again after a restart: your call");
                    self.your_call(&session, &line);
                    Ok(format!("{id}: stuck again after a restart: Your call\n"))
                }
            },
            WatchMove::Close(why) => {
                let why = why.join(" ");
                let session = self.judge(jira).close(id, &why, now).map_err(usage)?;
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
