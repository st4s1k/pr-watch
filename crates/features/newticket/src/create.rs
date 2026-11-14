//! Create and Update: the only places PR Watch writes a Jira ticket for the New ticket chat, each on your press, after
//! the preview. Create reads the project's create screen, copies the sibling's fields (plan.rs), sends the ticket and its
//! links, and the chat says "<KEY> created" and ends with its draft. Update changes an existing ticket's summary and
//! description after reading it again: a ticket someone changed since it was read is shown again, never overwritten
//! unseen. Both answer (status, {ok, message, ...}); a Jira that refuses or fails leaves the draft as it is.

use prw_core::chat::{Chat, NEW_TICKET};
use prw_core::jira::{adf, Fail, Jira};
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::Report;
use prw_sessions::record;
use serde_json::{json, Value};

use crate::{draft, plan, Error};

const NOT_THERE: &str = "That draft is not there any more.";

fn answer(status: u16, message: &str, more: Value) -> (u16, Value) {
    let mut body = json!({"ok": status == 200, "message": message});
    if let (Some(body), Some(more)) = (body.as_object_mut(), more.as_object()) {
        body.extend(more.clone());
    }
    (status, body)
}

/// The draft stays. A Jira that did not accept the content says what it found wrong, and that is yours to fix in the
/// chat; a refusal or a failure of Jira's own gives Errors the status and the key only.
fn failed(state_dir: &StateDir, fail: &Fail, what: &str) -> (u16, Value) {
    match fail {
        Fail::Failed {
            status: Some(code),
            line,
        } if (400..500).contains(code) => answer(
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
            prw_errors::report(state_dir, &error);
            let message = match fail {
                Fail::Refused(_) | Fail::NoLogin(_) => "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again.".to_string(),
                Fail::Failed { line, .. } => format!("Jira did not answer well ({line}). The draft is kept: try again in a minute."),
            };
            answer(409, &message, json!({}))
        }
    }
}

