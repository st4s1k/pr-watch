//! Create and Update: the only places PR Watch writes a Jira ticket for the New ticket chat, each on your press, after
//! the preview. Create reads the project's create screen, copies the sibling's fields (plan.rs), sends the ticket and its
//! links, and the chat says "<KEY> created" and ends with its draft. Update changes an existing ticket's summary and
//! description after reading it again: a ticket someone changed since it was read is shown again, never overwritten
//! unseen. Both answer (status, {ok, message, ...}); a Jira that refuses or fails leaves the draft as it is.

use prw_chat::session::ChatSession;
use prw_core::chat::{Chat, NEW_TICKET};
use prw_core::jira::{adf, Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::draft::Draft;
use crate::plan::Plan;
use crate::Error;

const NOT_THERE: &str = "That draft is not there any more.";

/// One press of Create or Update on a chat's draft.
pub(crate) struct Press<'a> {
    state_dir: &'a StateDir,
    conn: &'a mut Connection,
    chat: &'a str,
    now: i64,
}

impl<'a> Press<'a> {
    pub fn new(state_dir: &'a StateDir, conn: &'a mut Connection, chat: &'a str, now: i64) -> Self {
        Self {
            state_dir,
            conn,
            chat,
            now,
        }
    }

    fn answer(status: u16, message: &str, more: Value) -> (u16, Value) {
        let mut body = json!({"ok": status == 200, "message": message});
        if let (Some(body), Some(more)) = (body.as_object_mut(), more.as_object()) {
            body.extend(more.clone());
        }
        (status, body)
    }

