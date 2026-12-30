use prw_action::action::{DraftWord, Parsed, TicketDraft};
use prw_core::cli::provider::Provider;
use prw_core::jira::adf;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_jira::{Match, Unnamed};
use prw_store::chat::{Chat, ENDED};
use prw_store::store::Db;
use prw_tickets::{LostPress, MadeInChat};
use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::api::NewTicketApi;
use crate::draft::Draft;
use crate::plan::Plan;
use crate::update::UpdateSends;
use crate::Error;

const MAX_BODY: usize = 1 << 20;
const NO_DRAFT: &str = "no draft to show: none is open in this chat\n";
const NOTHING_MISSING: &str = "nothing is missing\n";
const NO_DISCARD: &str = "no draft to discard: none is open in this chat\n";

pub struct DraftWords<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub conn: &'a mut Db,
    pub now: i64,
    pub board: &'a dyn TicketBoard,
}

impl DraftWords<'_> {
    fn kept_as_given(value: &str) -> bool {
        let id_and_name = value
            .strip_suffix(')')
            .and_then(|rest| rest.split_once(" ("))
            .is_some_and(|(id, _)| !id.is_empty() && !id.contains(' '));
        value.is_empty() || value == "me" || Match::is_account_id(value) || id_and_name
    }

    fn assignee(value: &str, board: &dyn TicketBoard) -> Result<String, Failure> {
        let unnamed = match Match::account_on(board, value) {
            Ok((id, name)) => return Ok(format!("{id} ({name})")),
            Err(unnamed) => unnamed,
        };
        let tail = match &unnamed {
            Unnamed::Several { name, .. } => format!(", then set assignee='<id> ({name})'"),
            Unnamed::Nobody { .. } | Unnamed::Unsearched(_) => String::new(),
        };
        Err(usage(format!("assignee not set: {unnamed}{tail}.")))
    }

    fn fits(path: &str) -> Result<bool, std::io::Error> {
        std::fs::metadata(path).map(|meta| meta.is_file() && meta.len() <= MAX_BODY as u64)
    }

    fn read_body(path: &str, named: &str) -> Result<String, Failure> {
        std::fs::read_to_string(path).map_err(|why| usage(format!("{named}: {why}")))
    }

    fn body_of(text: &str) -> Result<String, Failure> {
        let one_line = !text.contains('\n');
        if let Some(path) = text.strip_prefix('@').filter(|_| one_line) {
            return match Self::fits(path) {
                Ok(true) => Self::read_body(path, text),
                Ok(false) => Err(usage(format!(
                    "{text}: not a file of at most {MAX_BODY} bytes"
                ))),
                Err(why) => Err(usage(format!("{text}: {why}"))),
            };
        }
        let text = if !one_line {
            text.to_string()
        } else if Self::fits(text).unwrap_or(false) {
            Self::read_body(text, text)?
        } else if text.contains("\\n") {
            text.replace("\\n", "\n")
        } else {
            text.to_string()
        };
        Ok(text.chars().take(MAX_BODY).collect())
    }

    fn plan_lines(&self, found: &Value) -> (String, Option<Value>) {
        if Draft::is_edit(found) {
            return (String::new(), None);
        }
        if found["fields"]["project"] == "" {
            return ("Create: set project first\n".into(), None);
        }
        let planned = self
            .board
            .check_login()
            .map_err(|fail| fail.to_string())
            .and_then(|()| {
                Plan::new(self.board)
                    .of(found)
                    .map_err(|why| why.to_string())
            });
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
        let mut out = vec![format!(
            "Create copies from {like}: {}\nCreate leaves: {}\n",
            list("copied"),
            list("left")
        )];
        for (id, value) in plan["sends"].as_object().into_iter().flatten() {
            out.push(format!("Create sends: {id} = {value}\n"));
        }
        out.push(match list("missing") {
            lacks if lacks.is_empty() => NOTHING_MISSING.to_string(),
            lacks => format!("missing: {lacks}\n"),
        });
        (out.concat(), Some(plan))
    }

    fn open_draft(&mut self, chat: &str) -> Option<Value> {
        Draft::new(self.conn, chat)
            .load()
            .filter(|one| one["version"].as_i64() > Some(0))
    }

    fn waiting_asks(&self, found: &Value, chat: &Chat) -> String {
        let story = found["fields"]["parent"]
            .as_str()
            .filter(|story| !story.is_empty())
            .or_else(|| chat.args["key"].as_str().filter(|key| !key.is_empty()))
            .unwrap_or("");
        if story.is_empty() {
            return String::new();
        }
        let asks: Vec<String> = prw_tickets::Asks::listed(self.conn)
            .into_iter()
            .filter(|one| {
                one["story"] == story
                    && prw_tickets::Asks::LIVE.contains(&one["state"].as_str().unwrap_or(""))
            })
            .map(|one| {
                format!(
                    "{} \u{b7} {}",
                    one["id"].as_str().unwrap_or(""),
                    one["what"].as_str().unwrap_or("")
                )
            })
            .collect();
        if asks.is_empty() {
            String::new()
        } else {
            format!("waiting asks:\n{}\n", asks.join("\n"))
        }
    }

    fn show(&mut self, chat: &Chat) -> String {
        let Some(found) = self.open_draft(&chat.id) else {
            return NO_DRAFT.to_string();
        };
        let (lines, plan) = self.plan_lines(&found);
        let asks = self.waiting_asks(&found, chat);
        let printed = format!("{}{lines}{asks}", Draft::lines(&found));
        let messages = Chat::messages(self.conn, &chat.id, 0);
        let row = Draft::since_written(&messages)
            .iter()
            .rev()
            .find(|one| one["kind"] == "draft" && one["fields"]["version"] == found["version"])
            .filter(|row| {
                !messages
                    .iter()
                    .any(|one| one["who"] == "you" && one["n"].as_i64() > row["n"].as_i64())
            });
        Draft::new(self.conn, &chat.id)
            .update(|one| one["plan"] = plan.unwrap_or(Value::Null))
            .or_log("draft plan");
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
        if Draft::is_edit(found) {
            return Ok(NOTHING_MISSING.into());
        }
        let given = &found["fields"];
        let project = given["project"].as_str().unwrap_or("");
        if project.is_empty() {
            return Ok(
                "set project first: Jira's create screen is read for a project and a type\n".into(),
            );
        }
        self.board.check_login().map_err(usage)?;
        let plan = Plan::new(self.board);
        let (type_id, meta) = plan
            .createmeta(project, given["type"].as_str().unwrap_or("Task"))
            .map_err(usage)?;
        let like = plan
            .sibling(given["like"].as_str().unwrap_or(""))
            .map_err(usage)?;
        let fields = Plan::fields_of(found, &type_id, &meta, like.as_ref(), "me").map_err(usage)?;
        let asked = Plan::missing(&meta, &fields);
        if asked.is_empty() {
            return Ok(NOTHING_MISSING.into());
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
                format!("{} ({}){tail}\n", one.name, one.key)
            })
            .collect::<Vec<_>>()
            .concat())
    }

    fn edit(&mut self, chat: &Chat, key: &str) -> Result<String, Failure> {
        let ticket: TicketKey = key.parse()?;
        let read = self
            .board
            .read_ticket(&ticket, TicketScope::Full)
            .map_err(|fail| usage(format!("could not read {key}: {fail}")))?;
        let before = json!({
            "summary": read.summary,
            "updated": read.updated,
            "body": adf::plain(&read.description).trim()
        });
        self.conn
            .write(|tx| MadeInChat::keep_if_lost(tx, &ticket, &read.summary))
            .or_log("edited ticket note");
        let now = self.now;
        let dropped = Draft::new(self.conn, &chat.id)
            .update(|found| {
                if !Draft::being_sent(found, now) {
                    LostPress::keep_cut_off(found)?;
                }
                LostPress::keep_own_words(found)?;
                let other = Draft::is_edit(found) && found["key"] != key;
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
                Ok::<_, Error>(Draft::drop_unsent(found))
            })
            .and_then(|(_, dropped)| dropped)
            .map_err(usage)?;
        let left_out = UpdateSends::left_out(&dropped);
        let line = format!("Changed: now changing {key} instead of creating a ticket");
        Chat::add(
            self.conn,
            &chat.id,
            "session",
            "changed",
            &match &left_out {
                Some(left_out) => format!("{line} · {left_out}"),
                None => line,
            },
            &json!({}),
            self.now,
        )
        .or_log("edit ticket chat message");
        let left_out = left_out.map_or(String::new(), |left_out| format!("{left_out}\n"));
        Ok(format!("editing {key}\n{left_out}"))
    }

    fn press(&mut self, id: &str, update: bool, anyway: bool) -> Result<String, Failure> {
        let request = json!({"chat": id, "anyway": anyway});
        let found = Draft::new(self.conn, id).load();
        let mut api = NewTicketApi::new(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            self.conn,
            self.now,
        );
        let (status, answer) = match (found, update) {
            (None, _) => {
                let (_, gone) = api.read(&request);
                return match gone["written"]["message"].as_str() {
                    Some(said) => Ok(format!("{said} Nothing was sent again.\n")),
                    None => Err(usage(gone["message"].as_str().unwrap_or(""))),
                };
            }
            (Some(found), false) if Draft::is_edit(&found) => {
                return Err(usage(format!(
                    "this draft changes {}: run `update`",
                    found["key"].as_str().unwrap_or("")
                )));
            }
            (Some(found), true) if found["mode"] == "create" => {
                return Err(usage("this draft makes a new ticket: run `create`"));
            }
            (Some(_), false) => api.make(&request, self.board),
            (Some(_), true) => api.change(&request, self.board),
        };
        let message = answer["message"].as_str().unwrap_or("");
        if status == 200 {
            Ok(format!(
                "{message} {}\n",
                answer["link"].as_str().unwrap_or("")
            ))
        } else {
            Err(usage(message))
        }
    }

    pub fn run(&mut self, said: Parsed<TicketDraft>, me: &str) -> Result<String, Failure> {
        let TicketDraft { chat: id, asks } = said?;
        let chat = Chat::get(self.conn, id)
            .filter(|chat| chat.state != ENDED || matches!(asks, Ok(DraftWord::Discard)))
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        if !me.is_empty() && me != chat.session {
            return Err(usage(format!(
                "only chat {id}'s own session runs `ticket-workflow ticket-draft`"
            )));
        }
        match asks? {
            DraftWord::Set(pairs) => {
                let mut pairs: Vec<(String, String)> = pairs
                    .iter()
                    .map(|pair| Draft::parse(pair))
                    .collect::<Result<_, _>>()
                    .map_err(usage)?;
                if let Some(found) = Draft::new(self.conn, id).load() {
                    UpdateSends::takes(&found, &pairs).map_err(usage)?;
                }
                if pairs.iter().any(|(name, _)| name == "link") {
                    self.board.check_login().map_err(usage)?;
                    let kinds = Plan::new(self.board).link_types().map_err(|why| {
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
                    self.board.check_login().map_err(usage)?;
                    for (_, value) in pairs
                        .iter_mut()
                        .filter(|(name, value)| name == "assignee" && !Self::kept_as_given(value))
                    {
                        *value = Self::assignee(value, self.board)?;
                    }
                }
                let (found, parts) = Draft::new(self.conn, id).set(&pairs).map_err(usage)?;
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Like(key) => {
                let pair = Draft::parse(&format!("like={key}")).map_err(usage)?;
                let (found, parts) = Draft::new(self.conn, id).set(&[pair]).map_err(usage)?;
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Body(text) => {
                let text = Self::body_of(text?)?;
                let (found, parts) = Draft::new(self.conn, id)
                    .update(|one| Draft::set_body(one, &text))
                    .map_err(usage)?;
                Ok(Draft::new(self.conn, id).changed_line(&found, &parts, self.now))
            }
            DraftWord::Edit { key, shape } => {
                shape?;
                if key.parse::<TicketKey>().is_err() {
                    return Err(usage(Binary::said(TicketDraft::USAGE)));
                }
                self.edit(&chat, key)
            }
            DraftWord::Needs => match self.open_draft(id) {
                Some(found) => self.needs(&found),
                None => Ok(NO_DRAFT.to_string()),
            },
            DraftWord::Show(shape) => {
                shape?;
                Ok(self.show(&chat))
            }
            DraftWord::Create { anyway } => self.press(id, false, anyway),
            DraftWord::Update => self.press(id, true, false),
            DraftWord::Discard => {
                if Draft::new(self.conn, id).discard(self.now).map_err(usage)? {
                    Ok("draft discarded\n".into())
                } else {
                    Ok(NO_DISCARD.to_string())
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
