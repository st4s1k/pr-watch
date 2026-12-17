use std::fmt::Write as _;
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

use prw_action::wire::{json, Args};
use prw_adapters::session::attach::Attach;
use prw_adapters::session::client::Client;
use prw_adapters::session::launch::Launch;
use prw_cards::Card;
use prw_core::session::start;
use prw_core::session::{Kind, Life};
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::view::View;
use prw_sessions::yours::{OpenPr, Yours};
use prw_types::failure::{refused, usage, Reply};
use serde_json::{json, Value};

use crate::app::App;

pub struct SessionsWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl SessionsWords<'_> {
    pub fn host(&self, id: &str, command: &[String]) -> Reply {
        let args = self.args;
        let session_id: prw_types::SessionId = id.parse()?;
        let job = start::Job {
            job: args.flag("--job").unwrap_or_default(),
            ticket: args.flag("--ticket").unwrap_or_default(),
            pr: args.flag("--pr").unwrap_or_default(),
        };
        Launch::new(self.app.state_dir())
            .start(&session_id, &job, &start::Setup::default(), command)
            .map_err(usage)?;
        Ok(format!("session {id} started\n"))
    }

    pub fn attach(&self, id: &str) -> Reply {
        let session_id: prw_types::SessionId = id.parse()?;
        match Attach::new(self.app.state_dir())
            .run(&session_id)
            .map_err(refused)?
        {
            Some(0) | None => Ok(String::new()),
            Some(code) => Err(refused(format!("session {id} ended with code {code}"))),
        }
    }

    pub fn send(&self, id: &str, text: &str) -> Reply {
        let session_id: prw_types::SessionId = id.parse()?;
        let state_dir = self.app.state_dir();
        let sent = Sender::new(state_dir, self.app.adapters().sessions())
            .to_host(&session_id, text)
            .map_err(refused)?;
        match sent {
            Sent::Typed => Ok(format!("sent to {id}\n")),
            Sent::NotNow(wait) => Err(refused(format!("{id} {wait}; nothing was sent"))),
        }
    }

    pub fn screen(&self, id: &str) -> Reply {
        let session_id: prw_types::SessionId = id.parse()?;
        let screen = Client::new(self.app.state_dir())
            .screen(&session_id)
            .map_err(refused)?;
        if self.args.json() {
            return Ok(json(screen));
        }
        let lines = screen["lines"].as_array().into_iter().flatten();
        Ok(lines
            .filter_map(Value::as_str)
            .fold(String::new(), |mut out, line| {
                let _ = writeln!(out, "{line}");
                out
            }))
    }

    pub fn list(&self) -> Reply {
        let conn = self.app.open()?;
        let view = View::of(self.app.adapters().sessions(), &conn);
        let sessions = if self.args.has("--all") {
            view.sheet()
        } else {
            view.live()
        }
        .map_err(usage)?;
        if self.args.json() {
            return Ok(json(json!({ "sessions": sessions })));
        }
        let field = |session: &Value, name: &str| match session[name].as_str() {
            Some(text) if !text.is_empty() => text.to_string(),
            _ => "-".to_string(),
        };
        Ok(sessions.iter().fold(String::new(), |mut out, session| {
            let attached = if session["attached"] == true {
                "attached"
            } else {
                "detached"
            };
            let _ = writeln!(
                out,
                "{}  {}  {}  {}  {}  {attached}",
                field(session, "id"),
                field(session, "job"),
                field(session, "ticket"),
                field(session, "pr"),
                field(session, "since")
            );
            out
        }))
    }

    pub fn start_job(&self, kind: &str) -> Reply {
        let args = self.args;
        let kind = Kind::parse(kind)
            .filter(|kind| *kind != Kind::Mine)
            .ok_or_else(|| {
                let names: Vec<&str> = Kind::STARTED.into_iter().map(Kind::word).collect();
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
            pass: Pass::Full,
            model: None,
        };
        let state_dir = self.app.state_dir();
        let adapters = self.app.adapters();
        let board = adapters.board();
        let started = Launcher::of(
            state_dir,
            adapters.sessions(),
            adapters.programs(),
            adapters.claude(),
            adapters.notifier(),
            board.signed_in().then_some(board),
        )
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

    pub fn tell(&self, pr: &str, text: &str) -> Reply {
        let (state_dir, mut conn) = (self.app.state_dir(), self.app.open()?);
        let adapters = self.app.adapters();
        let board = adapters.board();
        End::of(
            state_dir,
            adapters.sessions(),
            adapters.programs(),
            board.signed_in().then_some(board),
        )
        .reap(&mut conn)
        .map_err(usage)?;
        let session = Record::of_pr(&conn, pr)
            .map_err(usage)?
            .ok_or_else(|| refused(format!("no session holds {pr}")))?;
        let host = session
            .host
            .as_ref()
            .ok_or_else(|| refused(format!("{} has no host", session.id)))?;
        match Sender::new(state_dir, adapters.sessions())
            .to_host(host, text)
            .map_err(refused)?
        {
            Sent::Typed => Ok(format!("told {}\n", session.id)),
            Sent::NotNow(wait) => Err(refused(format!("{} {wait}; nothing was sent", session.id))),
        }
    }

    pub fn restart(&self, id: &str, text: &str) -> Reply {
        let (state_dir, mut conn) = (self.app.state_dir(), self.app.open()?);
        let sid: prw_types::SessionId = id
            .parse()
            .map_err(|_| refused(format!("no session {id} is kept")))?;
        let session = Record::get(&conn, &sid)
            .map_err(usage)?
            .ok_or_else(|| refused(format!("no session {id} is kept")))?;
        let adapters = self.app.adapters();
        let board = adapters.board();
        let jira = board.signed_in().then_some(board);
        let end = End::of(state_dir, adapters.sessions(), adapters.programs(), jira);
        let went = end.close(&mut conn, &session).and_then(|()| {
            if let Some(ref host) = session.host {
                if end.wait_gone(host, std::time::Duration::from_secs(30)) != Life::Gone {
                    return Err(prw_sessions::Error::StillRunning(sid.to_string()));
                }
            }
            Launcher::resume_only(
                state_dir,
                adapters.sessions(),
                adapters.programs(),
                jira,
                &sid,
                text,
            )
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

    pub fn event(&self, id: &str, word: &str) -> Reply {
        prw_cli::event::EventWord {
            state_dir: self.app.state_dir(),
            adapters: self.app.adapters().inner(),
        }
        .run(id, word)
    }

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
        let Some(git) = self.app.adapters().git() else {
            return Ok(String::new());
        };
        Ok(Yours::of(state_dir, git).hook(&Self::hook_input(), |conn| {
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

    fn open_pr(card: Card) -> OpenPr {
        let head = card.pic.head_str().to_string();
        OpenPr {
            findings: card.items.open_finding_ids(),
            key: card.key,
            repo: card.repo,
            number: card.number,
            title: card.pic.title,
            word: card.word,
            owner: card.owner,
            branch: card.pic.branch,
            head,
            mine: card.pic.mine,
        }
    }

    fn hook_input() -> String {
        let mut text = String::new();
        if !std::io::stdin().is_terminal() {
            let _ = std::io::stdin().read_to_string(&mut text);
        }
        text
    }
}
