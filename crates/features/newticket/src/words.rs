//! `prw ticket-draft <chat> set <field>=<value>... | body "<markdown>" | edit <KEY> | needs | like <KEY> | show`: how a
//! chat's session builds its draft, the only way it does. `set` and `body` keep ONE Changed line per call, with Undo;
//! `show` posts the draft card; `needs` prints the fields Jira requires that nothing fills, each with its allowed
//! values. The Ticket chat gets only `edit` of its own ticket and its subtasks, then `body` and `set summary=`.

use prw_core::action::{DraftWord, Parsed, TicketDraft};
use prw_core::chat::{Chat, ENDED, NEW_TICKET, TICKET};
use prw_core::jira::{adf, Jira};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use serde_json::{json, Value};

use crate::{draft, plan};

/// The most a body may be, in bytes.
const MAX_BODY: usize = 1 << 20;

fn jira(state_dir: &StateDir) -> Result<Jira, Failure> {
    Jira::open(state_dir).map_err(|fail| usage(plan::failed(fail)))
}

/// One Changed line for what `parts` say, its Undo the version before; none: "nothing changed".
fn changed(conn: &mut Connection, chat: &str, parts: &[String], before: i64, now: i64) -> String {
    if parts.is_empty() {
        return "nothing changed\n".into();
    }
    let text = format!("Changed: {}", parts.join(" · "));
    let n = Chat::add(
        conn,
        chat,
        "session",
        "changed",
        &text,
        &json!({"undo": before.to_string()}),
        now,
    )
    .unwrap_or(0);
    format!("kept changed #{n}\n")
}

/// The body the command gives: its argument as the markdown, a written `\n` spelling a line break (Claude Code
/// refuses a quoted newline followed by `#`), or, for a one-line argument that is a file, the file's text.
fn body_of(text: &str) -> Result<String, Failure> {
    let text = if text.contains('\n') {
        text.to_string()
    } else if std::fs::metadata(text)
        .is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_BODY as u64)
    {
        std::fs::read_to_string(text).map_err(|why| usage(format!("{text}: {why}")))?
    } else if text.contains("\\n") {
        text.replace("\\n", "\n")
    } else {
        text.to_string()
    };
    Ok(text.chars().take(MAX_BODY).collect())
}

fn show(state_dir: &StateDir, conn: &mut Connection, chat: &Chat, now: i64) -> String {
    let (found, _) = draft::update(conn, &chat.id, |_| ()).unwrap_or_default();
    let plan = jira(state_dir)
        .ok()
        .and_then(|jira| plan::plan(&jira, &found).ok())
        .flatten();
    let what = if found["key"] == "" {
        found["fields"]["type"].as_str().unwrap_or("").to_string()
    } else {
        found["key"].as_str().unwrap_or("").to_string()
    };
    let count = draft::criteria(found["body"].as_str().unwrap_or(""));
    let criteria = if count > 0 {
        format!(" · {count} criteria")
    } else {
        String::new()
    };
    let label = format!(
        "Draft {} · {what} · \"{}\"{criteria}",
        found["version"],
        draft::short(found["fields"]["summary"].as_str().unwrap_or(""))
    );
    let n = Chat::add(
        conn,
        &chat.id,
        "session",
        "draft",
        "",
        &json!({"label": label, "version": found["version"]}),
        now,
    )
    .unwrap_or(0);
    let _ = draft::update(conn, &chat.id, |one| {
        one["plan"] = plan.unwrap_or(Value::Null)
    });
    format!("kept draft #{n}\n")
}

fn needs(state_dir: &StateDir, found: &Value) -> Result<String, Failure> {
    let given = &found["fields"];
    let project = given["project"].as_str().unwrap_or("");
    if project.is_empty() {
        return Ok(
            "set project first: Jira's create screen is read for a project and a type\n".into(),
        );
    }
    let jira = jira(state_dir)?;
    let (type_id, meta) =
        plan::createmeta(&jira, project, given["type"].as_str().unwrap_or("Task"))
            .map_err(usage)?;
    let like = plan::sibling(&jira, given["like"].as_str().unwrap_or("")).map_err(usage)?;
    let fields = plan::fields_of(found, &type_id, &meta, &like, "me").map_err(usage)?;
    let asked = plan::missing(&meta, &fields);
    if asked.is_empty() {
        return Ok("nothing is missing\n".into());
    }
    Ok(asked
        .iter()
        .map(|one| {
            let values = plan::allowed(one);
            let tail = if values.is_empty() {
                String::new()
            } else {
                format!(": {}", values.join(", "))
            };
            format!(
                "{} ({}){tail}\n",
                one["name"].as_str().unwrap_or(""),
                one["fieldId"].as_str().unwrap_or("")
            )
        })
        .collect())
}

