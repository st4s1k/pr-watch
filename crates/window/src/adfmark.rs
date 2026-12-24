use crate::adfpart::{AdfPicture, Part};
use serde_json::{json, Map, Value};

const BLOCKS: [&str; 11] = [
    "doc",
    "paragraph",
    "heading",
    "codeBlock",
    "bulletList",
    "orderedList",
    "listItem",
    "blockquote",
    "rule",
    "table",
    "tableRow",
];

const CELLS: [&str; 2] = ["tableHeader", "tableCell"];

const INLINE_NODES: [&str; 2] = ["text", "hardBreak"];

const MEDIA: [&str; 4] = ["mediaSingle", "mediaGroup", "media", "mediaInline"];

const PICTURES: [&str; 2] = ["media", "mediaInline"];

const SAFE: [&str; 3] = ["http://", "https://", "mailto:"];

const INLINE: [char; 12] = ['\\', '`', '*', '_', '[', ']', '<', '>', '#', '|', '~', '&'];

const LINE_START: [char; 3] = ['-', '+', '='];

const HREF: [char; 6] = [' ', '(', ')', '<', '>', '\\'];

pub struct AdfMark;

impl AdfMark {
    pub fn markdown(doc: &Value) -> String {
        match doc {
            Value::String(words) => Self::escaped(words),
            Value::Object(_) => Self::render_blocks(&Self::nodes(doc)),
            _ => String::new(),
        }
    }

    pub fn parts(doc: &Value) -> Vec<Part> {
        if !doc.is_object() {
            return vec![Part {
                markdown: Self::markdown(doc),
                pictures: Vec::new(),
            }];
        }
        let part = |blocks: &[Value], pictures| Part {
            markdown: Self::markdown(&json!({"type": "doc", "content": blocks})),
            pictures,
        };
        let blocks = Self::children(doc);
        let mut parts: Vec<Part> = Vec::new();
        let mut from = 0;
        for (at, block) in blocks.iter().enumerate() {
            let pictures = Self::pictures(block);
            if !pictures.is_empty() {
                let markdown =
                    Self::markdown(&json!({"type": "doc", "content": &blocks[from..=at]}));
                if markdown.is_empty() {
                    if let Some(last) = parts.last_mut().filter(|last| !last.pictures.is_empty()) {
                        last.pictures.extend(pictures);
                        from = at + 1;
                        continue;
                    }
                }
                parts.push(Part { markdown, pictures });
                from = at + 1;
            }
        }
        if from < blocks.len() || parts.is_empty() {
            parts.push(part(&blocks[from..], Vec::new()));
        }
        parts
    }

    pub fn has_table(node: &Value) -> bool {
        node["type"] == "table" || Self::children(node).iter().any(Self::has_table)
    }

    fn pictures(node: &Value) -> Vec<AdfPicture> {
        if PICTURES.contains(&node["type"].as_str().unwrap_or("")) {
            return vec![AdfPicture::of(node)];
        }
        Self::children(node)
            .iter()
            .flat_map(Self::pictures)
            .collect()
    }

    fn children(node: &Value) -> &[Value] {
        node["content"].as_array().map_or(&[], Vec::as_slice)
    }

