//! The words of a ticket's own session: `prw claim-ticket | unclaim-ticket | claims | yield | step | pr-staged | ask | unask |
//! question | decided | decision | repo | ticket-needed | ticket-needed-done | ticket-reopen | ticket-start`. The last two run only in
//! the ticket's own Ticket chat, on your ask. The call is parsed in prw-core (`Ticket`); here
//! they print the answer; what they do is in prw-tickets. The session is the one named in `PR_WATCH_BACKGROUND`, which
//! PR Watch sets in every session it starts.
use prw_core::action::{Parsed, Ticket};
use prw_core::chat::{Chat, TICKET};
use prw_core::claim::Holder;
use prw_core::session::Kind;
use prw_core::wire::{usage, Args, Failure, Reply};
use prw_core::{clock, store};
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_tickets::{Asked, Restart};

use crate::app::App;
use crate::processes::Processes;

const ASK_USAGE: &str = "usage: prw ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | prw ask <KEY> --again \"<reply>\"";

pub struct TicketWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl TicketWords<'_> {
    fn session() -> String {
        std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
    }

    /// Who runs `claim-ticket`: the session PR Watch started (`PR_WATCH_BACKGROUND`), else the tool `PR_WATCH_BY` names,
    /// else the session of yours whose Claude Code runs this word (found by its process), else a terminal.
    fn claimer(conn: &store::Connection) -> Holder {
        if let Some(session) = Some(Self::session()).filter(|who| !who.is_empty()) {
            return Holder::Session(session);
        }
        let named = std::env::var("PR_WATCH_BY").unwrap_or_default();
        if !named.is_empty() && named != "pr-watch-ctl" {
            return Holder::Tool(named);
        }
        let called = Processes::list()
            .ok()
            .map(|processes| processes.ancestors(std::process::id()))
            .zip(Record::all(conn).ok())
            .and_then(|(ancestors, ours)| Listed::calling(&ours, &ancestors));
        called.map_or(Holder::Terminal, |one| {
            Holder::Session(Owner::called(&one).to_string())
        })
    }

    /// `prw claims`: every ticket claim, who holds it, since when and whether that session runs.
    pub fn claims(&self) -> Reply {
        let conn = self.app.open()?;
        let records = Record::all(&conn).map_err(usage)?;
        let running: Vec<String> = prw_sessions::listed::Listed::yours(&records)
            .into_iter()
            .map(|one| one.name)
            .filter(|name| !name.is_empty())
            .collect();
        let claims = prw_core::claimed::Claims(&conn).all()?;
        Ok(prw_tickets::Claims::list(&claims, &records, &running))
    }

    /// Do one word of a ticket's own session. A call in a wrong shape says its line once the db is open, and a `step`
    /// or a `question` says it after its ticket is checked.
    pub fn run(&self, said: Parsed<Ticket>) -> Reply {
        let args = self.args;
        let (state_dir, registry) = (self.app.state_dir(), self.app.registry());
        let mut conn = self.app.open()?;
        let (me, now) = (Self::session(), clock::now());
        let said = said?;
        // a ticket you are on stops its session before its next word
        if let Some(line) =
            Self::stops_on(&said).and_then(|key| prw_tickets::Claims::held(&conn, key))
        {
            return Err(Failure { code: 3, line });
        }
        // a ticket that left My tickets opens no PR
        let still_here = |conn: &store::Connection, key: &str| {
            prw_tickets::Left { state_dir }
                .stop(conn, key)
                .map_or(Ok(()), |line| Err(Failure { code: 3, line }))
        };
        let line = match said {
            Ticket::Claim(key) => {
                let holder = Self::claimer(&conn);
                prw_tickets::Claims::claim(state_dir, registry, &mut conn, key, holder, now)
            }
            Ticket::Unclaim(key) => {
                prw_tickets::Claims::unclaim(state_dir, registry, &mut conn, key, now)
            }
            Ticket::Own { key, why } => {
                let holder = Self::claimer(&conn);
                prw_tickets::Claims::own(
                    state_dir,
                    registry,
                    &mut conn,
                    key,
                    holder.name(),
                    why,
                    now,
                )
            }
            Ticket::Step { key, step } => {
                if step == "pr" {
                    still_here(&conn, key)?;
                }
                prw_tickets::Words { session: &me, key }
                    .step(registry, state_dir, &mut conn, step, now)
            }
            Ticket::PrStaged(key) => {
                still_here(&conn, key)?;
                let given = |name| args.flag(name).unwrap_or("");
                let first = prw_tickets::FirstPr {
                    title: given("--title"),
                    message_file: given("--message-file"),
                    body_file: given("--body-file"),
                };
                first.open(state_dir, registry, &mut conn, key, &me, now)
            }
            Ticket::Ask(key) if args.has("--again") => {
                if args.words().len() > 2 {
                    return Err(usage(ASK_USAGE));
                }
                let reply = args.flag("--again").unwrap_or("");
                prw_tickets::Words { session: &me, key }.ask_again(registry, &mut conn, reply, now)
            }
            Ticket::Ask(key) => {
                let asked = self.round_of().ok_or_else(|| usage(ASK_USAGE))?;
                let (line, questions) = prw_tickets::round_lines(&asked).map_err(usage)?;
                let questions =
                    if questions.len() > 1 || asked.iter().any(|one| !one.recommended.is_empty()) {
                        questions
                    } else {
                        Vec::new()
                    };
                prw_tickets::Words { session: &me, key }
                    .ask(registry, &mut conn, &line, &questions, now)
            }
            Ticket::Unask { key, why } => prw_tickets::Words { session: &me, key }.unask(
                registry,
                &mut conn,
                &why.join(" "),
                now,
            ),
            Ticket::Question(key) => {
                let given =
                    ["--for", "--blocks", "--file", "--pr"].map(|name| (name, args.flag(name)));
                prw_tickets::Words { session: &me, key }.question(&mut conn, &given, now)
            }
            Ticket::Decided { key, id, read } => {
                prw_tickets::Words { session: &me, key }.decided(&mut conn, id, &read.join(" "))
            }
            Ticket::Decision { key, text } => prw_tickets::Others { key }.noted(
                &mut conn,
                text,
                args.flag("--link").unwrap_or(""),
                now,
            ),
            Ticket::Repo { key, name } => {
                prw_tickets::RepoMove::run(state_dir, &mut conn, key, name, &Restart::Detached)
            }
            Ticket::Needed(key) => prw_tickets::Words { session: &me, key }.ticket_needed(
                &mut conn,
                args.flag("--what").unwrap_or(""),
                args.flag("--why").unwrap_or(""),
                now,
            ),
            Ticket::NeededDone { key, id } => {
                // the ticket of the session that runs it speaks for its story
                let own = || {
                    let kept = Record::get(&conn, &me).ok().flatten();
                    kept.map(|own| own.key).unwrap_or_default()
                };
                let key = key.map_or_else(own, String::from);
                prw_tickets::Words {
                    session: &me,
                    key: &key,
                }
                .ticket_needed_done(
                    &mut conn,
                    id,
                    args.flag("--why").unwrap_or(""),
                    now,
                )
            }
            Ticket::Reopen(key) => {
                Self::own_chat(&conn, &me, key)?;
                prw_tickets::Moves { state_dir }.reopen(key)
            }
            Ticket::Start(key) => {
                Self::own_chat(&conn, &me, key)?;
                prw_tickets::Reopen { state_dir, key }.asked(&mut conn, registry, now)
            }
            Ticket::Wrong { how, .. } => return Err(how),
        };
        line.map(|line| format!("{line}\n")).map_err(usage)
    }

    /// `ticket-reopen` and `ticket-start` run only in the Ticket chat of their own ticket: the session is that chat's.
    fn own_chat(conn: &store::Connection, me: &str, key: &str) -> Result<(), Failure> {
        let chat = Record::get(conn, me)
            .ok()
            .flatten()
            .filter(|record| record.kind == Kind::Chat)
            .and_then(|record| Chat::get(conn, &record.key))
            .filter(|chat| chat.spec == TICKET && chat.args["key"] == key);
        chat.map(drop).ok_or_else(|| Failure {
            code: 3,
            line: format!("ticket-reopen and ticket-start run only in {key}'s Ticket chat"),
        })
    }

    /// The ticket whose hold stops `said`: `step`, `ask` and `question` name one.
    fn stops_on<'a>(said: &Ticket<'a>) -> Option<&'a str> {
        match said {
            Ticket::Step { key, .. }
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

    /// The questions of `prw ask <KEY> <words>`: a text starts a question, --recommended and --why set the question just
    /// before them. None for no question, or a flag with no question before it or no value.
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
                // the words before the flag include `ask` and the key: the question just before it is one after those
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
