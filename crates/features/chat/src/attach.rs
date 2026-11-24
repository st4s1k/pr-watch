use prw_core::statedir::StateDir;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

/// Bytes of one file kept with a message.
pub const MAX_FILE: usize = 8 << 20;

/// What came with a message: pasted texts `[{"name", "text"}]` and files `[{"name", "b64"}]`.
pub struct Offered<'a> {
    texts: &'a [Value],
    files: &'a [Value],
}

impl<'a> Offered<'a> {
    pub fn of(request: &'a Value) -> Self {
        let list = |name: &str| request[name].as_array().map_or(&[][..], Vec::as_slice);
        Offered {
            texts: list("texts"),
            files: list("files"),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.files.is_empty()
    }

    pub fn keep(&self, state_dir: &StateDir, chat: &str, n: i64) -> Vec<Value> {
        let attach = state_dir.chat_folder(chat).join("attach");
        let mut kept = Vec::new();
        let mut add = |name: String, data: &[u8], as_name: &str| {
            if let Some(path) = Self::write(&attach, n, as_name, data) {
                kept.push(json!({"name": name, "path": path}));
            }
        };
        for one in self.texts {
            let text = one["text"].as_str().unwrap_or("");
            if !text.is_empty() {
                add(
                    Self::name_of(one, "pasted text"),
                    text.as_bytes(),
                    "text.txt",
                );
            }
        }
        for one in self.files {
            let Ok(data) = STANDARD.decode(one["b64"].as_str().unwrap_or("")) else {
                continue;
            };
            if data.is_empty() || data.len() > MAX_FILE {
                continue;
            }
            let name = Self::name_of(one, "file");
            add(name.clone(), &data, &name);
        }
        kept
    }

    /// What the session is sent: your words, then each attachment by its name and where it is.
    pub fn told(text: &str, kept: &[Value]) -> String {
        let mut lines = vec![text.to_string()];
        lines.extend(kept.iter().map(|one| {
            format!(
                "[{}: {}]",
                one["name"].as_str().unwrap_or(""),
                one["path"].as_str().unwrap_or("")
            )
        }));
        lines.join("\n").trim().to_string()
    }

    /// `attach/<n>.<ext>` of the chat's folder: the extension of `name` (letters and digits, up to 8), else `bin`; `-<k>`
    /// before it when the first is taken. The file is written; its path.
    fn write(attach: &Path, n: i64, name: &str, data: &[u8]) -> Option<String> {
        let ext: String = name
            .rsplit_once('.')
            .map_or("", |(_, ext)| ext)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(8)
            .collect();
        let ext = if ext.is_empty() { "bin" } else { &ext };
        std::fs::create_dir_all(attach).ok()?;
        let mut path = attach.join(format!("{n}.{ext}"));
        let mut count = 1;
        while path.exists() {
            count += 1;
            path = attach.join(format!("{n}-{count}.{ext}"));
        }
        std::fs::write(&path, data).ok()?;
        Some(path.to_string_lossy().into_owned())
    }

    fn name_of(one: &Value, none: &str) -> String {
        let name = one["name"].as_str().unwrap_or("").trim();
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if base.is_empty() { none } else { base }.to_string()
    }
}