    fn render_blocks(nodes: &[Value]) -> String {
        nodes
            .iter()
            .map(Self::render_block)
            .filter(|rendered| !rendered.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn render_block(node: &Value) -> String {
        match node["type"].as_str().unwrap_or("") {
            "bulletList" => Self::render_list(node, false),
            "orderedList" => Self::render_list(node, true),
            "blockquote" => {
                let body = Self::render_blocks(Self::children(node));
                let body = body.trim_end_matches('\n');
                if body.is_empty() {
                    return String::new();
                }
                let mut out = body
                    .split('\n')
                    .map(|line| {
                        if line.is_empty() {
                            ">".to_string()
                        } else {
                            format!("> {line}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                out.push('\n');
                out
            }
            _ => jc_adf::to_markdown(&json!({
                "type": "doc",
                "content": [node],
            })),
        }
    }

    fn render_list(node: &Value, ordered: bool) -> String {
        let start = node["attrs"]["order"].as_u64().unwrap_or(1);
        let items = Self::children(node);
        let mut rendered = Vec::with_capacity(items.len());
        for (idx, item) in items.iter().enumerate() {
            let marker = if ordered {
                format!("{}. ", start + idx as u64)
            } else {
                "- ".to_string()
            };
            let pad = " ".repeat(if ordered {
                marker.len().max(4)
            } else {
                marker.len()
            });
            let body = Self::render_blocks(Self::children(item));
            let body = body.trim_end_matches('\n');
            let mut out = String::new();
            for (line_idx, line) in body.split('\n').enumerate() {
                if line_idx == 0 {
                    out.push_str(&marker);
                    out.push_str(line);
                } else {
                    out.push('\n');
                    if !line.is_empty() {
                        out.push_str(&pad);
                        out.push_str(line);
                    }
                }
            }
            rendered.push(out);
        }
        let mut out = rendered.join("\n");
        if !out.is_empty() {
            out.push('\n');
        }
        out
    }

    fn nodes(parent: &Value) -> Vec<Value> {
        parent["content"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(Self::node)
            .collect()
    }

    fn node(node: &Value) -> Vec<Value> {
        let kind = node["type"].as_str().unwrap_or("");
        let attr = |name: &str| node["attrs"][name].as_str().map(str::to_string);
        match kind {
            "text" => vec![Self::text(node)],
            "panel" => vec![Self::with_content(node, "blockquote")],
            "mention" => Self::words(attr("text")),
            "emoji" => Self::words(attr("text").or_else(|| attr("shortName"))),
            "inlineCard" => Self::card(attr("url")),
            "hardBreak" | "codeBlock" => vec![node.clone()],
            _ if MEDIA.contains(&kind) => Vec::new(),
            _ if CELLS.contains(&kind) => vec![Self::cell(node, kind)],
            _ if BLOCKS.contains(&kind) => vec![Self::with_content(node, kind)],
            _ if node["content"].is_array() => Self::paragraphs(&Self::nodes(node)),
            _ => Self::words(attr("text")),
        }
    }

    fn with_content(node: &Value, kind: &str) -> Value {
        let mut kept = node.as_object().cloned().unwrap_or_default();
        kept.insert("type".into(), kind.into());
        if node["content"].is_array() {
            kept.insert("content".into(), Self::nodes(node).into());
        }
        Value::Object(kept)
    }

    fn cell(node: &Value, kind: &str) -> Value {
        let mut kept = Self::with_content(node, kind);
        let blocks: Vec<Value> = kept["content"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(Self::flat)
            .collect();
        kept["content"] = blocks.into();
        kept
    }

    fn flat(block: &Value) -> Vec<Value> {
        let content = block["content"].as_array().cloned().unwrap_or_default();
        if block["type"] == "codeBlock" {
            let words: String = content
                .iter()
                .filter_map(|node| node["text"].as_str())
                .collect();
            return Self::paragraphs(&Self::words(Some(words)));
        }
        if content.iter().any(Self::inline) {
            return Self::paragraphs(&content);
        }
        content.iter().flat_map(Self::flat).collect()
    }

    fn paragraphs(nodes: &[Value]) -> Vec<Value> {
        nodes
            .chunk_by(|one, next| Self::inline(one) && Self::inline(next))
            .flat_map(|run| {
                if Self::inline(&run[0]) {
                    vec![json!({"type": "paragraph", "content": run})]
                } else {
                    run.to_vec()
                }
            })
            .collect()
    }

    fn inline(node: &Value) -> bool {
        INLINE_NODES.contains(&node["type"].as_str().unwrap_or(""))
    }

    fn text(node: &Value) -> Value {
        let marks: Vec<Value> = node["marks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|mark| mark["type"] != "link" || Self::safe(&mark["attrs"]["href"]))
            .map(Self::link)
            .collect();
        let words = node["text"].as_str().unwrap_or("");
        let code = marks.iter().any(|mark| mark["type"] == "code");
        let mut kept = Map::new();
        kept.insert("type".into(), "text".into());
        kept.insert(
            "text".into(),
            if code {
                words.into()
            } else {
                Self::escaped(words).into()
            },
        );
        kept.insert("marks".into(), marks.into());
        Value::Object(kept)
    }

    fn words(text: Option<String>) -> Vec<Value> {
        text.filter(|words| !words.is_empty())
            .map(|words| json!({"type": "text", "text": Self::escaped(&words)}))
            .into_iter()
            .collect()
    }

    fn card(url: Option<String>) -> Vec<Value> {
        let Some(url) = url.filter(|url| !url.is_empty()) else {
            return Vec::new();
        };
        if !Self::safe(&Value::String(url.clone())) {
            return Self::words(Some(url));
        }
        vec![json!({
            "type": "text",
            "text": Self::escaped(&url),
            "marks": [{"type": "link", "attrs": {"href": Self::href(&url)}}],
        })]
    }

    fn safe(href: &Value) -> bool {
        let lower = href.as_str().unwrap_or("").to_ascii_lowercase();
        SAFE.iter().any(|start| lower.starts_with(start))
    }

    fn link(mark: &Value) -> Value {
        let mut kept = mark.clone();
        if let Some(href) = mark["attrs"]["href"].as_str() {
            kept["attrs"]["href"] = Self::href(href).into();
        }
        kept
    }

    fn href(url: &str) -> String {
        url.chars()
            .map(|letter| {
                if HREF.contains(&letter) {
                    format!("%{:02X}", letter as u32)
                } else {
                    letter.to_string()
                }
            })
            .collect()
    }

    fn escaped(words: &str) -> String {
        words
            .split('\n')
            .map(Self::escaped_line)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn escaped_line(line: &str) -> String {
        let body = line.trim_start_matches(' ');
        let start = line.len() - body.len();
        let digits = body.chars().take_while(char::is_ascii_digit).count();
        let marker = match body[digits..].chars().next() {
            Some(letter) if digits == 0 && LINE_START.contains(&letter) => Some(start),
            Some('.' | ')') if digits > 0 => Some(start + digits),
            _ => None,
        };
        line.char_indices()
            .map(|(at, letter)| {
                if INLINE.contains(&letter) || marker == Some(at) {
                    format!("&#{};", letter as u32)
                } else {
                    letter.to_string()
                }
            })
            .collect()
    }
}
