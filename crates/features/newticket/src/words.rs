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
use prw_jira::Match;
use serde_json::{json, Value};

use crate::draft::Draft;
use crate::plan::Plan;

/// The most a body may be, in bytes.
const MAX_BODY: usize = 1 << 20;

/// `prw ticket-draft` of one call.
pub struct DraftWords<'a> {
    state_dir: &'a StateDir,
    conn: &'a mut Connection,
    now: i64,
}

impl<'a> DraftWords<'a> {
    pub fn new(state_dir: &'a StateDir, conn: &'a mut Connection, now: i64) -> Self {
        Self {
            state_dir,
            conn,
            now,
        }
    }

    fn jira(&self) -> Result<Jira, Failure> {
        Jira::open(self.state_dir).map_err(|fail| usage(fail.to_string()))
    }

    /// Whether an account id: 24 or more hex digits, or Jira's `<prefix>:<uuid>` form.
    fn is_account_id(value: &str) -> bool {
        value.contains(':') || (value.len() >= 24 && value.chars().all(|c| c.is_ascii_hexdigit()))
    }

    /// Whether an assignee's text is kept as given: nobody, you, an account id, or `<id> (<name>)`.
    fn kept_as_given(value: &str) -> bool {
        let id_and_name = value
            .strip_suffix(')')
            .and_then(|rest| rest.split_once(" ("))
            .is_some_and(|(id, _)| !id.is_empty() && !id.contains(' '));
        value.is_empty() || value == "me" || Self::is_account_id(value) || id_and_name
    }

    /// The assignee a name gives: `<account id> (<name>)` when Jira has exactly one active person by that name; else why
    /// not, for the session to ask its user in the chat.
    fn assignee(value: &str, jira: &Jira) -> Result<String, Failure> {
        let found = Match::find(jira, value)
            .map_err(|fail| usage(format!("could not search Jira's people: {fail}")))?;
        match found {
        Match::One(one) if one["displayName"] == value => Ok(format!(
            "{} ({value})",
            one["accountId"].as_str().unwrap_or_default()
        )),
        Match::Several { ids, .. } => Err(usage(format!(
            "assignee not set: Jira has {} people named '{value}': {}. Ask your user in the chat which one, then set assignee='<id> ({value})'.",
            ids.len(),
            ids.join(", ")
        ))),
        Match::One(other) => Err(Self::not_named(value, &[other["displayName"].as_str().unwrap_or_default().to_string()])),
        Match::Nobody { names, .. } => Err(Self::not_named(value, &names)),
    }
    }

