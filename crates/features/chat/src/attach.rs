use prw_answers::chat::ChatSend;
use prw_types::statedir::StateDir;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde_json::{json, Value};

pub const MAX_FILE: usize = 8 << 20;

enum OfferedKind<'a> {
    Values {
        texts: &'a [Value],
        files: &'a [Value],
    },
    Send(&'a ChatSend),
}

pub struct Offered<'a>(OfferedKind<'a>);

impl<'a> Offered<'a> {
    pub fn of(request: &'a Value) -> Self {
        let list = |name: &str| request[name].as_array().map_or(&[][..], Vec::as_slice);
        Offered(OfferedKind::Values {
            texts: list("texts"),
            files: list("files"),
        })
    }

    pub fn of_send(send: &'a ChatSend) -> Self {
        Offered(OfferedKind::Send(send))
    }

    pub fn is_empty(&self) -> bool {
        match self.0 {
            OfferedKind::Values { texts, files } => texts.is_empty() && files.is_empty(),
            OfferedKind::Send(send) => send.texts.is_empty() && send.files.is_empty(),
        }
    }

    pub fn keep(&self, state_dir: &StateDir, chat: &str, n: i64) -> Vec<Value> {
        let attach = state_dir.chat_folder(chat).join("attach");
        let mut kept = Vec::new();
        match self.0 {
            OfferedKind::Values { texts, files } => {
                for one in texts {
                    Self::keep_text(
                        &mut kept,
                        &attach,
                        n,
                        one["name"].as_str().unwrap_or(""),
                        one["text"].as_str().unwrap_or(""),
                    );
                }
                for one in files {
                    Self::keep_file(
                        &mut kept,
                        &attach,
                        n,
                        one["name"].as_str().unwrap_or(""),
                        one["b64"].as_str().unwrap_or(""),
                    );
                }
            }
            OfferedKind::Send(send) => {
                for one in &send.texts {
                    Self::keep_text(&mut kept, &attach, n, &one.name, &one.text);
                }
                for one in &send.files {
                    Self::keep_file(&mut kept, &attach, n, &one.name, &one.b64);
                }
            }
        }
        kept
    }

    fn keep_text(kept: &mut Vec<Value>, attach: &Path, n: i64, raw_name: &str, text: &str) {
        if text.is_empty() {
            return;
        }
        let name = Self::name_of(raw_name, "pasted text");
        if let Some(path) = Self::write(attach, n, "text.txt", text.as_bytes()) {
            kept.push(json!({"name": name, "path": path}));
        }
    }

    fn keep_file(kept: &mut Vec<Value>, attach: &Path, n: i64, raw_name: &str, b64: &str) {
        let Ok(data) = STANDARD.decode(b64) else {
            return;
        };
        if data.is_empty() || data.len() > MAX_FILE {
            return;
        }
        let name = Self::name_of(raw_name, "file");
        if let Some(path) = Self::write(attach, n, &name, &data) {
            kept.push(json!({"name": name, "path": path}));
        }
    }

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

    fn name_of(raw_name: &str, none: &str) -> String {
        let name = raw_name.trim();
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        if base.is_empty() { none } else { base }.to_string()
    }
}