    /// The draft stays. A Jira that did not accept the content says what it found wrong, and that is yours to fix in the
    /// chat; a refusal or a failure of Jira's own gives Errors the status and the key only.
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
                json!({}),
            ),
            Fail::Refused(_) | Fail::NoLogin(_) | Fail::Failed { .. } => {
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
                Fail::Refused(_) | Fail::NoLogin(_) => "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again.".to_string(),
                Fail::Failed { line, .. } => format!("Jira did not answer well ({line}). The draft is kept: try again in a minute."),
            };
                Self::answer(409, &message, json!({}))
            }
        }
    }

    /// A refused assignee in plain words, with the name the draft shows; none for any other answer, or when the
    /// draft holds no name (`me`, an account id): Jira's own words then.
    fn refused_assignee(draft: &Value, fail: &Fail) -> Option<(u16, Value)> {
        let name = draft["shown"]["assignee"].as_str().unwrap_or_default();
        (fail.about("assignee") && !name.is_empty()).then(|| {
            Self::answer(
                409,
                &format!("Jira refused the assignee {name}. Ask in the chat for another one."),
                json!({}),
            )
        })
    }

    /// 409 when the draft changed after the preview you pressed in (`version` its version).
    fn stale(found: &Value, version: Option<i64>) -> Option<(u16, Value)> {
        version
            .filter(|version| Some(*version) != found["version"].as_i64())
            .map(|_| {
                Self::answer(
                    409,
                    "The draft changed while you looked. Check it again, then press.",
                    json!({"changed": true}),
                )
            })
    }

    /// Each link of the new ticket made; the words of the ones that could not be.
    fn links(jira: &Jira, key: &str, given: &[Value]) -> Vec<String> {
        if given.is_empty() {
            return Vec::new();
        }
        let said = |one: &Value, why: &dyn std::fmt::Display| {
            format!(
                "{} {} ({why})",
                one["kind"].as_str().unwrap_or(""),
                one["key"].as_str().unwrap_or("")
            )
        };
        let kinds = match Plan::new(jira).link_types() {
            Ok(kinds) => kinds,
            Err(why) => return given.iter().map(|one| said(one, &why)).collect(),
        };
        let mut undone = Vec::new();
        for one in given {
            let sent = Plan::link_id(&kinds, one["kind"].as_str().unwrap_or("")).and_then(|(name, inward)| {
            // Jira's names read backwards: "<new> is blocked by <other>" has the blocker, <other>, as inwardIssue
            let (new, other) = (json!({"key": key}), json!({"key": one["key"]}));
            let (inward_issue, outward_issue) = if inward { (other, new) } else { (new, other) };
            jira.post(
                "/rest/api/3/issueLink",
                &json!({"type": {"name": name}, "inwardIssue": inward_issue, "outwardIssue": outward_issue}),
            )
            .map_err(Error::from)
        });
            if let Err(why) = sent {
                undone.push(said(one, &why));
            }
        }
        undone
    }

    /// Marks the draft as being sent, in one write: a second press finds it taken.
    fn take(&mut self) -> Result<Value, (u16, Value)> {
        let (found, taken) = Draft::new(self.conn, self.chat)
            .update(|one| {
                let free = one["pressing"] != true;
                if free {
                    one["pressing"] = json!(true);
                }
                free
            })
            .map_err(|why| Self::answer(500, &why.to_string(), json!({})))?;
        if taken {
            Ok(found)
        } else {
            Err(Self::answer(409, "It is being sent now.", json!({})))
        }
    }

    fn release(&mut self) {
        let _ = Draft::new(self.conn, self.chat).update(|one| one["pressing"] = json!(false));
    }

    fn finish(&mut self, line: &str, link: &str) {
        let _ = Chat::add(
            self.conn,
            self.chat,
            "app",
            "status",
            line,
            &json!({"link": link}),
            self.now,
        );
        Draft::new(self.conn, self.chat).remove();
        if let Some(record) = Chat::get(self.conn, self.chat) {
            let _ = ChatSession::of(self.state_dir, &record).close(self.conn, self.now);
        }
    }

    /// The ticket the asking session is told about: the ask of that chat is created, and its session (or, when that ended,
    /// the story's) hears the key. `yours`: the new ticket is assigned to you.
    fn asked_for(&mut self, key: &str, yours: bool) {
        let Some(ask) = prw_tickets::Asks::all(self.conn)
            .into_iter()
            .find(|one| one["chat"] == self.chat && one["state"] == "chat")
        else {
            return;
        };
        let id = ask["id"].as_str().unwrap_or("");
        let edited = prw_tickets::Asks::edit(self.conn, id, &[], |one| {
            one["state"] = json!("created");
            one["created"] = json!(key);
            one["yours"] = json!(yours);
        });
        if let Some(ask) = edited {
            prw_tickets::told::Told::of(self.state_dir, self.conn).tell(&ask);
        }
    }

    /// Create the ticket of the chat's draft, one press at a time.
    pub fn create(&mut self, anyway: bool, version: Option<i64>) -> (u16, Value) {
        let Some(found) = Draft::new(self.conn, self.chat)
            .load()
            .filter(|one| one["mode"] == "create")
        else {
            return Self::answer(404, NOT_THERE, json!({}));
        };
        if let Some(refused) = Self::stale(&found, version) {
            return refused;
        }
        let given = &found["fields"];
        let text = |name: &str| given[name].as_str().unwrap_or("").to_string();
        for (name, value) in [("summary", text("summary")), ("project", text("project"))] {
            if value.is_empty() {
                return Self::answer(
                    409,
                    &format!("The draft has no {name} yet. Ask in the chat."),
                    json!({}),
                );
            }
        }
        if !text("looks-like").is_empty() && !anyway {
            let like = text("looks-like");
            return Self::answer(
                409,
                &format!("{like} looks close. Create anyway?"),
                json!({"duplicate": like}),
            );
        }
        let jira = match Jira::open(self.state_dir) {
            Ok(jira) => jira,
            Err(fail) => return self.failed(&fail, "the new ticket"),
        };
        let found = match self.take() {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        let (key, yours) = match self.send(&jira, &found) {
            Ok(made) => made,
            Err(refused) => {
                self.release();
                return refused;
            }
        };
        let link = format!("{}/browse/{key}", jira.site());
        let undone = Self::links(
            &jira,
            &key,
            given["links"].as_array().map_or(&[][..], Vec::as_slice),
        );
        self.asked_for(&key, yours);
        let more = if undone.is_empty() {
            String::new()
        } else {
            format!(" · not linked: {}", undone.join("; "))
        };
        self.finish(&format!("{key} created · {link}{more}"), &link);
        Self::answer(
            200,
            &format!("{key} created."),
            json!({"key": key, "link": link, "notLinked": undone}),
        )
    }

    /// The one create: the project's screen, the sibling, the draft's own values, then one POST. The key it made, and whether
    /// the ticket is assigned to you.
    fn send(&self, jira: &Jira, found: &Value) -> Result<(String, bool), (u16, Value)> {
        let said = |why: Error| Self::answer(409, &why.to_string(), json!({}));
        let plan = Plan::new(jira);
        let given = &found["fields"];
        let project = given["project"].as_str().unwrap_or("");
        let (type_id, meta) = plan
            .createmeta(project, given["type"].as_str().unwrap_or("Task"))
            .map_err(said)?;
        let like = plan
            .sibling(given["like"].as_str().unwrap_or(""))
            .map_err(said)?;
        let me = if given["assignee"] == "me" || given["assignee"] == "" {
            jira.get("/rest/api/3/myself")
                .ok()
                .and_then(|me| me["accountId"].as_str().map(String::from))
        } else {
            None
        };
        let mut draft = found.clone();
        // under your story the new ticket is yours: the story's assignee when that is you
        if given["assignee"] == "" {
            if let (Some(parent), Some(me)) = (
                given["parent"].as_str().filter(|parent| !parent.is_empty()),
                &me,
            ) {
                let story = plan.sibling(parent).map_err(said)?;
                if story["assignee"]["accountId"] == me.as_str() {
                    draft["fields"]["assignee"] = json!("me");
                }
            }
        }
        let fields = Plan::fields_of(&draft, &type_id, &meta, &like, me.as_deref().unwrap_or(""))
            .map_err(said)?;
        let lacks = Plan::missing(&meta, &fields);
        if !lacks.is_empty() {
            let names: Vec<&str> = lacks
                .iter()
                .filter_map(|one| one["name"].as_str())
                .collect();
            return Err(Self::answer(
                409,
                &format!(
                    "Jira needs {} for this ticket: ask in the chat.",
                    names.join(", ")
                ),
                json!({"missing": names}),
            ));
        }
        let yours = draft["fields"]["assignee"] == "me";
        jira.post("/rest/api/3/issue", &json!({"fields": fields}))
            .map(|made| (made["key"].as_str().unwrap_or("").to_string(), yours))
            .map_err(|fail| {
                Self::refused_assignee(found, &fail)
                    .unwrap_or_else(|| self.failed(&fail, "the new ticket"))
            })
    }

    /// Change the ticket of the chat's edit draft: its summary and, when the draft has a body, its description. The ticket is
    /// read again first; one changed since it was read goes back to you with its new before.
    pub fn update(&mut self, version: Option<i64>) -> (u16, Value) {
        let Some(found) = Draft::new(self.conn, self.chat)
            .load()
            .filter(|one| one["mode"] == "edit")
        else {
            return Self::answer(404, NOT_THERE, json!({}));
        };
        if let Some(refused) = Self::stale(&found, version) {
            return refused;
        }
        let key = found["key"].as_str().unwrap_or("").to_string();
        let what = format!("the change to {key}");
        let jira = match Jira::open(self.state_dir) {
            Ok(jira) => jira,
            Err(fail) => return self.failed(&fail, &what),
        };
        let found = match self.take() {
            Ok(found) => found,
            Err(refused) => return refused,
        };
        let sent = (|| {
            let now_in_jira = jira.get(&format!("/rest/api/3/issue/{key}"))?["fields"].clone();
            if now_in_jira["updated"] != found["before"]["updated"] {
                let again = json!({"summary": now_in_jira["summary"], "updated": now_in_jira["updated"],
                "body": adf::plain(&now_in_jira["description"]).trim()});
                let _ = Draft::new(self.conn, self.chat).update(|one| one["before"] = again);
                return Ok(Some(Self::answer(
                    409,
                    "Changed in Jira since it was read: check the before and after again.",
                    json!({"changedInJira": true}),
                )));
            }
            let mut fields = json!({"summary": found["fields"]["summary"]});
            if found["body"].as_str().is_some_and(|body| !body.is_empty()) {
                fields["description"] =
                    prw_jira::markdown_to_adf(found["body"].as_str().unwrap_or(""));
            }
            jira.put(
                &format!("/rest/api/3/issue/{key}"),
                &json!({"fields": fields}),
            )?;
            Ok::<_, Fail>(None)
        })();
        match sent {
            Ok(None) => {
                let link = format!("{}/browse/{key}", jira.site());
                Draft::new(self.conn, self.chat).remove();
                let _ = Chat::add(
                    self.conn,
                    self.chat,
                    "app",
                    "status",
                    &format!("{key} updated · {link}"),
                    &json!({"link": link}),
                    self.now,
                );
                // the Ticket chat stays; the New ticket chat ends with its ticket
                if let Some(record) =
                    Chat::get(self.conn, self.chat).filter(|r| r.spec == NEW_TICKET)
                {
                    let _ = ChatSession::of(self.state_dir, &record).close(self.conn, self.now);
                }
                Self::answer(
                    200,
                    &format!("{key} updated."),
                    json!({"key": key, "link": link}),
                )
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
