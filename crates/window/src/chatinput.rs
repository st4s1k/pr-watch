use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;

pub const LONG: usize = 500;
pub const BIGGEST: usize = 8 << 20;
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"];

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

    pub fn note(&self) -> String {
        match self {
            Row::Text { text, .. } => Self::count(text),
            Row::File { picture: true, .. } => "picture".into(),
            Row::File { .. } => "file".into(),
        }
    }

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

    pub fn remove_name(&self) -> String {
        match self {
            Row::Text { name, .. } if name.is_empty() => "Remove the text".into(),
            Row::Text { name, .. } | Row::File { name, .. } => format!("Remove {name}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddText {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatInput {
    pub text: String,
    pub rows: Vec<Row>,
    pub menu: bool,
    pub adding: Option<AddText>,
    pub why: String,
}

impl ChatInput {
    pub fn ready(&self, off: bool, busy: bool) -> bool {
        !off && !busy && (!self.text.trim().is_empty() || !self.rows.is_empty())
    }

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

    pub fn clear(&mut self) {
        self.text.clear();
        self.rows.clear();
        self.why.clear();
    }

    pub fn quote(&mut self, said: &str) {
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        for line in said.split('\n') {
            let _ = writeln!(self.text, "> {line}");
        }
    }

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

    pub fn keep_in(&mut self, at: usize) {
        if let Some(Row::Text { text, .. }) = self.rows.get(at).cloned() {
            if !self.text.is_empty() {
                self.text.push('\n');
            }
            self.text.push_str(&text);
            self.rows.remove(at);
        }
    }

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
