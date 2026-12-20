use crate::picturedialog::PictureDialog;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use eframe::egui::{Color32, ColorImage, ImageSource};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const LONG: usize = 200;
pub const PASTED_PICTURE: &str = "pasted picture.png";
pub const BIGGEST: usize = 8 << 20;
const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"];
static ROW_SERIAL: AtomicU64 = AtomicU64::new(0);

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
        bytes: Arc<[u8]>,
        uri: String,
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

    pub fn thumb(&self) -> Option<ImageSource<'static>> {
        match self {
            Row::File {
                name, bytes, uri, ..
            } if PictureDialog::draws(name) => Some(ImageSource::Bytes {
                uri: uri.clone().into(),
                bytes: Arc::clone(bytes).into(),
            }),
            Row::Text { .. } | Row::File { .. } => None,
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashCommand {
    Exit,
    Clear,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatInput {
    pub text: String,
    pub rows: Vec<Row>,
    pub menu: bool,
    pub adding: Option<AddText>,
    pub why: String,
    pub gone: Vec<String>,
    pub pending_paths: Vec<(std::path::PathBuf, bool)>,
}

impl ChatInput {
    pub fn ready(&self, off: bool, busy: bool) -> bool {
        !off && !busy && (!self.text.trim().is_empty() || !self.rows.is_empty())
    }

    pub fn slash_command(&self) -> Option<SlashCommand> {
        if !self.rows.is_empty() {
            return None;
        }
        match self.text.trim() {
            "/exit" => Some(SlashCommand::Exit),
            "/clear" => Some(SlashCommand::Clear),
            _ => None,
        }
    }

    pub fn send_data(&self) -> prw_answers::chat::ChatSend {
        let texts = self
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Text { name, text, .. } => Some(prw_answers::chat::ChatTextAttach {
                    name: name.clone(),
                    text: text.clone(),
                }),
                Row::File { .. } => None,
            })
            .collect();
        let files = self
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::File { name, bytes, .. } => Some(prw_answers::chat::ChatFileAttach {
                    name: name.clone(),
                    b64: STANDARD.encode(bytes),
                }),
                Row::Text { .. } => None,
            })
            .collect();
        prw_answers::chat::ChatSend {
            text: self.text.trim().to_string(),
            texts,
            files,
            start: false,
        }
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
                Row::File { name, bytes, .. } => {
                    Some(json!({"name": name, "b64": STANDARD.encode(bytes)}))
                }
                Row::Text { .. } => None,
            })
            .collect();
        json!({"text": self.text.trim(), "texts": texts, "files": files})
    }

    pub fn clear(&mut self) {
        self.text.clear();
        for row in std::mem::take(&mut self.rows) {
            self.forget(&row);
        }
        self.why.clear();
    }

    pub fn put_back(&mut self, held: ChatInput) {
        let since = std::mem::replace(&mut self.text, held.text);
        if !since.is_empty() {
            if !self.text.is_empty() {
                self.text.push('\n');
            }
            self.text.push_str(&since);
        }
        let later = std::mem::replace(&mut self.rows, held.rows);
        self.rows.extend(later);
        self.gone.extend(held.gone);
    }

    pub fn remove(&mut self, at: usize) {
        if at < self.rows.len() {
            let row = self.rows.remove(at);
            self.forget(&row);
        }
    }

    fn forget(&mut self, row: &Row) {
        if let Row::File { uri, .. } = row {
            self.gone.push(uri.clone());
        }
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

    pub fn attach_context(&mut self, name: &str, text: &str) {
        let name = name.trim();
        let duplicate = self.rows.iter().any(|row| {
            matches!(
                row,
                Row::Text {
                    name: existing_name,
                    text: existing_text,
                    ..
                } if existing_name == name && existing_text == text
            )
        });
        if duplicate {
            return;
        }
        self.rows.push(Row::Text {
            name: name.to_string(),
            text: text.to_string(),
            pasted: false,
            shown: false,
        });
    }

    pub fn attach_file_once(&mut self, name: &str, bytes: &[u8]) {
        let duplicate = self.rows.iter().any(|row| {
            matches!(
                row,
                Row::File {
                    name: existing_name,
                    bytes: existing_bytes,
                    ..
                } if existing_name == name && existing_bytes.as_ref() == bytes
            )
        });
        if !duplicate {
            self.attach_file(name, bytes);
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
        let serial = ROW_SERIAL.fetch_add(1, Ordering::Relaxed);
        self.rows.push(Row::File {
            name: name.to_string(),
            bytes: Arc::from(bytes),
            uri: format!("bytes://chat-row/{serial}/{name}"),
            picture,
        });
    }

    pub fn attach_picture(&mut self, picture: &ColorImage) {
        let pixels: Vec<u8> = picture
            .pixels
            .iter()
            .flat_map(Color32::to_srgba_unmultiplied)
            .collect();
        let [wide, high] = picture.size;
        let (Ok(wide), Ok(high)) = (u32::try_from(wide), u32::try_from(high)) else {
            self.why = "The pasted picture is too big: send it another way.".into();
            return;
        };
        let mut png = Vec::new();
        let encoder =
            PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
        match encoder.write_image(&pixels, wide, high, ExtendedColorType::Rgba8) {
            Ok(()) => self.attach_file(PASTED_PICTURE, &png),
            Err(why) => self.why = format!("The pasted picture could not be kept: {why}."),
        }
    }

    pub fn queue_path(&mut self, path: &Path, once: bool) {
        self.pending_paths.push((path.to_path_buf(), once));
    }
}