    fn not_named(value: &str, names: &[String]) -> Failure {
        let nearest = if names.is_empty() {
            String::new()
        } else {
            format!(" Nearest: {}.", names.join(", "))
        };
        usage(format!(
        "assignee not set: nobody in Jira is named exactly '{value}'.{nearest} Ask your user in the chat who it is."
    ))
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

    /// What Create would copy, leave and send, and what is still missing, as lines.
    fn plan_lines(&self, found: &Value) -> (String, Option<Value>) {
        if found["fields"]["project"] == "" {
            return ("Create: set project first\n".into(), None);
        }
        let planned = Jira::open(self.state_dir)
            .map_err(|fail| fail.to_string())
            .and_then(|jira| Plan::new(&jira).of(found).map_err(|why| why.to_string()));
        let plan = match planned {
            Ok(Some(plan)) => plan,
            Ok(None) => return (String::new(), None),
            Err(why) => {
                return (
                    format!("Create: unknown, Jira could not be read: {why}\n"),
                    None,
                )
            }
        };
        let list = |name: &str| -> String {
            plan[name]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let like = found["fields"]["like"].as_str().unwrap_or("");
        let mut out = format!(
            "Create copies from {like}: {}\nCreate leaves: {}\n",
            list("copied"),
            list("left")
        );
        for (id, value) in plan["sends"].as_object().into_iter().flatten() {
            out += &format!("Create sends: {id} = {value}\n");
        }
        out += &match list("missing") {
            lacks if lacks.is_empty() => "nothing is missing\n".to_string(),
            lacks => format!("missing: {lacks}\n"),
        };
        (out, Some(plan))
    }

    fn show(&mut self, chat: &Chat) -> String {
        let (found, _) = Draft::new(self.conn, &chat.id)
            .update(|_| ())
            .unwrap_or_default();
        let (lines, plan) = self.plan_lines(&found);
        let printed = format!("{}{lines}", Draft::lines(&found));
        let messages = Chat::messages(self.conn, &chat.id, 0);
        // A row your own message came after has lost its button (chat.js), so it does not count.
        let row = messages
            .iter()
            .rev()
            .find(|one| one["kind"] == "draft" && one["fields"]["version"] == found["version"])
            .filter(|row| {
                !messages
                    .iter()
                    .any(|one| one["who"] == "you" && one["n"].as_i64() > row["n"].as_i64())
            });
        let _ =
            Draft::new(self.conn, &chat.id).update(|one| one["plan"] = plan.unwrap_or(Value::Null));
        if let Some(row) = row {
            return format!("{printed}draft row #{} is already in the chat\n", row["n"]);
        }
        let what = if found["key"] == "" {
            found["fields"]["type"].as_str().unwrap_or("").to_string()
        } else {
            found["key"].as_str().unwrap_or("").to_string()
        };
        let count = Draft::criteria(found["body"].as_str().unwrap_or(""));
        let criteria = if count > 0 {
            format!(" · {count} criteria")
        } else {
            String::new()
        };
        let label = format!(
            "Draft {} · {what} · \"{}\"{criteria}",
            found["version"],
            Draft::short(found["fields"]["summary"].as_str().unwrap_or(""))
        );
        let n = Chat::add(
            self.conn,
            &chat.id,
            "session",
            "draft",
            "",
            &json!({"label": label, "version": found["version"]}),
            self.now,
        )
        .unwrap_or(0);
        format!("{printed}kept draft #{n}\n")
    }

    fn needs(&self, found: &Value) -> Result<String, Failure> {
        let given = &found["fields"];
        let project = given["project"].as_str().unwrap_or("");
        if project.is_empty() {
            return Ok(
                "set project first: Jira's create screen is read for a project and a type\n".into(),
            );
        }
        let jira = self.jira()?;
        let plan = Plan::new(&jira);
        let (type_id, meta) = plan
            .createmeta(project, given["type"].as_str().unwrap_or("Task"))
            .map_err(usage)?;
        let like = plan
            .sibling(given["like"].as_str().unwrap_or(""))
            .map_err(usage)?;
        let fields = Plan::fields_of(found, &type_id, &meta, &like, "me").map_err(usage)?;
        let asked = Plan::missing(&meta, &fields);
        if asked.is_empty() {
            return Ok("nothing is missing\n".into());
        }
        Ok(asked
            .iter()
            .map(|one| {
                let values = Plan::allowed(one);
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
    fn edit(&mut self, chat: &Chat, key: &str) -> Result<String, Failure> {
        let jira = self.jira()?;
        let read = jira
            .get(&format!("/rest/api/3/issue/{key}"))
            .map_err(|fail| usage(format!("could not read {key}: {}", fail)))?["fields"]
            .clone();
        let before = json!({"summary": read["summary"].as_str().unwrap_or(""), "updated": read["updated"].as_str().unwrap_or(""),
        "body": adf::plain(&read["description"]).trim()});
        Draft::new(self.conn, &chat.id)
            .update(|found| {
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
            self.conn,
            &chat.id,
            "session",
            "changed",
            &format!("Changed: now changing {key} instead of creating a ticket"),
            &json!({}),
            self.now,
        );
        Ok(format!("editing {key}\n"))
    }

    /// The tickets the Ticket chat of `chat` may edit: its own and its subtasks.
    fn own_tickets(&self, chat: &Chat) -> Vec<String> {
        prw_tickets::Others {
            key: chat.args["key"].as_str().unwrap_or(""),
        }
        .card(self.conn)
        .0
    }

    /// `prw ticket-draft ...` as the session `me` runs it (empty: a terminal). A call that names no chat or no word is
    /// said first. The chat and its session are checked next, then a Ticket chat is asked about the word, and only then
    /// is a word in a wrong shape said.
    pub fn run(&mut self, said: Parsed<TicketDraft>, me: &str) -> Result<String, Failure> {
        let TicketDraft { chat: id, asks } = said?;
        let chat = Chat::get(self.conn, id)
            .filter(|chat| {
                chat.state != ENDED && [NEW_TICKET, TICKET].contains(&chat.spec.as_str())
            })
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
        let editing = Draft::new(self.conn, id)
            .load()
            .is_some_and(|found| found["mode"] == "edit");
        if chat.spec == TICKET {
            let wanted = match &asks {
                Ok(DraftWord::Edit { key, .. }) => {
                    self.own_tickets(&chat).iter().any(|own| own == key)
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
                self.own_tickets(&chat).join(", ")
            )));
            }
        }
        match asks? {
            DraftWord::Set(pairs) => {
                let mut pairs: Vec<(String, String)> = pairs
                    .iter()
                    .map(|pair| Draft::parse(pair))
                    .collect::<Result<_, _>>()
                    .map_err(usage)?;
                if pairs.iter().any(|(name, _)| name == "link") {
                    let kinds = Plan::new(&self.jira()?).link_types().map_err(|why| {
                        usage(format!("could not read the site's link types: {why}"))
                    })?;
                    for (_, value) in pairs.iter().filter(|(name, _)| name == "link") {
                        let kind = value.rsplit_once(' ').map_or("", |(kind, _)| kind);
                        Plan::link_id(&kinds, kind).map_err(usage)?;
                    }
                }
                if pairs
                    .iter()
                    .any(|(name, value)| name == "assignee" && !Self::kept_as_given(value))
                {
                    let jira = self.jira()?;
                    for (_, value) in pairs
                        .iter_mut()
                        .filter(|(name, value)| name == "assignee" && !Self::kept_as_given(value))
                    {
                        *value = Self::assignee(value, &jira)?;
                    }
                }
                let (found, parts) = Draft::new(self.conn, id)
                    .update(|one| Draft::set_fields(one, &pairs))
                    .map_err(usage)?;
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Like(key) => {
                let pair = Draft::parse(&format!("like={key}")).map_err(usage)?;
                let (found, parts) = Draft::new(self.conn, id)
                    .update(|one| Draft::set_fields(one, &[pair]))
                    .map_err(usage)?;
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Body(text) => {
                let prw_chat::clean::Cleaned { text, cut } =
                    prw_chat::clean::Cleaned::of(&Self::body_of(text?)?);
                let (found, parts) = Draft::new(self.conn, id)
                    .update(|one| Draft::set_body(one, &text))
                    .map_err(usage)?;
                if !cut.is_empty() {
                    let _ = Chat::add(
                        self.conn,
                        id,
                        "app",
                        "status",
                        &format!("Cut from the draft: {}", cut.join(" and ")),
                        &json!({}),
                        self.now,
                    );
                }
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Edit { key, shape } => {
                shape?;
                if !Draft::is_key(key) {
                    return Err(usage(TicketDraft::USAGE));
                }
                self.edit(&chat, key)
            }
            DraftWord::Needs => {
                let (found, ()) = Draft::new(self.conn, id).update(|_| ()).map_err(usage)?;
                self.needs(&found)
            }
            DraftWord::Show(shape) => {
                shape?;
                Ok(self.show(&chat))
            }
        }
    }
}
