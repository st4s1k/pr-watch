use crate::Error;
use prw_core::jirarest::JiraRest;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use serde_json::Value;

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

pub struct Event<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    jira: Option<&'a dyn JiraRest>,
    id: &'a str,
}

impl<'a> Event<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn JiraRest>,
        id: &'a str,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            jira,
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

    fn tool_line(hook: &Value) -> String {
        let (tool, input) = (
            hook["tool_name"].as_str().unwrap_or_default(),
            &hook["tool_input"],
        );
        let described = input["description"].as_str().unwrap_or_default();
        if described.is_empty() {
            Self::one_line(&crate::doing::Call::words_of(tool, input))
        } else {
            Self::one_line(described)
        }
    }

    fn answer(hook: &Value) -> Option<String> {
        hook["last_assistant_message"]
            .as_str()
            .map(String::from)
            .or_else(|| Transcript::at(hook["transcript_path"].as_str()?).last_answer())
    }

    pub fn apply(&self, word: &str, input: &str) -> Result<String, Error> {
        let (state_dir, id) = (self.state_dir, self.id);
        if ![
            "stop", "approval", "idle", "end", "tool", "status", "prompt",
        ]
        .contains(&word)
        {
            return Err(Error::NotAnEvent(word.into()));
        }
        let hook: Value = serde_json::from_str(input).unwrap_or_default();
        let mut conn = store::open(&state_dir.db())?;
        let session = Record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.into()))?;
        if word == "status" {
            let shown = StoryLine::of(state_dir).lines(&session.key);
            return Ok(if shown.is_empty() {
                shown
            } else {
                shown + "\n"
            });
        }
        if session.state == "ended" {
            return Ok(if word == "prompt" {
                StoryLine::of(state_dir).block(&session)
            } else {
                format!("{id} has ended\n")
            });
        }
        if word == "stop" && !Transcript::owed(&session, &hook).is_empty() {
            return Err(Error::SayFirst);
        }
        if word == "stop" {
            if let Some(chat) = unanswered::Unanswered::new(&conn, &session, &hook).owed() {
                return Err(Error::SayInChat(chat));
            }
        }
        let at = clock::now();
        let base = || Change {
            event: word,
            heard: true,
            ..Change::default()
        };
        let (said, line) = (
            hook["last_assistant_message"].as_str().map(Self::one_line),
            Self::tool_line(&hook),
        );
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
                return Ok(format!("{id}: end\n"));
            }
        };
        Record::change(&mut conn, id, &change, at)?;
        if word == "idle" || word == "stop" {
            let answer = Self::answer(&hook);
            NetStop::of(&conn, id).turn_ended(answer.as_deref())?;
        }
        if word == "prompt" {
            return Ok(StoryLine::of(state_dir).block(&session));
        }
        if word == "tool" {
            Done::keep(&mut conn, id, session.kind, &hook, at)?;
        }
        if word == "stop" && session.done_since(&conn)? {
            End::of(state_dir, self.sessions, self.programs, self.jira)
                .close(&mut conn, &session)?;
        }
        Ok(format!("{id}: {word}\n"))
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
