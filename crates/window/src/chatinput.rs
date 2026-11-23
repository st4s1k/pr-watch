// What you are putting into a chat's box: the words, and the texts and files that go with them. A paste over 500 characters
// becomes a text row at once (its "Keep it in the message" puts it back as typed); a text added by hand has its own field and an
// optional name, so a long text stays out of the message; a file dropped on the chat is read whole. The session reads each text
// and file whole, by where `prw` kept it. Nothing here is sent: `body` is what a Send posts.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;

/// A paste past this many characters becomes a text row.
pub const LONG: usize = 500;
/// The most a file may be: `prw`'s own limit.
pub const BIGGEST: usize = 8 << 20;
/// The file endings a dropped file is shown as a picture for.
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"];

/// A text or a file waiting to be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Text {
        name: String,
        text: String,
        pasted: bool,
        shown: bool,
    },
    File {
        name: String,
        b64: String,
        picture: bool,
    },
}

impl Row {
    /// What the row is called: "Text: pasted text", or the file's name.
    pub fn title(&self) -> String {
        match self {
            Row::Text { name, pasted, .. } => {
                let said = if !name.is_empty() {
                    name
                } else if *pasted {
                    "pasted text"
                } else {
                    "untitled"
                };
                format!("Text: {said}")
            }
            Row::File { name, .. } => name.clone(),
        }
    }

    /// The row's size note: its characters for a text, "picture" or "file".
    pub fn note(&self) -> String {
        match self {
            Row::Text { text, .. } => Self::count(text),
            Row::File { picture: true, .. } => "picture".into(),
            Row::File { .. } => "file".into(),
        }
    }

    /// "1,234 characters".
    pub fn count(text: &str) -> String {
        let digits = text.chars().count().to_string();
        let mut grouped = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        format!("{grouped} characters")
    }

    /// The name that says what removing it removes.
    pub fn remove_name(&self) -> String {
        match self {
            Row::Text { name, .. } if name.is_empty() => "Remove the text".into(),
            Row::Text { name, .. } | Row::File { name, .. } => format!("Remove {name}"),
        }
    }
}

/// The panel of Attach › Text…: a name, optional, and the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddText {
    pub name: String,
    pub text: String,
}

/// The box of the chat open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatInput {
    pub text: String,
    pub rows: Vec<Row>,
    /// The Attach menu is open.
    pub menu: bool,
    pub adding: Option<AddText>,
    /// Why a file was left out.
    pub why: String,
}

impl ChatInput {
    /// Whether Send can send: the box is on, no send runs, and there are words or rows.
    pub fn ready(&self, off: bool, busy: bool) -> bool {
        !off && !busy && (!self.text.trim().is_empty() || !self.rows.is_empty())
    }

    /// What a Send posts: the words, the texts and the files.
    pub fn body(&self) -> Value {
        let texts: Vec<Value> = self
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Text { name, text, .. } => Some(json!({"name": name, "text": text})),
                Row::File { .. } => None,
            })
            .collect();
        let files: Vec<Value> = self
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::File { name, b64, .. } => Some(json!({"name": name, "b64": b64})),
                Row::Text { .. } => None,
            })
            .collect();
        json!({"text": self.text.trim(), "texts": texts, "files": files})
    }

    /// The box after a send that went.
    pub fn clear(&mut self) {
        self.text.clear();
        self.rows.clear();
        self.why.clear();
    }

    /// `said` quoted into the box, line by line, as a message's Quote does.
    pub fn quote(&mut self, said: &str) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        for line in said.split('\n') {
            self.text.push_str(&format!("> {line}\n"));
        }
    }

    /// A paste: past `LONG` characters it becomes a text row, and true says the box did not take the words.
    pub fn is_pasted_away(&mut self, pasted: &str) -> bool {
        if pasted.chars().count() <= LONG {
            return false;
        }
        self.rows.push(Row::Text {
            name: String::new(),
            text: pasted.to_string(),
            pasted: true,
            shown: false,
        });
        true
    }

    /// A pasted text row back in the words, after what you typed.
    pub fn keep_in(&mut self, at: usize) {
        if let Some(Row::Text { text, .. }) = self.rows.get(at).cloned() {
            if !self.text.is_empty() {
                self.text.push('\n');
            }
            self.text.push_str(&text);
            self.rows.remove(at);
        }
    }

    /// The text the panel made, a row.
    pub fn attach_text(&mut self) {
        if let Some(add) = self.adding.take() {
            self.rows.push(Row::Text {
                name: add.name.trim().to_string(),
                text: add.text,
                pasted: false,
                shown: false,
            });
        }
    }

    /// A file dropped on the chat: read whole, or left out with why when it is over 8 MB or cannot be read.
    pub fn attach_file(&mut self, name: &str, bytes: &[u8]) {
        self.why.clear();
        if bytes.len() > BIGGEST {
            self.why = format!("{name} is over 8 MB: send it another way.");
            return;
        }
        let picture = Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| PICTURES.iter().any(|kind| kind.eq_ignore_ascii_case(ext)));
        self.rows.push(Row::File {
            name: name.to_string(),
            b64: STANDARD.encode(bytes),
            picture,
        });
    }

    /// A file dropped by its place on disk.
    pub fn attach_path(&mut self, path: &Path) {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file");
        match std::fs::read(path) {
            Ok(bytes) => self.attach_file(name, &bytes),
            Err(why) => self.why = format!("{name} could not be read: {why}."),
        }
    }
}
