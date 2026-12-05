use prw_core::action::{Parsed, Ticket, TicketButton, Word};
use prw_core::branches::Branches;
use prw_core::caller::Caller;
use prw_core::chat::Chat;
use prw_core::claim::Holder;
use prw_core::computer::Computer;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::log::{self, Logs};
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::session::sessionhost::SessionHost;
use prw_core::wire::{self, refused, usage, Args, Failure, Reply};
use prw_core::{clock, store};
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_tickets::{Asked, Press, Restart, TicketRun};
use serde_json::{json, Value};

use crate::app::App;

const ASK_USAGE: &str = "usage: prw ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | prw ask <KEY> --again \"<reply>\"";

pub struct TicketWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl TicketWords<'_> {
    fn session() -> String {
        std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
    }

    fn claimer(conn: &store::Connection) -> Holder {
        if let Some(session) = Some(Self::session()).filter(|who| !who.is_empty()) {
            return Holder::Session(session);
        }
        let named = std::env::var("PR_WATCH_BY").unwrap_or_default();
        if !named.is_empty() && named != "pr-watch-ctl" {
            return Holder::Tool(named);
        }
        let called = Record::all(conn)
            .ok()
            .and_then(|ours| Listed::calling(&ours, &Computer::ancestors(std::process::id())));
        called.map_or(Holder::Terminal, |one| {
            Holder::Session(Owner::called(&one).to_string())
        })
    }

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

    pub fn run(&self, said: Parsed<Ticket>) -> Reply {
        let args = self.args;
        let (state_dir, registry) = (self.app.state_dir(), self.app.registry());
        let mut conn = self.app.open()?;
        let (me, now) = (Self::session(), clock::now());
        let said = said?;
        if let Some(line) =
            Self::stops_on(&said).and_then(|key| prw_tickets::Claims::held(&conn, key))
        {
            return Err(Failure { code: 3, line });
        }
        let still_here = |conn: &store::Connection, key: &str| {
            let jira = Jira::open(state_dir).ok();
            prw_tickets::Left {
                state_dir,
                jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
            }
            .stop(conn, key)
            .map_or(Ok(()), |line| Err(Failure { code: 3, line }))
        };
        let sessions = SessionHost::new(state_dir);
        let git = GitCli::find().ok();
        let github = Github::find().ok();
        let git = git.as_ref().map(|git| git as &dyn Git);
        let branches = github.as_ref().map(|gh| gh as &dyn Branches);
        let reads = github.as_ref().map(|gh| gh as &dyn PrReads);
        let run = TicketRun {
            state_dir,
            sessions: &sessions,
            programs: &HostPrograms,
            git,
            branches,
            reads,
        };
        let claims = prw_tickets::Claims {
            state_dir,
            sessions: &sessions,
            programs: &HostPrograms,
            git,
            branches,
            reads,
        };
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
                    still_here(&conn, key)?;
                }
                prw_tickets::Words { session: &me, key }.step(registry, &mut conn, &run, step, now)
            }
            Ticket::PrStaged(key) => {
                still_here(&conn, key)?;
                let given = |name| args.flag(name).unwrap_or("");
                let first = prw_tickets::FirstPr {
                    title: given("--title"),
                    message_file: given("--message-file"),
                    body_file: given("--body-file"),
                    git,
                    branches,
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
            Ticket::Repo { key, name } => prw_tickets::RepoMove {
                state_dir,
                sessions: &sessions,
                programs: &HostPrograms,
                git,
                branches,
            }
            .run(&mut conn, key, name, &Restart::Detached),
            Ticket::Needed(key) => prw_tickets::Words { session: &me, key }.ticket_needed(
                &mut conn,
                args.flag("--what").unwrap_or(""),
                args.flag("--why").unwrap_or(""),
                now,
            ),
            Ticket::NeededDone { key, id } => {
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
                Self::own_chat(&conn, &me, Word::TicketReopen, key)?;
                let jira = Jira::open(state_dir);
                prw_tickets::Moves { state_dir }
                    .reopen(jira.as_ref().map(|jira| jira as &dyn JiraRest), key)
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
        let sessions = SessionHost::new(self.app.state_dir());
        let git = GitCli::find().ok();
        let github = Github::find().ok();
        let press = Press {
            state_dir: self.app.state_dir(),
            sessions: &sessions,
            programs: &HostPrograms,
            git: git.as_ref().map(|git| git as &dyn Git),
            branches: github.as_ref().map(|gh| gh as &dyn Branches),
            reads: github.as_ref().map(|gh| gh as &dyn PrReads),
            reg: self.app.registry(),
            now: clock::now(),
        };
        let jira = Jira::open(self.app.state_dir());
        let line = press
            .run(
                &mut conn,
                jira.as_ref().map(|jira| jira as &dyn JiraRest),
                button,
                &Value::Null,
            )
            .map_err(refused)?;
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

    fn own_chat(conn: &store::Connection, me: &str, word: Word, key: &str) -> Result<(), Failure> {
        Chat::for_session(conn, me)
            .filter(|chat| chat.args["key"] == key)
            .map(drop)
            .ok_or_else(|| Failure {
                code: 3,
                line: Ticket::chat_only(word, key),
            })
    }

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
