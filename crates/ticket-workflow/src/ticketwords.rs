use prw_action::action::{Parsed, Ticket, TicketButton, Word};
use prw_action::wire::{self, Args};
use prw_core::log::{self, Logs};
use prw_core::ticketboard::TicketBoard;
use prw_processes::Ancestors;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::caller::Caller;
use prw_store::chat::Chat;
use prw_store::store;
use prw_tickets::{Asked, Press, Restart, TicketRun};
use prw_types::claim::Holder;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure, Reply};
use serde_json::json;

use crate::app::App;

const ASK_USAGE: &str = "usage: ticket-workflow ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | ticket-workflow ask <KEY> --again \"<reply>\"";

pub struct TicketWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl TicketWords<'_> {
    fn session() -> String {
        std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
    }

    fn claimer(conn: &store::Db) -> Holder {
        if let Some(session) = Some(Self::session()).filter(|who| !who.is_empty()) {
            return Holder::Session(session);
        }
        let named = std::env::var("PR_WATCH_BY").unwrap_or_default();
        if !named.is_empty() && named != "pr-watch-ctl" {
            return Holder::Tool(named);
        }
        let called = Record::all(conn)
            .ok()
            .and_then(|ours| Listed::calling(&ours, &Ancestors::of(std::process::id())));
        called.map_or(Holder::Terminal, |one| {
            Holder::Session(Owner::called(&one).to_string())
        })
    }

    fn ticket_run<'b>(&'b self, jira: Option<&'b dyn TicketBoard>) -> TicketRun<'b> {
        let adapters = self.app.adapters();
        TicketRun {
            state_dir: self.app.state_dir(),
            sessions: adapters.sessions(),
            programs: adapters.programs(),
            claude: adapters.claude(),
            sorting: prw_backend::BackendParts::sorting(adapters),
            notifier: adapters.notifier(),
            jira,
            git: adapters.git(),
            branches: adapters.host(),
            reads: adapters.host(),
        }
    }

    pub(crate) fn sorted_after_check(&self) -> Result<(), Failure> {
        let adapters = self.app.adapters();
        let sorting = prw_backend::BackendParts::sorting(adapters);
        if !sorting.busy() {
            return Ok(());
        }
        sorting.settle();
        let mut conn = self.app.open()?;
        let board = adapters.board();
        let data = prw_tickets::Check::read_kept(&conn).tickets;
        prw_tickets::Triage::finish_on(
            &self.ticket_run(Some(board)),
            &mut conn,
            board,
            &data,
            clock::now(),
        );
        Ok(())
    }

    pub fn claims(&self) -> Reply {
        let conn = self.app.open()?;
        let records = Record::all(&conn).map_err(usage)?;
        let running: Vec<String> = prw_sessions::listed::Listed::yours(&records)
            .into_iter()
            .map(|one| one.name)
            .filter(|name| !name.is_empty())
            .collect();
        let notes = prw_store::claimed::Claims(&conn).all()?;
        Ok(prw_tickets::Claims::list(&notes, &records, &running))
    }

    fn still_here(
        &self,
        conn: &store::Db,
        jira: Option<&dyn TicketBoard>,
        key: &str,
    ) -> Result<(), Failure> {
        prw_tickets::Left {
            state_dir: self.app.state_dir(),
            board: jira,
        }
        .stop(conn, key)
        .map_or(Ok(()), |line| {
            Err(Failure {
                code: 3,
                line,
                store: false,
            })
        })
    }

    fn pr_staged(
        &self,
        conn: &mut store::Db,
        run: &TicketRun<'_>,
        key: &str,
        me: &str,
        now: i64,
    ) -> Result<String, Failure> {
        self.still_here(conn, run.jira, key)?;
        let given = |name| self.args.flag(name).unwrap_or("");
        let first = prw_tickets::FirstPr {
            title: given("--title"),
            message_file: given("--message-file"),
            body_file: given("--body-file"),
            git: run.git,
            branches: run.branches,
        };
        first
            .open(
                self.app.state_dir(),
                self.app.registry(),
                conn,
                key,
                me,
                now,
            )
            .map_err(usage)
    }

    fn ask(&self, conn: &mut store::Db, key: &str, me: &str, now: i64) -> Result<String, Failure> {
        if self.args.has("--again") {
            if self.args.words().len() > 2 {
                return Err(usage(ASK_USAGE));
            }
            let reply = self.args.flag("--again").unwrap_or("");
            return prw_tickets::Words { session: me, key }
                .ask_again(self.app.registry(), conn, reply, now)
                .map_err(usage);
        }
        let asked = self.round_of().ok_or_else(|| usage(ASK_USAGE))?;
        let (line, questions) = prw_tickets::round_lines(&asked).map_err(usage)?;
        let questions =
            if questions.len() > 1 || asked.iter().any(|one| !one.recommended.is_empty()) {
                questions
            } else {
                Vec::new()
            };
        prw_tickets::Words { session: me, key }
            .ask(self.app.registry(), conn, &line, &questions, now)
            .map_err(usage)
    }

    fn repo_move(
        conn: &mut store::Db,
        run: &TicketRun<'_>,
        key: &str,
        name: &str,
    ) -> Result<String, prw_tickets::Error> {
        prw_tickets::RepoMove {
            state_dir: run.state_dir,
            sessions: run.sessions,
            programs: run.programs,
            jira: run.jira,
            git: run.git,
            branches: run.branches,
        }
        .run(conn, key, name, &Restart::Detached)
    }

    fn needed_done(
        &self,
        conn: &mut store::Db,
        key: Option<&str>,
        id: &str,
        me: &str,
        now: i64,
    ) -> Result<String, prw_tickets::Error> {
        let key = key.map_or_else(
            || {
                me.parse()
                    .ok()
                    .and_then(|sid| Record::get(conn, &sid).ok().flatten())
                    .map(|own| own.key.to_string())
                    .unwrap_or_default()
            },
            String::from,
        );
        prw_tickets::Words {
            session: me,
            key: &key,
        }
        .ticket_needed_done(conn, id, self.args.flag("--why").unwrap_or(""), now)
    }

    pub fn run(&self, said: Parsed<Ticket>) -> Reply {
        let args = self.args;
        let (state_dir, registry, adapters) = (
            self.app.state_dir(),
            self.app.registry(),
            self.app.adapters(),
        );
        let mut conn = self.app.open()?;
        let (me, now) = (Self::session(), clock::now());
        let said = said?;
        if let Some(line) =
            Self::stops_on(&said).and_then(|key| prw_tickets::Claims::held(&conn, key))
        {
            return Err(Failure {
                code: 3,
                line,
                store: false,
            });
        }
        let board = adapters.board();
        let ready = board.ready();
        let run = self.ticket_run(ready.as_ref().ok().copied());
        let claims = prw_tickets::Claims { run: &run };
        let line = match said {
            Ticket::Claim(key) => {
                let holder = Self::claimer(&conn);
                claims.claim(registry, &mut conn, key, holder, now)
            }
            Ticket::Unclaim(key) => claims.unclaim(registry, &mut conn, key, now),
            Ticket::Own { key, why } => {
                let holder = Self::claimer(&conn);
                claims.own(registry, &mut conn, key, holder.name(), why, now)
            }
            Ticket::Step { key, step } => {
                if step == "pr" {
                    self.still_here(&conn, run.jira, key)?;
                }
                let said = prw_tickets::StepSaid {
                    word: step,
                    words: args.flag("--words"),
                };
                let words = prw_tickets::Words { session: &me, key };
                words.step(registry, &mut conn, &run, said, ready, now)
            }
            Ticket::WaitsFor { key, siblings } => prw_tickets::Words { session: &me, key }
                .waits_for(registry, &mut conn, &run, siblings, now),
            Ticket::PrStaged(key) => {
                return Ok(format!(
                    "{}\n",
                    self.pr_staged(&mut conn, &run, key, &me, now)?
                ));
            }
            Ticket::Ask(key) => return Ok(format!("{}\n", self.ask(&mut conn, key, &me, now)?)),
            Ticket::Unask { key, why } => prw_tickets::Words { session: &me, key }.unask(
                registry,
                &mut conn,
                &why.join(" "),
                now,
            ),
            Ticket::Question(key) => {
                let given = ["--for", "--blocks", "--file", "--pr", "--note"]
                    .map(|name| (name, args.flag(name)));
                prw_tickets::Words { session: &me, key }.question(
                    &mut conn,
                    &given,
                    args.has("--note"),
                    now,
                )
            }
            Ticket::Decided { key, id, read } => {
                prw_tickets::Words { session: &me, key }.decided(&mut conn, id, &read.join(" "))
            }
            Ticket::Decision { key, text } => prw_tickets::Others { key }.decision(
                &mut conn,
                text,
                args.flag("--link").unwrap_or(""),
                now,
            ),
            Ticket::Repo { key, name } => Self::repo_move(&mut conn, &run, key, name),
            Ticket::Needed(key) => prw_tickets::Words { session: &me, key }.ticket_needed(
                &mut conn,
                args.flag("--what").unwrap_or(""),
                args.flag("--why").unwrap_or(""),
                now,
            ),
            Ticket::NeededDone { key, id } => self.needed_done(&mut conn, key, id, &me, now),
            Ticket::Reopen(key) => {
                Self::own_chat(&conn, &me, Word::TicketReopen, key)?;
                prw_tickets::Moves { state_dir }.reopen(board, key)
            }
            Ticket::Start(key) => {
                Self::own_chat(&conn, &me, Word::TicketStart, key)?;
                prw_tickets::Reopen { state_dir, key }.asked(&mut conn, registry, &run, now)
            }
            Ticket::Wrong { how, .. } => return Err(how),
        };
        line.map(|line| format!("{line}\n")).map_err(usage)
    }

    pub fn press(&self, said: Parsed<TicketButton>) -> Reply {
        let button = said?;
        let key = button.key();
        let mut conn = self.app.open()?;
        let adapters = self.app.adapters();
        let registry = std::sync::Arc::new(self.app.registry().clone());
        let press = Press {
            run: &self.ticket_run(None),
            reg: &registry,
            now: clock::now(),
        };
        let done = press.run_in(
            &prw_sessions::lane::Direct::on(&mut conn),
            adapters.board(),
            button,
            None,
        );
        let line = done.map_err(refused)?;
        let pressed = Caller::of(&conn).pressed(&self.args.words());
        Logs::new(self.app.state_dir()).line(log::ACTIONS, &pressed);
        let line = if line.is_empty() {
            format!("{key}: done")
        } else {
            line
        };
        Ok(if self.args.json() {
            wire::json(json!({"ok": true, "message": line}))
        } else {
            format!("{line}\n")
        })
    }

    fn own_chat(conn: &store::Db, me: &str, word: Word, key: &str) -> Result<(), Failure> {
        Chat::for_session(conn, me)
            .filter(|chat| chat.args["key"] == key)
            .map(drop)
            .ok_or_else(|| Failure {
                code: 3,
                line: Ticket::chat_only(word, key),
                store: false,
            })
    }

    fn stops_on<'a>(said: &Ticket<'a>) -> Option<&'a str> {
        match said {
            Ticket::Step { key, .. }
            | Ticket::WaitsFor { key, .. }
            | Ticket::Ask(key)
            | Ticket::Question(key)
            | Ticket::Wrong { key, .. } => Some(key),
            Ticket::Claim(_)
            | Ticket::Unclaim(_)
            | Ticket::Own { .. }
            | Ticket::PrStaged(_)
            | Ticket::Unask { .. }
            | Ticket::Decided { .. }
            | Ticket::Decision { .. }
            | Ticket::Repo { .. }
            | Ticket::Needed(_)
            | Ticket::NeededDone { .. }
            | Ticket::Reopen(_)
            | Ticket::Start(_) => None,
        }
    }

    fn round_of(&self) -> Option<Vec<Asked>> {
        let args = self.args;
        let mut asked: Vec<Asked> = args.words()[2..]
            .iter()
            .map(|text| Asked {
                question: text.to_string(),
                ..Asked::default()
            })
            .collect();
        for name in ["--recommended", "--why"] {
            for (before, value) in args.placed(name) {
                let one = asked.get_mut(before.checked_sub(3)?)?;
                let value = value?.to_string();
                if name == "--recommended" {
                    one.recommended = value;
                } else {
                    one.why = value;
                }
            }
        }
        (!asked.is_empty()).then_some(asked)
    }
}
