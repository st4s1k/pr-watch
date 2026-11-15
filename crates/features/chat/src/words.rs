//! `prw chat <id> say|ask|changed|working "<text>" [--file <path>] [--old <before> --new <after> --undo <token>]
//! [--source <label>=<link>]...`: what a chat's session shows in its thread. A kind that is not one of these is refused
//! (exit 2). A written `\n` outside backticks is a line break. The chat's own session posts; another session posts
//! `ask` (its ask stays open) or `say` (it closes the ask) only while it holds an open ask from this chat.
use prw_core::action::{ChatPost, ChatTool, Parsed};
use prw_core::chat::{Chat, ENDED};
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use serde_json::{json, Map, Value};

use crate::ask::Ask;
use crate::session::ChatSession;

/// The most a file kept with a message may be, in bytes.
const MAX_FILE: u64 = 8 << 20;

/// The flags of the word, as the top parsed them.
pub struct Flags<'a> {
    pub file: Option<&'a str>,
    pub old: Option<&'a str>,
    pub new: Option<&'a str>,
    pub undo: Option<&'a str>,
    pub sources: Vec<&'a str>,
}

impl Flags<'_> {
    /// The fields a message keeps from its flags: file, old, new, undo and the sources [{label, link}].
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

/// `prw chat` as one session runs it: the session (`me`), the time and the flags.
pub struct ChatWord<'a> {
    me: &'a str,
    now: i64,
    flags: Flags<'a>,
}

impl<'a> ChatWord<'a> {
    pub fn new(flags: Flags<'a>, me: &'a str, now: i64) -> Self {
        Self { me, now, flags }
    }

    /// `text` with each written `\n` outside backticks made a real line break.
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

    /// `prw chat ...` as the session `me` runs it (empty: a terminal), at `now`. A call in a wrong shape is said first; a kind that
    /// is no tool, after the chat and the session are checked.
    pub fn run(&self, conn: &mut Connection, said: Parsed<ChatPost>) -> Result<String, Failure> {
        let (me, now) = (self.me, self.now);
        let ChatPost {
            chat: id,
            kind,
            text,
        } = said?;
        let text = text.map(Self::breaks).unwrap_or_default();
        let mut fields = self.flags.fields();
        let chat = Chat::get(conn, id)
            .filter(|chat| chat.state != ENDED)
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        // the chat's own session, or a told one asking back or answering while its ask is open
        let told = !me.is_empty() && me != chat.session;
        let open = told.then(|| Ask::open(conn, &chat.id, me)).flatten();
        if told && (!matches!(kind, Ok(ChatTool::Ask | ChatTool::Say)) || open.is_none()) {
            return Err(usage(
                "a told session may only ask or say while its ask is open",
            ));
        }
        let kind = kind?;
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
        let _ = ChatSession::live(conn, &chat);
        Ok(format!("kept {} #{n}\n", kind.as_str()))
    }
}
