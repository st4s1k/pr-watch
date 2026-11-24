//! The words of a session's host and your terminal: `host`, `attach`, `send`, `screen`, `sessions` and the job's
//! `sessions start` and `sessions tell`. The work is prw-core's session module and prw-sessions; this file turns words
//! into calls and answers into text or JSON.
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

use prw_cards::Card;
use prw_core::session::attach::Attach;
use prw_core::session::client::Client;
use prw_core::session::start;
use prw_core::session::start::Launch;
use prw_core::session::Kind;
use prw_core::wire::{json, refused, usage, Args, Reply};
use prw_sessions::end::End;
use prw_sessions::event::Event;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::record::Record;
use prw_sessions::view::View;
use prw_sessions::yours::{OpenPr, Yours};
use serde_json::{json, Value};

use crate::app::App;

pub struct SessionsWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl SessionsWords<'_> {
    /// `prw host <id> [--job ..] [--ticket ..] [--pr ..] -- <command>`
    pub fn host(&self, id: &str, command: &[String]) -> Reply {
        let args = self.args;
        let job = start::Job {
            job: args.flag("--job").unwrap_or_default(),
            ticket: args.flag("--ticket").unwrap_or_default(),
            pr: args.flag("--pr").unwrap_or_default(),
        };
        Launch::new(self.app.state_dir())
            .start(id, &job, &start::Setup::default(), command)
            .map_err(usage)?;
        Ok(format!("session {id} started\n"))
    }

    /// `prw attach <id>`: ends when you detach; exits with the program's own code when it ended.
    pub fn attach(&self, id: &str) -> Reply {
        match Attach::new(self.app.state_dir()).run(id).map_err(refused)? {
            Some(0) | None => Ok(String::new()),
            Some(code) => Err(refused(format!("session {id} ended with code {code}"))),
        }
    }

    /// `prw send <id> <text>`
    pub fn send(&self, id: &str, text: &str) -> Reply {
        Client::new(self.app.state_dir())
            .send(id, text)
            .map_err(refused)?;
        Ok(format!("sent to {id}\n"))
    }

    /// `prw screen <id> [--json]`
    pub fn screen(&self, id: &str) -> Reply {
        let screen = Client::new(self.app.state_dir())
            .screen(id)
            .map_err(refused)?;
        if self.args.json() {
            return Ok(json(screen));
        }
        let lines = screen["lines"].as_array().into_iter().flatten();
        Ok(lines
            .filter_map(Value::as_str)
            .map(|line| format!("{line}\n"))
            .collect())
    }

    /// `prw sessions [--all] [--json]`: id, job, ticket, PR, since, attached or not; with `--all` every session prw
    /// started, live or ended, and any host no record knows (the Sessions sheet).
    pub fn list(&self) -> Reply {
        let (state_dir, conn) = (self.app.state_dir(), self.app.open()?);
        let sessions = if self.args.has("--all") {
            View::of(state_dir, &conn).sheet()
        } else {
            View::of(state_dir, &conn).live()
        }
        .map_err(usage)?;
        if self.args.json() {
            return Ok(json(json!({ "sessions": sessions })));
        }
        let field = |session: &Value, name: &str| match session[name].as_str() {
            Some(text) if !text.is_empty() => text.to_string(),
            _ => "-".to_string(),
        };
        Ok(sessions
            .iter()
            .map(|session| {
                let attached = if session["attached"] == true {
                    "attached"
                } else {
                    "detached"
                };
                format!(
                    "{}  {}  {}  {}  {}  {attached}\n",
                    field(session, "id"),
                    field(session, "job"),
                    field(session, "ticket"),
                    field(session, "pr"),
                    field(session, "since"),
                )
            })
            .collect())
    }

    /// `prw sessions start <kind> [--repo ..] [--pr ..] [--ticket ..] [--folder ..] [--input ..]`: the session of a job.
    pub fn start_job(&self, kind: &str) -> Reply {
        let args = self.args;
        let jobs = Kind::ALL.into_iter().filter(|kind| *kind != Kind::Mine);
        let kind = Kind::parse(kind)
            .filter(|kind| *kind != Kind::Mine)
            .ok_or_else(|| {
                let names: Vec<&str> = jobs.map(Kind::word).collect();
                usage(format!(
                    "{kind} is no kind of session: {}",
                    names.join(", ")
                ))
            })?;
        let flag = |name| args.flag(name).unwrap_or_default();
        let job = Job {
            kind,
            repo: flag("--repo"),
            pr: flag("--pr"),
            ticket: flag("--ticket"),
            folder: args.flag("--folder").map(PathBuf::from),
            input: flag("--input"),
            short: false,
        };
        let started = Launcher::of(self.app.state_dir())
            .start(&job)
            .map_err(usage)?;
        let (result, id, text) = match &started {
            Started::Started(id) => ("started", id.as_str(), format!("session {id} started\n")),
            Started::Has(id) => (
                "has",
                id.as_str(),
                format!("session {id} already holds it\n"),
            ),
        };
        if !args.json() {
            return Ok(text);
        }
        Ok(json(json!({ "result": result, "id": id })))
    }

    /// `prw sessions tell <repo#pr> <text>`: a message for a PR goes to the session whose record holds it.
    pub fn tell(&self, pr: &str, text: &str) -> Reply {
        let (state_dir, mut conn) = (self.app.state_dir(), self.app.open()?);
        End::of(state_dir).reap(&mut conn).map_err(usage)?;
        let session = Record::of_pr(&conn, pr)
            .map_err(usage)?
            .ok_or_else(|| refused(format!("no session holds {pr}")))?;
        Client::new(state_dir)
            .send(&session.host, text)
            .map_err(refused)?;
        Ok(format!("told {}\n", session.id))
    }

    /// `prw sessions restart <id> <text>`: the session's program is closed and its conversation goes on (`claude --resume`),
    /// hearing `text` first. A session that moves to another repo cannot do it itself: its helper does, after it.
    pub fn restart(&self, id: &str, text: &str) -> Reply {
        let (state_dir, mut conn) = (self.app.state_dir(), self.app.open()?);
        let session = Record::get(&conn, id)
            .map_err(usage)?
            .ok_or_else(|| refused(format!("no session {id} is kept")))?;
        let went = End::of(state_dir)
            .close(&mut conn, &session)
            .and_then(|()| {
                // nobody waits on this helper: on a busy Mac the old host gets longer to go than a resume's own wait
                End::of(state_dir).wait_gone(&session.host, std::time::Duration::from_secs(30));
                Launcher::of(state_dir).resume_with(id, text)
            });
        if let Err(why) = &went {
            let mut error = prw_errors::Report::new(
                "tickets",
                "error",
                "A ticket's session did not start again",
            );
            error.detail = Some(format!("{id}: {why}"));
            error.send(state_dir);
        }
        went.map_err(refused)?;
        Ok(format!("{id} goes on\n"))
    }

    /// `prw event <session> stop|approval|idle|end|tool`: the hook of a session, its JSON on stdin.
    pub fn event(&self, id: &str, word: &str) -> Reply {
        Event::of(self.app.state_dir(), id)
            .apply(word, &Self::hook_input())
            .map_err(usage)
    }

    /// `prw session-start [--watched-only] | --install`: the hook of a Claude you open yourself.
    pub fn session_start(&self) -> Reply {
        let state_dir = self.app.state_dir();
        if self.args.has("--install") {
            let done = prw_install::hook::Hook::new(state_dir)
                .change(false, false)
                .map_err(|why| usage(why.to_string()))?;
            return Ok(format!(
                "session-start: {} in {}\n",
                done.status,
                done.path.display()
            ));
        }
        Ok(Yours::of(state_dir).hook(&Self::hook_input(), |conn| {
            let cards = Card::all(conn, self.app.registry()).ok()?;
            Some(
                cards
                    .into_iter()
                    .filter(Card::open)
                    .map(Self::open_pr)
                    .collect(),
            )
        }))
    }

    /// The card of an open PR as the hook of a Claude of yours reads it.
    fn open_pr(card: Card) -> OpenPr {
        OpenPr {
            findings: card.items.open_finding_ids(),
            key: card.key,
            repo: card.repo,
            number: card.number,
            title: card.pic.title,
            word: card.word,
            owner: card.owner,
            branch: card.pic.branch,
            head: card.pic.head,
            mine: card.pic.mine,
        }
    }

    /// What a hook gets on its standard input; nothing when it is a terminal.
    fn hook_input() -> String {
        let mut text = String::new();
        if !std::io::stdin().is_terminal() {
            let _ = std::io::stdin().read_to_string(&mut text);
        }
        text
    }
}