/// The draft becomes a change of ticket `key`, read as it is now.
fn edit(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    key: &str,
    now: i64,
) -> Result<String, Failure> {
    let jira = jira(state_dir)?;
    let read = jira
        .get(&format!("/rest/api/3/issue/{key}"))
        .map_err(|fail| usage(format!("could not read {key}: {}", plan::failed(fail))))?["fields"]
        .clone();
    let before = json!({"summary": read["summary"].as_str().unwrap_or(""), "updated": read["updated"].as_str().unwrap_or(""),
        "body": adf::plain(&read["description"]).trim()});
    draft::update(conn, &chat.id, |found| {
        let other = found["mode"] == "edit" && found["key"] != key;
        found["mode"] = json!("edit");
        found["key"] = json!(key);
        found["before"] = before.clone();
        found["version"] = json!(found["version"].as_i64().unwrap_or(0) + 1);
        if other {
            found["body"] = json!("");
        }
        if other || found["fields"]["summary"] == "" {
            found["fields"]["summary"] = before["summary"].clone();
        }
    })
    .map_err(usage)?;
    let _ = Chat::add(
        conn,
        &chat.id,
        "session",
        "changed",
        &format!("Changed: now changing {key} instead of creating a ticket"),
        &json!({}),
        now,
    );
    Ok(format!("editing {key}\n"))
}

/// The tickets the Ticket chat of `chat` may edit: its own and its subtasks.
fn own_tickets(conn: &Connection, chat: &Chat) -> Vec<String> {
    prw_tickets::card(conn, chat.args["key"].as_str().unwrap_or("")).0
}

/// `prw ticket-draft ...` as the session `me` runs it (empty: a terminal). A call that names no chat or no word is
/// said first. The chat and its session are checked next, then a Ticket chat is asked about the word, and only then
/// is a word in a wrong shape said.
pub fn run(
    state_dir: &StateDir,
    conn: &mut Connection,
    said: Parsed<TicketDraft>,
    me: &str,
    now: i64,
) -> Result<String, Failure> {
    let TicketDraft { chat: id, asks } = said?;
    let chat = Chat::get(conn, id)
        .filter(|chat| chat.state != ENDED && [NEW_TICKET, TICKET].contains(&chat.spec.as_str()))
        .ok_or_else(|| {
            usage(format!(
                "chat {id} is not an open New ticket or Ticket chat"
            ))
        })?;
    if !me.is_empty() && me != chat.session {
        return Err(usage(format!(
            "only chat {id}'s own session runs `prw ticket-draft`"
        )));
    }
    let editing = draft::load(conn, id).is_some_and(|found| found["mode"] == "edit");
    if chat.spec == TICKET {
        let wanted = match &asks {
            Ok(DraftWord::Edit { key, .. }) => {
                own_tickets(conn, &chat).iter().any(|own| own == key)
            }
            Ok(DraftWord::Body(_) | DraftWord::Show(_)) => editing,
            Ok(DraftWord::Set(pairs)) => {
                editing && pairs.iter().all(|pair| pair.starts_with("summary="))
            }
            Ok(DraftWord::Like(_) | DraftWord::Needs) | Err(_) => false,
        };
        if !wanted {
            return Err(usage(format!(
                "the Ticket chat may only edit its own ticket and its subtasks: `edit <KEY>`, then `body` or `set summary=`, then `show`; {}'s family is {}",
                chat.args["key"].as_str().unwrap_or(""),
                own_tickets(conn, &chat).join(", ")
            )));
        }
    }
    match asks? {
        DraftWord::Set(pairs) => {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|pair| draft::parse(pair))
                .collect::<Result<_, _>>()
                .map_err(usage)?;
            if pairs.iter().any(|(name, _)| name == "link") {
                let kinds = plan::link_types(&jira(state_dir)?)
                    .map_err(|why| usage(format!("could not read the site's link types: {why}")))?;
                for (_, value) in pairs.iter().filter(|(name, _)| name == "link") {
                    let kind = value.rsplit_once(' ').map_or("", |(kind, _)| kind);
                    plan::link_id(&kinds, kind).map_err(usage)?;
                }
            }
            let (found, parts) =
                draft::update(conn, id, |one| draft::set_fields(one, &pairs)).map_err(usage)?;
            Ok(changed(
                conn,
                id,
                &parts,
                found["version"].as_i64().unwrap_or(1) - 1,
                now,
            ))
        }
        DraftWord::Like(key) => {
            let pair = draft::parse(&format!("like={key}")).map_err(usage)?;
            let (found, parts) =
                draft::update(conn, id, |one| draft::set_fields(one, &[pair])).map_err(usage)?;
            Ok(changed(
                conn,
                id,
                &parts,
                found["version"].as_i64().unwrap_or(1) - 1,
                now,
            ))
        }
        DraftWord::Body(text) => {
            let (text, cut) = prw_chat::clean::clean(&body_of(text?)?);
            let (found, parts) =
                draft::update(conn, id, |one| draft::set_body(one, &text)).map_err(usage)?;
            if !cut.is_empty() {
                let _ = Chat::add(
                    conn,
                    id,
                    "app",
                    "status",
                    &format!("Cut from the draft: {}", cut.join(" and ")),
                    &json!({}),
                    now,
                );
            }
            Ok(changed(
                conn,
                id,
                &parts,
                found["version"].as_i64().unwrap_or(1) - 1,
                now,
            ))
        }
        DraftWord::Edit { key, shape } => {
            shape?;
            if !draft::is_key(key) {
                return Err(usage(TicketDraft::USAGE));
            }
            edit(state_dir, conn, &chat, key, now)
        }
        DraftWord::Needs => {
            let (found, ()) = draft::update(conn, id, |_| ()).map_err(usage)?;
            needs(state_dir, &found)
        }
        DraftWord::Show(shape) => {
            shape?;
            Ok(show(state_dir, conn, &chat, now))
        }
    }
}
