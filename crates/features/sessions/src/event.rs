use std::path::{Path, PathBuf};

use crate::Error;
use prw_core::cli::hookpayload::HookPayload;
use prw_core::cli::hookreply::HookReply;
use prw_core::cli::log::SessionLog;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use prw_types::{clock, SessionId};
use serde_json::{json, Value};

use crate::debt::Debt;
use crate::did::Done;
use crate::netstop::NetStop;
use crate::now::Transcript;
use crate::ownstop::OwnStop;
use crate::planhold::PlanHold;
use crate::planstop::PlanStop;
use crate::record::{Change, Record};
use crate::story::StoryLine;
use crate::tail::Call;
use crate::{end::End, unanswered, Session};

const LINE: usize = 160;
pub const ASKING: &str = "asking";

pub struct Event<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    id: &'a str,
}

impl<'a> Event<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        id: &'a str,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            id,
        }
    }

    pub fn cut(text: &str, limit: usize) -> String {
        let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match folded.char_indices().nth(limit) {
            Some((cut, _)) => format!("{}…", folded[..cut].trim_end()),
            None => folded,
        }
    }

    pub fn one_line(text: &str) -> String {
        Self::cut(text, LINE)
    }

    fn tool_line(payload: &HookPayload) -> String {
        let tool = payload.tool_name.as_deref().unwrap_or("");
        let input = payload.tool_input.as_ref().unwrap_or(&Value::Null);
        let described = input["description"]
            .as_str()
            .or_else(|| input["toolSummary"].as_str())
            .unwrap_or_default();
        if described.is_empty() {
            Self::one_line(&crate::doing::Call::words_of(tool, input))
        } else {
            Self::one_line(described)
        }
    }

    fn answer(session: &Record, payload: &HookPayload) -> Option<String> {
        payload
            .last_assistant_message
            .clone()
            .or_else(|| {
                payload
                    .transcript_path
                    .as_deref()
                    .and_then(|path| Transcript::for_cli(session.cli, path).last_answer())
            })
            .or_else(|| {
                session
                    .conversation
                    .as_ref()
                    .and_then(|id| SessionLog::of(session.cli, Path::new(&session.folder), id))
                    .and_then(|log| log.last_answer())
            })
    }

    fn last_call(session: &Record, payload: &HookPayload) -> Option<Call> {
        let path = payload
            .transcript_path
            .as_deref()
            .map(PathBuf::from)
            .or_else(|| {
                session
                    .conversation
                    .as_ref()
                    .or(payload.conversation_id.as_ref())
                    .and_then(|id| session.cli.conversation_log(Path::new(&session.folder), id))
            })?;
        Call::calls_for(session.cli, &path, 1, session.began).pop()
    }

    fn remember_conversation(
        conn: &mut store::Db,
        session: &Record,
        payload: &HookPayload,
    ) -> Result<(), Error> {
        if session.conversation.is_none() {
            if let Some(conv) = payload.conversation_id.as_ref() {
                Record::set_conversation(conn, &session.id, conv)?;
            }
        }
        Ok(())
    }

    pub(crate) fn clear_asking(conn: &store::Db, id: &SessionId) {
        keep::Keep::on(conn)
            .note_del(ASKING, id.as_str())
            .or_log("clear asking note");
    }

    pub fn apply(&self, word: &str, input: &str) -> Result<String, Error> {
        let id = self.id;
        if ![
            "stop", "approval", "idle", "end", "tool", "status", "prompt", "start", "ask",
        ]
        .contains(&word)
        {
            return Err(Error::NotAnEvent(word.into()));
        }
        let session_id: SessionId = id.parse().map_err(|_| Error::NoSession(id.into()))?;
        let hook: Value = serde_json::from_str(input).unwrap_or_default();
        let unread = |why: &dyn std::fmt::Display| {
            log::action(&format!("{id}: its {word} hook was not read: {why}"));
        };
        let mut conn = store::open(&self.state_dir.db()).inspect_err(|why| unread(why))?;
        let session = Record::get(&conn, &session_id)
            .inspect_err(|why| unread(why))?
            .ok_or_else(|| Error::NoSession(id.into()))?;
        if word == "status" {
            return Ok(self.status(&session));
        }
        if session.state == "ended" {
            return Ok(self.ended_reply(&session, word));
        }
        let payload = session.cli.provider().read_hook(&hook);
        let of_subagent = session
            .conversation
            .as_ref()
            .is_some_and(|own| session.cli.provider().hook_of_subagent(own, &payload));
        if of_subagent {
            let reply = if word == "ask" {
                HookReply::Ask { id }
            } else {
                HookReply::Ok { id, word }
            };
            return Ok(session
                .cli
                .provider()
                .hook_reply(&reply)
                .unwrap_or_default());
        }
        let hands_task = word == "prompt" && session.waits_for_task();
        let opened = session
            .opening()
            .is_some_and(|line| payload.user_said.as_deref().map(str::trim) == Some(line));
        if !hands_task && (session.waits_for_task() || opened) {
            return self.no_turn(&mut conn, &session, word, &payload);
        }
        let at = clock::now();
        match word {
            "start" => self.start(&mut conn, &session, &payload, at),
            "ask" => self.ask(&mut conn, &session, &payload, at),
            _ => self.turn(&mut conn, &session, word, &hook, &payload, at),
        }
    }

    fn status(&self, session: &Record) -> String {
        let shown = StoryLine::of(self.state_dir).lines(&session.key.to_string());
        if shown.is_empty() {
            shown
        } else {
            shown + "\n"
        }
    }

    fn ended_reply(&self, session: &Record, word: &str) -> String {
        let story = if word == "prompt" {
            StoryLine::of(self.state_dir).block(session)
        } else {
            String::new()
        };
        session
            .cli
            .provider()
            .hook_reply(&HookReply::Ended {
                id: self.id,
                word,
                story: &story,
            })
            .unwrap_or_default()
    }

    fn no_turn(
        &self,
        conn: &mut store::Db,
        session: &Record,
        word: &str,
        payload: &HookPayload,
    ) -> Result<String, Error> {
        if let Some(conversation) = payload.conversation_id.as_ref() {
            Record::set_conversation(conn, &session.id, conversation)?;
        }
        let (id, provider) = (self.id, session.cli.provider());
        let story = StoryLine::of(self.state_dir).block(session);
        let reply = if word == "start" {
            HookReply::Start { id, story: &story }
        } else {
            HookReply::Ok { id, word }
        };
        Ok(provider.hook_reply(&reply).unwrap_or_default())
    }

    fn start(
        &self,
        conn: &mut store::Db,
        session: &Record,
        payload: &HookPayload,
        at: i64,
    ) -> Result<String, Error> {
        Self::clear_asking(conn, &session.id);
        if let Some(conv) = payload.conversation_id.as_ref() {
            if let Some(old) = session.conversation.as_ref().filter(|old| *old != conv) {
                conn.write(|tx| Debt::for_conversation(tx, session, old, at))?;
            }
            Record::set_conversation(conn, &session.id, conv)?;
        }
        let started = Change {
            state: Some(if session.first.is_empty() {
                Session::unprompted(session.kind)
            } else {
                Session::Working
            }),
            event: "start",
            heard: true,
            ..Change::default()
        };
        Record::change(conn, &session.id, &started, at)?;
        if !session.first.is_empty() && Done::keeps(session.kind) {
            Done::start_turn(conn, self.id, at)?;
        }
        if payload.source.as_deref() == Some("compact") {
            if let Some(chat) = prw_store::chat::Chat::for_session(conn, session.id.as_str()) {
                prw_store::chat::Chat::add(
                    conn,
                    &chat.id,
                    "app",
                    "compacted",
                    "Conversation compacted",
                    &json!({}),
                    at,
                )
                .or_log("chat compacted message");
            }
        }
        let story = StoryLine::of(self.state_dir).block(session);
        Ok(session
            .cli
            .provider()
            .hook_reply(&HookReply::Start {
                id: self.id,
                story: &story,
            })
            .unwrap_or_default())
    }

    fn ask(
        &self,
        conn: &mut store::Db,
        session: &Record,
        payload: &HookPayload,
        at: i64,
    ) -> Result<String, Error> {
        Self::remember_conversation(conn, session, payload)?;
        let ask_id = payload
            .tool_call_id
            .as_deref()
            .map_or_else(|| format!("ask-{at}"), String::from);
        let args = payload.tool_input.as_ref().unwrap_or(&Value::Null);
        let note = json!({"id": ask_id, "args": args});
        keep::Keep::on(conn).note_put(ASKING, self.id, &note.to_string())?;
        Ok(session
            .cli
            .provider()
            .hook_reply(&HookReply::Ask { id: self.id })
            .unwrap_or_default())
    }

    fn stop_owed(
        conn: &store::Db,
        session: &Record,
        payload: &HookPayload,
    ) -> Option<Result<String, Error>> {
        let owed = if Transcript::owed(session, payload).is_empty() {
            unanswered::Unanswered::new(conn, session, payload)
                .owed()
                .map(Error::SayInChat)
        } else {
            Some(Error::SayFirst)
        }?;
        let reason = owed.to_string();
        Some(
            match session
                .cli
                .provider()
                .hook_reply(&HookReply::StopOwed { reason: &reason })
            {
                Some(reply) => Ok(reply),
                None => Err(owed),
            },
        )
    }

    fn turn(
        &self,
        conn: &mut store::Db,
        session: &Record,
        word: &str,
        hook: &Value,
        payload: &HookPayload,
        at: i64,
    ) -> Result<String, Error> {
        let (id, state_dir) = (self.id, self.state_dir);
        let provider = session.cli.provider();
        if word == "stop" {
            if payload.stop_incomplete {
                return Ok(provider
                    .hook_reply(&HookReply::Ok { id, word })
                    .unwrap_or_default());
            }
            if let Some(reply) = Self::stop_owed(conn, session, payload) {
                return reply;
            }
        }
        Self::remember_conversation(conn, session, payload)?;
        let tool_name = payload.tool_name.as_deref().unwrap_or("");
        if matches!(word, "prompt" | "stop" | "end")
            || (word == "tool" && matches!(tool_name, "ask_question" | "AskUserQuestion"))
        {
            Self::clear_asking(conn, &session.id);
        }
        let base = || Change {
            event: word,
            heard: true,
            ..Change::default()
        };
        let answer = matches!(word, "idle" | "stop")
            .then(|| Self::answer(session, payload))
            .flatten();
        let said = answer.as_deref().map(Self::one_line);
        let line = Self::tool_line(payload);
        let change = match word {
            "prompt" => Change {
                state: Some(Session::Working),
                ..base()
            },
            "approval" => Change {
                state: Some(Session::WaitsForApproval),
                ..base()
            },
            "idle" => Change {
                state: Some(Session::Idle),
                ..base()
            },
            "tool" => Change {
                state: Some(Session::Working),
                tool: Some(&line),
                ..base()
            },
            "stop" => Change {
                state: Some(Session::Idle),
                now: said.as_deref(),
                restarted: Some(false),
                ..base()
            },
            _ => Change {
                event: "end",
                ..Change::default()
            },
        };
        Record::change(conn, &session.id, &change, at)?;
        if word == "idle" || word == "stop" {
            NetStop::of(conn, id).turn_ended(answer.as_deref())?;
            if session.kind == Kind::Fix {
                OwnStop::of(conn, id).turn_ended(Self::last_call(session, payload).as_ref())?;
            }
        }
        if word == "prompt" {
            if Done::keeps(session.kind) {
                Done::start_turn(conn, id, at)?;
            }
            let story = StoryLine::of(state_dir).block(session);
            return Ok(provider
                .hook_reply(&HookReply::Prompt {
                    story: &story,
                    task: session.waiting_task(),
                })
                .unwrap_or_default());
        }
        self.finish_turn(conn, session, word, hook, at)?;
        Ok(provider
            .hook_reply(&HookReply::Ok { id, word })
            .unwrap_or_default())
    }

    fn finish_turn(
        &self,
        conn: &mut store::Db,
        session: &Record,
        word: &str,
        hook: &Value,
        at: i64,
    ) -> Result<(), Error> {
        let (id, state_dir) = (self.id, self.state_dir);
        if word == "tool" {
            PlanHold::clear_refusal(conn, state_dir, session.cli).or_log("clear provider refusal");
            Done::keep(conn, id, session.kind, hook, at)?;
        }
        if word == "stop" {
            if PlanStop::refusal_in_log(session).is_none() {
                PlanHold::clear_refusal(conn, state_dir, session.cli)
                    .or_log("clear provider refusal");
            }
            if session.done_since(conn)? {
                End::of(state_dir, self.sessions, self.programs).close(conn, session)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/event.rs"]
mod tests;
