use std::path::Path;

use crate::Error;
use prw_core::cli::log::SessionLog;
use prw_core::cli::Cli;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::ticketboard::TicketBoard;
use prw_core::{clock, keep, store};
use serde_json::{json, Value};

use crate::did::Done;
use crate::images::Images;
use crate::launch::Launcher;
use crate::netstop::NetStop;
use crate::now::Transcript;
use crate::record::{Change, Record};
use crate::story::StoryLine;
use crate::worked::Worked;
use crate::{end::End, unanswered, Session};

const LINE: usize = 160;
pub const ASKING: &str = "asking";

pub struct Event<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    jira: Option<&'a dyn TicketBoard>,
    id: &'a str,
}

impl<'a> Event<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        board: Option<&'a dyn TicketBoard>,
        id: &'a str,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            jira: board,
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

    fn tool_parts(hook: &Value) -> (&str, &Value) {
        if let Some(name) = hook["tool_name"].as_str() {
            (name, &hook["tool_input"])
        } else if let Some(name) = hook["toolCall"]["name"].as_str() {
            (name, &hook["toolCall"]["args"])
        } else {
            ("", &Value::Null)
        }
    }

    fn tool_line(hook: &Value) -> String {
        let (tool, input) = Self::tool_parts(hook);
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

    fn answer(session: &Record, hook: &Value) -> Option<String> {
        let transcript = match session.cli {
            Cli::Claude => hook["transcript_path"].as_str(),
            Cli::Agy => hook["transcriptPath"]
                .as_str()
                .or_else(|| hook["transcript_path"].as_str()),
        };
        hook["last_assistant_message"]
            .as_str()
            .map(String::from)
            .or_else(|| {
                transcript.and_then(|path| Transcript::for_cli(session.cli, path).last_answer())
            })
            .or_else(|| {
                SessionLog::of(session.cli, Path::new(&session.folder), &session.claude)
                    .and_then(|log| log.last_answer())
            })
    }

    fn ok_line(cli: Cli, id: &str, word: &str) -> String {
        match cli {
            Cli::Claude => format!("{id}: {word}\n"),
            Cli::Agy => "{}\n".into(),
        }
    }

    fn remember_conversation(
        conn: &mut store::Connection,
        session: &Record,
        hook: &Value,
    ) -> Result<(), Error> {
        if session.cli == Cli::Agy && session.claude.is_empty() {
            if let Some(conv) = hook["conversationId"].as_str().filter(|id| !id.is_empty()) {
                Record::set_claude_id(conn, &session.id, conv)?;
            }
        }
        Ok(())
    }

    pub(crate) fn clear_asking(conn: &store::Connection, id: &str) {
        let _ = keep::Keep::on(conn).note_del(ASKING, id);
    }

    pub fn apply(&self, word: &str, input: &str) -> Result<String, Error> {
        let (state_dir, id) = (self.state_dir, self.id);
        if ![
            "stop", "approval", "idle", "end", "tool", "status", "prompt", "start", "ask",
        ]
        .contains(&word)
        {
            return Err(Error::NotAnEvent(word.into()));
        }
        let hook: Value = serde_json::from_str(input).unwrap_or_default();
        let mut conn = store::open(&state_dir.db())?;
        let session = Record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.into()))?;
        if word == "status" {
            let shown = StoryLine::of(state_dir).lines(&session.key.to_string());
            return Ok(if shown.is_empty() {
                shown
            } else {
                shown + "\n"
            });
        }
        if session.state == "ended" {
            return Ok(match (session.cli, word) {
                (Cli::Agy, "ask") => "{\"decision\":\"allow\"}\n".into(),
                (Cli::Agy, _) => "{}\n".into(),
                (Cli::Claude, "prompt") => StoryLine::of(state_dir).block(&session),
                (Cli::Claude, _) => format!("{id} has ended\n"),
            });
        }
        let at = clock::now();
        if word == "start" {
            Self::clear_asking(&conn, id);
            if let Some(conv) = hook["conversationId"].as_str().filter(|id| !id.is_empty()) {
                Record::set_claude_id(&mut conn, id, conv)?;
            }
            let started = Change {
                state: Some(Session::Working),
                event: "start",
                heard: true,
                ..Change::default()
            };
            Record::change(&mut conn, id, &started, at)?;
            if session.cli == Cli::Agy {
                let block = StoryLine::of(state_dir).block(&session);
                if !block.trim().is_empty() {
                    return Ok(format!(
                        "{}\n",
                        json!({"injectSteps": [{"systemMessage": {"systemMessage": block}}]})
                    ));
                }
                return Ok("{}\n".into());
            }
            return Ok(format!("{id}: start\n"));
        }
        if word == "ask" {
            Self::remember_conversation(&mut conn, &session, &hook)?;
            let ask_id = hook["toolCall"]["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("ask-{at}"), String::from);
            let note = json!({"id": ask_id, "args": hook["toolCall"]["args"]});
            keep::Keep::on(&conn).note_put(ASKING, id, &note.to_string())?;
            return Ok(match session.cli {
                Cli::Agy => "{\"decision\":\"allow\"}\n".into(),
                Cli::Claude => format!("{id}: ask\n"),
            });
        }
        if word == "stop" && session.cli == Cli::Agy && hook["fullyIdle"] == false {
            return Ok("{}\n".into());
        }
        if word == "stop" {
            let owed = if Transcript::owed(&session, &hook).is_empty() {
                unanswered::Unanswered::new(&conn, &session, &hook)
                    .owed()
                    .map(Error::SayInChat)
            } else {
                Some(Error::SayFirst)
            };
            if let Some(why) = owed {
                return match session.cli {
                    Cli::Claude => Err(why),
                    Cli::Agy => Ok(format!(
                        "{}\n",
                        json!({"decision": "continue", "reason": why.to_string()})
                    )),
                };
            }
        }
        Self::remember_conversation(&mut conn, &session, &hook)?;
        let (tool_name, _) = Self::tool_parts(&hook);
        if matches!(word, "prompt" | "stop" | "end")
            || (word == "tool" && matches!(tool_name, "ask_question" | "AskUserQuestion"))
        {
            Self::clear_asking(&conn, id);
        }
        let base = || Change {
            event: word,
            heard: true,
            ..Change::default()
        };
        let answer = matches!(word, "idle" | "stop")
            .then(|| Self::answer(&session, &hook))
            .flatten();
        let said = answer.as_deref().map(Self::one_line);
        let line = Self::tool_line(&hook);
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
            _ => {
                self.ended(&mut conn, &session, at)?;
                return Ok(Self::ok_line(session.cli, id, "end"));
            }
        };
        Record::change(&mut conn, id, &change, at)?;
        if word == "idle" || word == "stop" {
            NetStop::of(&conn, id).turn_ended(answer.as_deref())?;
        }
        if word == "prompt" {
            return Ok(match session.cli {
                Cli::Claude => StoryLine::of(state_dir).block(&session),
                Cli::Agy => "{}\n".into(),
            });
        }
        if word == "tool" {
            Done::keep(&mut conn, id, session.kind, &hook, at)?;
        }
        if word == "stop" && session.done_since(&conn)? {
            End::of(state_dir, self.sessions, self.programs, self.jira)
                .close(&mut conn, &session)?;
        }
        Ok(Self::ok_line(session.cli, id, word))
    }

    fn ended(&self, conn: &mut store::Connection, session: &Record, at: i64) -> Result<(), Error> {
        let gone = Change {
            event: "end",
            ..Change::default()
        };
        if session.done_since(conn)? || session.restarted {
            Worked::of(self.state_dir).log(conn, self.jira, session, None);
            Images::of(self.state_dir, self.programs).prune();
            let over = Change {
                state: Some(Session::Ended),
                ..gone
            };
            return Record::change(conn, &session.id, &over, at);
        }
        let again = Change {
            restarted: Some(true),
            ..gone
        };
        Record::change(conn, &session.id, &again, at)?;
        Launcher::resume_only(
            self.state_dir,
            self.sessions,
            self.programs,
            self.jira,
            &session.id,
            "",
        )
        .inspect_err(|_| drop(Record::set_state(conn, &session.id, Session::Ended)))
    }
}

#[cfg(test)]
#[path = "tests/event.rs"]
mod tests;