/// 409 when the draft changed after the preview you pressed in (`version` its version).
fn stale(found: &Value, version: Option<i64>) -> Option<(u16, Value)> {
    version
        .filter(|version| Some(*version) != found["version"].as_i64())
        .map(|_| {
            answer(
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
    let kinds = match plan::link_types(jira) {
        Ok(kinds) => kinds,
        Err(why) => return given.iter().map(|one| said(one, &why)).collect(),
    };
    let mut undone = Vec::new();
    for one in given {
        let sent = plan::link_id(&kinds, one["kind"].as_str().unwrap_or("")).and_then(|(name, inward)| {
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
fn take(conn: &mut Connection, chat: &str) -> Result<Value, (u16, Value)> {
    let (found, taken) = draft::update(conn, chat, |one| {
        let free = one["pressing"] != true;
        if free {
            one["pressing"] = json!(true);
        }
        free
    })
    .map_err(|why| answer(500, &why.to_string(), json!({})))?;
    if taken {
        Ok(found)
    } else {
        Err(answer(409, "It is being sent now.", json!({})))
    }
}

fn release(conn: &mut Connection, chat: &str) {
    let _ = draft::update(conn, chat, |one| one["pressing"] = json!(false));
}

fn finish(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &str,
    (line, link): (&str, &str),
    now: i64,
) {
    let _ = Chat::add(
        conn,
        chat,
        "app",
        "status",
        line,
        &json!({"link": link}),
        now,
    );
    draft::drop(conn, chat);
    if let Some(record) = Chat::get(conn, chat) {
        let _ = prw_chat::session::close(state_dir, conn, &record, now);
    }
}

/// What the asking session hears once its ticket exists: the key, the ask it answers, the story it is a subtask of, whether
/// it is yours, and where to put it.
fn told(key: &str, ask: &Value, yours: bool) -> String {
    let field = |name: &str| ask[name].as_str().unwrap_or("");
    let owner = if yours { ", assigned to your user" } else { "" };
    format!(
        "PR Watch: {key} is created for your ask {} \"{}\": a subtask of {}{owner}. Put it in the story's status comment \
         under Waiting on; its work starts from My tickets in its own repo. Go on with yours.",
        field("id"),
        field("what"),
        field("story"),
    )
}

/// The ticket the asking session is told about: the ask of that chat is created, and its session hears the key.
/// `yours`: the new ticket is assigned to you.
fn asked_for(state_dir: &StateDir, conn: &mut Connection, chat: &str, (key, yours): (&str, bool)) {
    let Some(ask) = prw_tickets::asks::all(conn)
        .into_iter()
        .find(|one| one["chat"] == chat && one["state"] == "chat")
    else {
        return;
    };
    let id = ask["id"].as_str().unwrap_or("");
    prw_tickets::asks::edit(conn, id, &[], |one| {
        one["state"] = json!("created");
        one["created"] = json!(key);
    });
    let host = record::get(conn, ask["session"].as_str().unwrap_or(""))
        .ok()
        .flatten()
        .filter(|one| one.state != "ended")
        .map(|one| one.host);
    if let Some(host) = host {
        if Client::new(state_dir)
            .send(&host, &told(key, &ask, yours))
            .is_ok()
        {
            prw_tickets::asks::edit(conn, id, &[], |one| one["told"] = json!(true));
        }
    }
}

/// Create the ticket of the chat's draft, one press at a time.
pub fn create(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &str,
    (anyway, version): (bool, Option<i64>),
    now: i64,
) -> (u16, Value) {
    let Some(found) = draft::load(conn, chat).filter(|one| one["mode"] == "create") else {
        return answer(404, NOT_THERE, json!({}));
    };
    if let Some(refused) = stale(&found, version) {
        return refused;
    }
    let given = &found["fields"];
    let text = |name: &str| given[name].as_str().unwrap_or("").to_string();
    for (name, value) in [("summary", text("summary")), ("project", text("project"))] {
        if value.is_empty() {
            return answer(
                409,
                &format!("The draft has no {name} yet. Ask in the chat."),
                json!({}),
            );
        }
    }
    if !text("looks-like").is_empty() && !anyway {
        let like = text("looks-like");
        return answer(
            409,
            &format!("{like} looks close. Create anyway?"),
            json!({"duplicate": like}),
        );
    }
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(fail) => return failed(state_dir, &fail, "the new ticket"),
    };
    let found = match take(conn, chat) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let sent = send(state_dir, &jira, &found);
    let (key, yours) = match sent {
        Ok(made) => made,
        Err(refused) => {
            release(conn, chat);
            return refused;
        }
    };
    let link = format!("{}/browse/{key}", jira.site());
    let undone = links(
        &jira,
        &key,
        given["links"].as_array().map_or(&[][..], Vec::as_slice),
    );
    asked_for(state_dir, conn, chat, (&key, yours));
    let more = if undone.is_empty() {
        String::new()
    } else {
        format!(" · not linked: {}", undone.join("; "))
    };
    finish(
        state_dir,
        conn,
        chat,
        (&format!("{key} created · {link}{more}"), &link),
        now,
    );
    answer(
        200,
        &format!("{key} created."),
        json!({"key": key, "link": link, "notLinked": undone}),
    )
}

/// The one create: the project's screen, the sibling, the draft's own values, then one POST. The key it made, and whether
/// the ticket is assigned to you.
fn send(state_dir: &StateDir, jira: &Jira, found: &Value) -> Result<(String, bool), (u16, Value)> {
    let said = |why: Error| answer(409, &why.to_string(), json!({}));
    let given = &found["fields"];
    let project = given["project"].as_str().unwrap_or("");
    let (type_id, meta) =
        plan::createmeta(jira, project, given["type"].as_str().unwrap_or("Task")).map_err(said)?;
    let like = plan::sibling(jira, given["like"].as_str().unwrap_or("")).map_err(said)?;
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
            let story = plan::sibling(jira, parent).map_err(said)?;
            if story["assignee"]["accountId"] == me.as_str() {
                draft["fields"]["assignee"] = json!("me");
            }
        }
    }
    let fields = plan::fields_of(&draft, &type_id, &meta, &like, me.as_deref().unwrap_or(""))
        .map_err(said)?;
    let lacks = plan::missing(&meta, &fields);
    if !lacks.is_empty() {
        let names: Vec<&str> = lacks
            .iter()
            .filter_map(|one| one["name"].as_str())
            .collect();
        return Err(answer(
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
        .map_err(|fail| failed(state_dir, &fail, "the new ticket"))
}

/// Change the ticket of the chat's edit draft: its summary and, when the draft has a body, its description. The ticket is
/// read again first; one changed since it was read goes back to you with its new before.
pub fn update(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &str,
    version: Option<i64>,
    now: i64,
) -> (u16, Value) {
    let Some(found) = draft::load(conn, chat).filter(|one| one["mode"] == "edit") else {
        return answer(404, NOT_THERE, json!({}));
    };
    if let Some(refused) = stale(&found, version) {
        return refused;
    }
    let key = found["key"].as_str().unwrap_or("").to_string();
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(fail) => return failed(state_dir, &fail, &format!("the change to {key}")),
    };
    let found = match take(conn, chat) {
        Ok(found) => found,
        Err(refused) => return refused,
    };
    let sent = (|| {
        let now_in_jira = jira.get(&format!("/rest/api/3/issue/{key}"))?["fields"].clone();
        if now_in_jira["updated"] != found["before"]["updated"] {
            let again = json!({"summary": now_in_jira["summary"], "updated": now_in_jira["updated"],
                "body": adf::plain(&now_in_jira["description"]).trim()});
            let _ = draft::update(conn, chat, |one| one["before"] = again);
            return Ok(Some(answer(
                409,
                "Changed in Jira since it was read: check the before and after again.",
                json!({"changedInJira": true}),
            )));
        }
        let mut fields = json!({"summary": found["fields"]["summary"]});
        if found["body"].as_str().is_some_and(|body| !body.is_empty()) {
            fields["description"] = prw_jira::markdown_to_adf(found["body"].as_str().unwrap_or(""));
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
            draft::drop(conn, chat);
            let _ = Chat::add(
                conn,
                chat,
                "app",
                "status",
                &format!("{key} updated · {link}"),
                &json!({"link": link}),
                now,
            );
            // the Ticket chat stays; the New ticket chat ends with its ticket
            if Chat::get(conn, chat).is_some_and(|record| record.spec == NEW_TICKET) {
                if let Some(record) = Chat::get(conn, chat) {
                    let _ = prw_chat::session::close(state_dir, conn, &record, now);
                }
            }
            answer(
                200,
                &format!("{key} updated."),
                json!({"key": key, "link": link}),
            )
        }
        Ok(Some(refused)) => {
            release(conn, chat);
            refused
        }
        Err(fail) => {
            release(conn, chat);
            failed(state_dir, &fail, &format!("the change to {key}"))
        }
    }
}
