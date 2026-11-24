//! What a session's hooks tell: `prw event <session> stop|approval|idle|end|tool`, the hook's JSON on stdin. The
//! session's latest event and its state are kept in pr-watch.db; prw serve sees the db change and takes it at once.
//! Nothing here guesses from the session's screen.

use crate::Error;
use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use serde_json::Value;

use crate::did::Done;
use crate::images::Images;
use crate::launch::Launcher;
use crate::now::Transcript;
use crate::record::{Change, Record};
use crate::story::StoryLine;
use crate::worked::Worked;
use crate::{end::End, unanswered, Session};

/// The longest a live line is: what the session says it does, or its tool call's description.
const LINE: usize = 160;

/// One session's events, under its state folder.
pub struct Event<'a> {
    state_dir: &'a StateDir,
    id: &'a str,
}

impl<'a> Event<'a> {
    pub fn of(state_dir: &'a StateDir, id: &'a str) -> Self {
        Self { state_dir, id }
    }

    /// `text` on one line: its whitespace folded, cut at `limit` characters.
    pub fn cut(text: &str, limit: usize) -> String {
        let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match folded.char_indices().nth(limit) {
            Some((cut, _)) => format!("{}…", folded[..cut].trim_end()),
            None => folded,
        }
    }

    /// One line of `text`, cut at `LINE` characters.
    pub fn one_line(text: &str) -> String {
        Self::cut(text, LINE)
    }

    /// What a tool call says, the way the card shows it: the description Claude wrote, else the table's few words
    /// (doing.rs), else nothing: never the command or the path.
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

    /// Applies one event of the session; `input` is the hook's JSON (empty or not JSON: no more than the word).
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
        // the status line only prints the ticket's PRs' state: the session's record stays as it is
        if word == "status" {
            let shown = StoryLine::of(state_dir).lines(&session.key);
            return Ok(if shown.is_empty() {
                shown
            } else {
                shown + "\n"
            });
        }
        // a late word of a session that is closed changes nothing (its prompt still shows the PRs' state); `Record::change` holds the same rule when the end comes after this read
        if session.state == "ended" {
            return Ok(if word == "prompt" {
                StoryLine::of(state_dir).block(&session)
            } else {
                format!("{id} has ended\n")
            });
        }
        // a turn that ends with a run going and no line is sent back (exit 2, the words on stderr)
        if word == "stop" && !Transcript::owed(&session, &hook).is_empty() {
            return Err(Error::SayFirst);
        }
        // a chat's turn that ends with your message unanswered is sent back the same way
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
        if word == "prompt" {
            return Ok(StoryLine::of(state_dir).block(&session));
        }
        if word == "tool" {
            Done::keep(&mut conn, id, session.kind, &hook, at)?;
        }
        if word == "stop" && session.done_since(&conn)? {
            End::of(state_dir).close(&mut conn, &session)?;
        }
        Ok(format!("{id}: {word}\n"))
    }

    /// The program of the session ended: with its owner's done the session is over; without one it is started again once,
    /// then it is Stopped (ended) for the maintainer.
    fn ended(&self, conn: &mut store::Connection, session: &Record, at: i64) -> Result<(), Error> {
        let gone = Change {
            event: "end",
            ..Change::default()
        };
        if session.done_since(conn)? || session.restarted {
            Worked::of(self.state_dir).log(conn, session, None);
            Images::of(self.state_dir).prune();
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
        Launcher::of(self.state_dir)
            .resume(&session.id)
            .inspect_err(|_| drop(Record::set_state(conn, &session.id, Session::Ended)))
    }
}
