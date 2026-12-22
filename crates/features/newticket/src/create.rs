use prw_chat::session::ChatSession;
use prw_core::cli::provider::Provider;
use prw_core::jira::{adf, Fail};
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::reach::Reach;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_errors::Report;
use prw_jira::MadeAlready;
use prw_sessions::lane::Lane;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_tickets::{LostPress, MadeInChat};
use prw_types::clock::LOCK_STUCK;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::BadTicketKey;
use prw_types::{AccountId, TicketKey};
use serde_json::{json, Value};

use crate::draft::Draft;
use crate::made::Made;
use crate::plan::Plan;
use crate::Error;

const NOT_THERE: &str = "That draft is not there any more.";

struct Shown {
    line: String,
    link: String,
    said: String,
}

struct Assigned {
    me: Option<AccountId>,
    yours: bool,
}

struct Finished {
    made: Made,
    ask: Option<Value>,
    line: i64,
}

enum NotMade {
    Refused((u16, Value)),
    Unanswered((u16, Value)),
}

pub(crate) struct Press<'a, L: Lane> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub lane: &'a L,
    pub chat: &'a str,
    pub now: i64,
    pub board: &'a dyn TicketBoard,
}

impl<L: Lane> Press<'_, L> {
    fn answer(status: u16, message: &str, more: &Value) -> (u16, Value) {
        let mut body = json!({"ok": status == 200, "message": message});
        if let (Some(body), Some(more)) = (body.as_object_mut(), more.as_object()) {
            body.extend(more.clone());
        }
        (status, body)
    }

    fn failed(&self, fail: &Fail, what: &str) -> (u16, Value) {
        match fail {
            Fail::Failed {
                status: Some(code),
                line,
            } if (400..500).contains(code) => Self::answer(
                409,
                &format!(
                    "Jira did not accept it: {}. Ask in the chat to change it.",
                    line.trim_end_matches('.')
                ),
                &json!({}),
            ),
            Fail::Refused(_)
            | Fail::NoSite(_)
            | Fail::NoLogin(_)
            | Fail::Network { .. }
            | Fail::Failed { .. }
            | Fail::Unsupported(_) => {
                let status = fail
                    .status()
                    .map_or("none".to_string(), |code| code.to_string());
                let mut error = Report::new(
                    "New ticket",
                    "warning",
                    &format!("Jira did not take {what}: HTTP {status}"),
                );
                error.detail = None;
                error.send(self.state_dir);
                let message = match fail {
                Fail::Refused(_) | Fail::NoSite(_) | Fail::NoLogin(_) => "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again.".to_string(),
                Fail::Network { line, .. } | Fail::Failed { line, .. } => format!("Jira did not answer well ({line}). The draft is kept: try again in a minute."),
                Fail::Unsupported(_) => fail.to_string(),
            };
                Self::answer(409, &message, &json!({}))
            }
        }
    }

    fn refused_assignee(draft: &Value, fail: &Fail) -> Option<(u16, Value)> {
        let name = draft["shown"]["assignee"].as_str().unwrap_or_default();
        (fail.about("assignee") && !name.is_empty()).then(|| {
            Self::answer(
                409,
                &format!("Jira refused the assignee {name}. Ask in the chat for another one."),
                &json!({}),
            )
        })
    }

    fn stale(found: &Value, version: Option<i64>) -> Option<(u16, Value)> {
        version
            .filter(|version| Some(*version) != found["version"].as_i64())
            .map(|_| {
                Self::answer(
                    409,
                    "The draft changed while you looked. Check it again, then press.",
                    &json!({"changed": true}),
                )
            })
    }

    fn not_linked(link: &Value, why: &dyn std::fmt::Display) -> String {
        format!(
            "{} {} ({why})",
            link["kind"].as_str().unwrap_or(""),
            link["key"].as_str().unwrap_or("")
        )
    }

    fn links_added_since(pressed: &Value, now: &Value) -> Vec<String> {
        let links = |draft: &Value| {
            draft["fields"]["links"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        };
        let sent = links(pressed);
        links(now)
            .iter()
            .filter(|one| !sent.contains(one))
            .map(|one| Self::not_linked(one, &"added after the press"))
            .collect()
    }

    fn links(board: &dyn TicketBoard, key: &TicketKey, given: &[Value]) -> Vec<String> {
        if given.is_empty() {
            return Vec::new();
        }
        let kinds = match Plan::new(board).link_types() {
            Ok(kinds) => kinds,
            Err(why) => {
                return given
                    .iter()
                    .map(|one| Self::not_linked(one, &why))
                    .collect()
            }
        };
        let mut undone = Vec::new();
        for one in given {
            let sent = Plan::link_id(&kinds, one["kind"].as_str().unwrap_or("")).and_then(
                |(name, inward)| {
                    let target: TicketKey = one["key"].as_str().unwrap_or("").parse()?;
                    let (inward_key, outward_key) = if inward {
                        (&target, key)
                    } else {
                        (key, &target)
                    };
                    board
                        .link_tickets(&name, inward_key, outward_key)
                        .map_err(Error::from)
                },
            );
            if let Err(why) = sent {
                undone.push(Self::not_linked(one, &why));
            }
        }
        undone
    }

    fn held(lock: &Value, now: i64) -> bool {
        let owner = lock["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok());
        let fresh = lock["at"]
            .as_i64()
            .is_some_and(|at| now.saturating_sub(at) < LOCK_STUCK);
        fresh && owner.is_some_and(Computer::alive)
    }

    fn broke(why: &dyn std::fmt::Display) -> (u16, Value) {
        Self::answer(500, &why.to_string(), &json!({}))
    }

    fn current(
        conn: &Db,
        chat: &str,
        mode: &str,
        version: Option<i64>,
    ) -> Result<Value, (u16, Value)> {
        let found = Draft::find(conn, chat)
            .map_err(|why| Self::broke(&why))?
            .filter(|one| one["mode"] == mode)
            .ok_or_else(|| Self::answer(404, NOT_THERE, &json!({})))?;
        Self::stale(&found, version).map_or(Ok(found), Err)
    }

    fn load(&self, mode: &str, version: Option<i64>) -> Result<Value, (u16, Value)> {
        self.lane
            .read(|conn| Self::current(conn, self.chat, mode, version))
            .map_err(|why| Self::broke(&why))?
    }

    fn claim(
        conn: &mut Db,
        chat: &str,
        mode: &str,
        version: Option<i64>,
        now: i64,
    ) -> Result<Value, (u16, Value)> {
        Self::current(conn, chat, mode, version)?;
        let me = std::process::id();
        let (found, taken) = Draft::new(conn, chat)
            .update(|one| {
                let free = !Self::held(&one["pressing"], now);
                if free {
                    if mode == "create" {
                        LostPress::keep_cut_off(one)?;
                    }
                    let mut pressing = json!(LostPress::of(one, Some(now)));
                    pressing["pid"] = json!(me);
                    one["pressing"] = pressing;
                }
                Ok::<_, Error>(free)
            })
            .and_then(|(found, taken)| Ok((found, taken?)))
            .map_err(|why| Self::broke(&why))?;
        if taken {
            Ok(found)
        } else {
            Err(Self::answer(409, "It is being sent now.", &json!({})))
        }
    }

    fn take(&self, mode: &'static str, version: Option<i64>) -> Result<Value, (u16, Value)> {
        let (chat, now) = (self.chat.to_string(), self.now);
        self.lane
            .write(move |conn| Self::claim(conn, &chat, mode, version, now))
            .map_err(|why| Self::broke(&why))?
    }

    fn keep(&self, what: &'static str, change: impl FnOnce(&mut Value) + Send + 'static) {
        let chat = self.chat.to_string();
        self.write_draft(what, move |conn| {
            Draft::new(conn, &chat).update(change).map(|_| ())
        });
    }

    fn write_draft(
        &self,
        what: &'static str,
        work: impl FnOnce(&mut Db) -> Result<(), Error> + Send + 'static,
    ) {
        self.write(work).or_log(what);
    }

    fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Db) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        self.lane.write(work)?
    }

    fn take_own_edit(&self, key: &TicketKey) {
        if let Ok(now_in_jira) = self.board.read_ticket(key, TicketScope::Full) {
            let updated = json!(now_in_jira.updated);
            self.keep("draft before snapshot", move |one| {
                one["before"]["updated"] = updated;
            });
        }
    }

    fn release(&self) {
        self.keep("release draft press", |one| one["pressing"] = Value::Null);
    }

    fn leave_unanswered(&self) {
        self.keep("unanswered create note", |one| {
            LostPress::keep_cut_off(one).or_log("unanswered create note");
        });
    }

    fn created_in(
        conn: &mut Db,
        chat: &str,
        pressed: &Value,
        made: Made,
        link: &str,
        mut unlinked: Vec<String>,
        now: i64,
    ) -> Result<Finished, Error> {
        Db::write_step_in(
            conn,
            |conn| conn,
            |conn| {
                let still_pressed =
                    Draft::find(conn, chat)?.filter(|one| !one["pressing"].is_null());
                let draft = still_pressed.as_ref().unwrap_or(pressed);
                let made = made.compared_with(draft);
                unlinked.extend(Self::links_added_since(pressed, draft));
                let answers = draft["fields"]["answers"].as_str().unwrap_or("");
                let ask = Self::asked_in(conn, answers, made.key.as_str(), made.yours);
                conn.write(|tx| MadeInChat::keep(tx, &made.key))?;
                let shown = Shown {
                    line: made.line(link, &unlinked),
                    link: link.to_string(),
                    said: made.said(),
                };
                let line = Self::finish_in(conn, chat, &shown, now)?;
                Ok(Finished { made, ask, line })
            },
        )
    }

    fn finish_in(conn: &mut Db, chat: &str, shown: &Shown, now: i64) -> Result<i64, Error> {
        let line = Chat::add(
            conn,
            chat,
            "app",
            "status",
            &shown.line,
            &json!({"link": shown.link, "said": shown.said}),
            now,
        )?;
        Draft::new(conn, chat).remove()?;
        Ok(line)
    }

    fn asked_in(conn: &mut Db, answers: &str, key: &str, yours: bool) -> Option<Value> {
        if answers.is_empty() {
            return None;
        }
        prw_tickets::Asks::edit(conn, answers, &prw_tickets::Asks::LIVE, |one| {
            one["state"] = json!("created");
            one["created"] = json!(key);
            one["yours"] = json!(yours);
        })
    }

    fn told_chat(&self, made: &Made, link: &str, n: i64) {
        let Some(chat) = self
            .lane
            .read(|conn| Chat::get(conn, self.chat))
            .ok()
            .flatten()
        else {
            return;
        };
        ChatSession::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            &chat,
        )
        .hear(self.lane, made.key.as_str(), n, &made.told(link), self.now);
    }

    fn unready(&self, found: &Value, anyway: bool) -> Option<(u16, Value)> {
        let given = &found["fields"];
        let text = |name: &str| given[name].as_str().unwrap_or("").to_string();
        for (name, value) in [("summary", text("summary")), ("project", text("project"))] {
            if value.is_empty() {
                return Some(Self::answer(
                    409,
                    &format!("The draft has no {name} yet. Ask in the chat."),
                    &json!({}),
                ));
            }
        }
        if !text("looks-like").is_empty() && !anyway {
            let like = text("looks-like");
            return Some(Self::answer(
                409,
                &format!("{like} looks close. Create anyway?"),
                &json!({"duplicate": like}),
            ));
        }
        self.board
            .check_login()
            .err()
            .map(|fail| self.failed(&fail, "the new ticket"))
    }

    fn make(&self, found: &Value) -> Result<Made, NotMade> {
        if let Some(made) = Made::noted(found).map_err(|why| NotMade::Refused(Self::broke(&why)))? {
            return Ok(made);
        }
        let made = match self.made_before(found).map_err(NotMade::Refused)? {
            Some(made) => made,
            None => self.send(found)?,
        };
        let (chat, key, noted) = (self.chat.to_string(), made.key.clone(), json!(made));
        self.write_draft("created ticket note", move |conn| {
            Draft::new(conn, &chat).ticket_made(&key, noted)
        });
        Ok(made)
    }

    fn linked(&self, found: &Value, key: &TicketKey) -> Vec<String> {
        if let Some(undone) = found["created"]["undone"].as_array() {
            return undone
                .iter()
                .filter_map(|one| one.as_str().map(String::from))
                .collect();
        }
        let given = found["fields"]["links"].as_array();
        let undone = Self::links(self.board, key, given.map_or(&[][..], Vec::as_slice));
        let noted = json!(undone);
        self.keep("created ticket links note", move |one| {
            if one["created"].is_object() {
                one["created"]["undone"] = noted;
            }
        });
        undone
    }

    pub fn create(&self, anyway: bool, version: Option<i64>) -> (u16, Value) {
        let found = match self.load("create", version) {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        if found["created"].is_null() {
            if let Some(refused) = self.unready(&found, anyway) {
                return refused;
            }
        }
        let found = match self.take("create", version) {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        let made = match self.make(&found) {
            Ok(made) => made,
            Err(NotMade::Refused(answer)) => {
                self.release();
                return answer;
            }
            Err(NotMade::Unanswered(answer)) => {
                self.leave_unanswered();
                return answer;
            }
        };
        let link = format!("{}/browse/{}", self.board.site(), made.key);
        let undone = self.linked(&found, &made.key);
        let (chat, now) = (self.chat.to_string(), self.now);
        let finished = self.write({
            let link = link.clone();
            move |conn| Self::created_in(conn, &chat, &found, made, &link, undone, now)
        });
        let Finished { made, ask, line } = match finished {
            Ok(done) => done,
            Err(why) => {
                self.leave_unanswered();
                return Self::broke(&why);
            }
        };
        if let Some(ask) = ask {
            prw_tickets::told::Told::over(self.state_dir, self.sessions, self.lane).tell(&ask);
        }
        self.told_chat(&made, &link, line);
        Self::answer(200, &made.said(), &json!({"key": made.key, "link": link}))
    }

    fn assigned(&self, given: &Value) -> Result<Assigned, (u16, Value)> {
        let said = |why: Error| Self::answer(409, &why.to_string(), &json!({}));
        let text = |name: &str| given[name].as_str().unwrap_or("");
        let me = if ["me", ""].contains(&text("assignee")) {
            self.board.me().ok().and_then(|me| me.account_id)
        } else {
            None
        };
        let under_yours = match &me {
            Some(me) if text("assignee").is_empty() && !text("parent").is_empty() => {
                let parent: TicketKey = text("parent")
                    .parse()
                    .map_err(|why: BadTicketKey| said(why.into()))?;
                let story = self
                    .board
                    .read_ticket(&parent, TicketScope::Assignee)
                    .map_err(|why| said(why.into()))?;
                story
                    .assignee
                    .is_some_and(|one| one.account_id.as_ref() == Some(me))
            }
            _ => false,
        };
        Ok(Assigned {
            yours: under_yours || text("assignee") == "me",
            me,
        })
    }

    fn send(&self, found: &Value) -> Result<Made, NotMade> {
        let said = |why: Error| NotMade::Refused(Self::answer(409, &why.to_string(), &json!({})));
        let plan = Plan::new(self.board);
        let given = &found["fields"];
        let project = given["project"].as_str().unwrap_or("");
        let (type_id, meta) = plan
            .createmeta(project, given["type"].as_str().unwrap_or("Task"))
            .map_err(said)?;
        let like = plan
            .sibling(given["like"].as_str().unwrap_or(""))
            .map_err(said)?;
        let Assigned { me, yours } = self.assigned(given).map_err(NotMade::Refused)?;
        let mut draft = found.clone();
        if yours {
            draft["fields"]["assignee"] = json!("me");
        }
        let fields = Plan::fields_of(
            &draft,
            &type_id,
            &meta,
            like.as_ref(),
            me.as_ref().map_or("", AccountId::as_str),
        )
        .map_err(said)?;
        let lacks = Plan::missing(&meta, &fields);
        if !lacks.is_empty() {
            let names: Vec<&str> = lacks.iter().map(|one| one.name.as_str()).collect();
            return Err(NotMade::Refused(Self::answer(
                409,
                &format!(
                    "Jira needs {} for this ticket: ask in the chat.",
                    names.join(", ")
                ),
                &json!({"missing": names}),
            )));
        }
        self.board
            .create_ticket(&TicketFields::from(fields))
            .map(|key| Made::by(LostPress::of(found, Some(self.now)), key, yours, found))
            .map_err(|fail| {
                let answer = Self::refused_assignee(found, &fail)
                    .unwrap_or_else(|| self.failed(&fail, "the new ticket"));
                if Self::unanswered(&fail) {
                    NotMade::Unanswered(answer)
                } else {
                    NotMade::Refused(answer)
                }
            })
    }

    fn unanswered(fail: &Fail) -> bool {
        matches!(
            fail,
            Fail::Network {
                reach: Reach::Lost,
                ..
            } | Fail::Failed {
                status: None | Some(500..=599),
                ..
            }
        )
    }

    fn made_before(&self, found: &Value) -> Result<Option<Made>, (u16, Value)> {
        for lost in LostPress::all(found).map_err(|why| Self::broke(&why))? {
            let parent: Option<TicketKey> = lost.text("parent").parse().ok();
            let there = MadeAlready::new(self.board)
                .find(
                    lost.text("project"),
                    parent.as_ref(),
                    lost.text("summary"),
                    lost.look_back(self.now),
                )
                .map_err(|fail| self.failed(&fail, "the new ticket"))?;
            if let Some(key) = there {
                let yours = self.assigned(lost.fields())?.yours;
                return Ok(Some(Made::by(lost, key, yours, found)));
            }
        }
        Ok(None)
    }

    fn finish_update(&self, shown: Shown) {
        let (chat, now) = (self.chat.to_string(), self.now);
        self.write_draft("finish update", move |conn| {
            Self::finish_in(conn, &chat, &shown, now).map(|_| ())
        });
    }

    pub fn update(&self, version: Option<i64>) -> (u16, Value) {
        let found = match self.load("edit", version) {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        let key = found["key"].as_str().unwrap_or("").to_string();
        let what = format!("the change to {key}");
        if let Err(fail) = self.board.check_login() {
            return self.failed(&fail, &what);
        }
        let found = match self.take("edit", version) {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        let sent = (|| {
            let ticket_key: TicketKey = key.parse().map_err(|err: BadTicketKey| Fail::Failed {
                status: None,
                line: err.to_string(),
            })?;
            let now_in_jira = self.board.read_ticket(&ticket_key, TicketScope::Full)?;
            if json!(now_in_jira.updated) != found["before"]["updated"] {
                let again = json!({
                    "summary": now_in_jira.summary,
                    "updated": now_in_jira.updated,
                    "body": adf::plain(&now_in_jira.description).trim()
                });
                self.keep("draft before snapshot", move |one| one["before"] = again);
                return Ok(Some(Self::answer(
                    409,
                    "Changed in Jira since it was read: check the before and after again.",
                    &json!({}),
                )));
            }
            let sprint = found["fields"]["sprint"].as_str().unwrap_or("").trim();
            let sprint_id = if sprint.is_empty() {
                None
            } else {
                Some(
                    prw_jira::SprintMove::resolve(self.board, ticket_key.project(), sprint)
                        .map_err(|err| match err {
                            prw_jira::SprintError::Refused(line) => Fail::Failed {
                                status: Some(400),
                                line,
                            },
                            prw_jira::SprintError::Board(fail) => fail,
                        })?
                        .0,
                )
            };
            let mut fields = json!({"summary": found["fields"]["summary"]});
            if found["body"].as_str().is_some_and(|body| !body.is_empty()) {
                fields["description"] =
                    prw_jira::markdown_to_adf(found["body"].as_str().unwrap_or(""));
            }
            self.board
                .edit_ticket(&ticket_key, &TicketFields::from(fields))?;
            if let Some(id) = sprint_id {
                if let Err(fail) = self.board.set_sprint(&ticket_key, id) {
                    self.take_own_edit(&ticket_key);
                    return Err(fail);
                }
            }
            Ok::<_, Fail>(None)
        })();
        match sent {
            Ok(None) => {
                let link = format!("{}/browse/{key}", self.board.site());
                let said = format!("{key} updated.");
                self.finish_update(Shown {
                    line: format!("{key} updated · {link}"),
                    link: link.clone(),
                    said: said.clone(),
                });
                Self::answer(200, &said, &json!({"key": key, "link": link}))
            }
            Ok(Some(refused)) => {
                self.release();
                refused
            }
            Err(fail) => {
                self.release();
                self.failed(&fail, &what)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/create.rs"]
mod tests;
