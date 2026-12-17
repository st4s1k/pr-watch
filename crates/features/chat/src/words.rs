use prw_action::action::{ChatPost, ChatTool, Parsed};
use prw_core::log::OrLog;
use prw_store::chat::{Chat, ENDED};
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use serde_json::{json, Map, Value};

use crate::activity::TurnActivity;
use crate::after_push::AFTER_PUSH;
use crate::ask::Ask;
use crate::widget::Widget;

const MAX_FILE: u64 = 8 << 20;

pub struct Flags<'a> {
    pub file: Option<&'a str>,
    pub old: Option<&'a str>,
    pub new: Option<&'a str>,
    pub undo: Option<&'a str>,
    pub after_push: Option<&'a str>,
    pub sources: Vec<&'a str>,
    pub catalog: bool,
}

impl Flags<'_> {
    fn fields(&self) -> Map<String, Value> {
        let flags = self;
        let mut fields = Map::new();
        for (name, value) in [
            ("file", flags.file),
            ("old", flags.old),
            ("new", flags.new),
            ("undo", flags.undo),
        ] {
            if let Some(value) = value {
                fields.insert(name.into(), json!(value));
            }
        }
        let sources: Vec<Value> = flags
            .sources
            .iter()
            .map(|source| {
                let (label, link) = source.split_once('=').unwrap_or((source, ""));
                json!({"label": label, "link": link})
            })
            .collect();
        if !sources.is_empty() {
            fields.insert("sources".into(), Value::Array(sources));
        }
        fields
    }
}

pub struct ChatWord<'a> {
    me: &'a str,
    now: i64,
    flags: Flags<'a>,
}

impl<'a> ChatWord<'a> {
    pub fn new(flags: Flags<'a>, me: &'a str, now: i64) -> Self {
        Self { me, now, flags }
    }

    fn breaks(text: &str) -> String {
        let mut out = String::new();
        let mut inside = false;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '`' => {
                    inside = !inside;
                    out.push(c);
                }
                '\\' if !inside && chars.peek() == Some(&'n') => {
                    chars.next();
                    out.push('\n');
                }
                _ => out.push(c),
            }
        }
        out
    }

    fn widget(&self, conn: &mut Db, chat: &Chat, text: Option<&str>) -> Result<String, Failure> {
        if self.flags.catalog {
            return Widget::catalog();
        }
        let read;
        let lines: Vec<&str> = match (self.flags.file, text) {
            (Some(path), None) => {
                read =
                    std::fs::read_to_string(path).map_err(|why| usage(format!("{path}: {why}")))?;
                read.lines().collect()
            }
            (None, Some(line)) => vec![line],
            _ => return Err(usage(
                "a widget takes one A2UI message, --file with one message per line, or --catalog",
            )),
        };
        Widget::new(conn, chat, self.now).keep(&lines)
    }

    fn after_push(&self, kind: ChatTool) -> Result<Option<Value>, Failure> {
        let Some(said) = self.flags.after_push else {
            return Ok(None);
        };
        if kind != ChatTool::Say {
            return Err(usage("--after-push goes only with say"));
        }
        let wrong = || usage(format!("--after-push takes a PR as repo#n, not {said}"));
        let pr: PrKey = said.parse().map_err(|_| wrong())?;
        let key = PrKey::new(pr.repo_name().ok_or_else(wrong)?, pr.number());
        Ok(Some(json!({"pr": key.to_string(), "since": self.now})))
    }

    pub fn run(&self, conn: &mut Db, said: Parsed<ChatPost>) -> Result<String, Failure> {
        let (me, now) = (self.me, self.now);
        let ChatPost {
            chat: id,
            kind,
            text,
        } = said?;
        let chat = Chat::get(conn, id)
            .filter(|chat| chat.state != ENDED)
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        let told = !me.is_empty() && me != chat.session;
        let open = told.then(|| Ask::open(conn, &chat.id, me)).flatten();
        if told && (!matches!(kind, Ok(ChatTool::Ask | ChatTool::Say)) || open.is_none()) {
            return Err(usage(
                "a told session may only ask or say while its ask is open",
            ));
        }
        let kind = kind?;
        let after_push = self.after_push(kind)?;
        if kind == ChatTool::Widget {
            return self.widget(conn, &chat, text);
        }
        let text = text.map(Self::breaks).unwrap_or_default();
        if matches!(kind, ChatTool::Say | ChatTool::Ask) && text.trim().is_empty() {
            return Err(usage(format!(
                "{} needs its words in the quoted text; --file only attaches a file",
                kind.as_str()
            )));
        }
        let mut fields = self.flags.fields();
        if let Some(left) = after_push {
            fields.insert(AFTER_PUSH.into(), left);
        }
        if let Some(path) = fields
            .remove("file")
            .and_then(|path| path.as_str().map(String::from))
        {
            let size = std::fs::metadata(&path).map(|meta| meta.len()).ok();
            if size.is_none_or(|size| size > MAX_FILE) {
                return Err(usage(format!("{path} is not a file, or it is over 8 MB")));
            }
            fields.insert("file".into(), json!({"name": std::path::Path::new(&path).file_name().and_then(|n| n.to_str()), "path": path}));
        }
        if let Some(open) = open {
            fields.insert("from".into(), json!(me));
            if kind == ChatTool::Ask {
                open.asked_back(conn, now);
            } else {
                open.replied(conn);
            }
        } else if !chat.session.is_empty() && matches!(kind, ChatTool::Say | ChatTool::Ask) {
            let record = chat
                .session
                .parse()
                .ok()
                .and_then(|sid| prw_sessions::record::Record::get(conn, &sid).ok().flatten());
            if let Some(activity) =
                TurnActivity::collect(conn, &chat.session, record.as_ref(), now, false)
            {
                fields.insert("activity".into(), activity);
            }
            prw_sessions::did::Done::clear(conn, &chat.session).or_log("clear session turn");
        }
        let n = Chat::add(
            conn,
            &chat.id,
            "session",
            kind.as_str(),
            &text,
            &Value::Object(fields),
            now,
        )
        .map_err(usage)?;
        Ok(format!("kept {} #{n}\n", kind.as_str()))
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
