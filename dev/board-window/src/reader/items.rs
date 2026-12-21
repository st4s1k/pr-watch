use super::holds::{PAUSE_ROWS, RUNNERS};
pub use super::sizes::{Kind, Size};
use super::Kept;
use crate::room::plain;
use crate::Error;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Why {
    pub at: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Done {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    #[default]
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Priority; 4] = [
        Priority::Urgent,
        Priority::High,
        Priority::Medium,
        Priority::Low,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Medium => "medium",
            Priority::High => "high",
            Priority::Urgent => "urgent",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Medium => "Medium",
            Priority::High => "High",
            Priority::Urgent => "Urgent",
        }
    }

    pub fn of_word(word: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|p| p.word() == word)
    }

    pub fn of_label(label: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|p| p.label() == label)
    }

    pub fn goes_first(self) -> bool {
        self >= Priority::High
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub size: Size,
    pub kind: Kind,
    pub lane: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queued: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirmed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valuable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parked: Option<Why>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<Why>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done: Option<Done>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<Priority>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vip: Option<bool>,
    #[serde(skip)]
    pub legacy_content: Vec<String>,
}

impl Item {
    pub fn priority(&self) -> Priority {
        self.priority.unwrap_or(if self.vip == Some(true) {
            Priority::High
        } else {
            Priority::Medium
        })
    }

    pub(crate) fn with_priority(self, level: Priority, by: &str) -> Item {
        Item {
            priority: Some(level),
            priority_by: Some(by.to_string()),
            vip: None,
            ..self
        }
    }

    pub(crate) fn modern(mut self) -> Item {
        if self.vip.take() == Some(true) {
            self.priority.get_or_insert(Priority::High);
        }
        self
    }

    pub fn text_paths(&self) -> Vec<String> {
        if self.legacy_content.is_empty() {
            vec![format!("items/{}.md", self.id)]
        } else {
            self.legacy_content.clone()
        }
    }

    pub fn has_legacy_paths(&self) -> bool {
        let canonical = format!("items/{}.md", self.id);
        !self.legacy_content.is_empty()
            && (self.legacy_content.len() != 1 || self.legacy_content[0] != canonical)
    }

    pub fn read_md(&self, mut read: impl FnMut(&str) -> Option<String>) -> String {
        let paths = self.text_paths();
        let texts: Vec<String> = paths.iter().filter_map(|p| read(p)).collect();
        if texts.is_empty() && !self.legacy_content.is_empty() {
            let canonical = format!("items/{}.md", self.id);
            if !paths.iter().any(|p| p == &canonical) {
                return read(&canonical).unwrap_or_default();
            }
        }
        match texts.len() {
            0 => String::new(),
            1 => texts.into_iter().next().unwrap_or_default(),
            _ => super::parts::join_parts(&texts),
        }
    }

    pub(crate) fn queued_at(&self) -> Option<i64> {
        let at: jiff::civil::DateTime = self.queued.as_deref()?.replace(' ', "T").parse().ok()?;
        Some(
            at.to_zoned(jiff::tz::TimeZone::system())
                .ok()?
                .timestamp()
                .as_second(),
        )
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Listed<T> {
    pub rows: Vec<T>,
    #[serde(default)]
    pub bad: Vec<String>,
}

impl<T> Default for Listed<T> {
    fn default() -> Self {
        Listed {
            rows: vec![],
            bad: vec![],
        }
    }
}

pub(crate) fn lanes() -> impl Iterator<Item = (&'static str, &'static str)> {
    PAUSE_ROWS.into_iter().take(RUNNERS)
}

fn is_line(t: &str) -> bool {
    !t.trim().is_empty() && !t.contains('\n')
}

pub(super) fn is_id(t: &str) -> bool {
    let mut chars = t.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn is_legacy_path(t: &str) -> bool {
    t.starts_with("items/")
        && Path::new(t).extension().is_some_and(|e| e == "md")
        && t.len() > 9
        && !t.split('/').any(|p| p == "..")
}

fn is_at(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 16
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 => *c == b':',
            _ => c.is_ascii_digit(),
        })
}

pub(crate) fn is_sha(t: &str) -> bool {
    (7..=40).contains(&t.len()) && t.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn is_version(t: &str) -> bool {
    let parts: Vec<&str> = t.strip_prefix('v').unwrap_or("").split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}

fn line(name: &str, v: &str) -> Option<String> {
    (!is_line(v)).then(|| format!("{name} is not one non-empty line"))
}

fn lines(name: &str, v: &[String]) -> Option<String> {
    v.iter().find_map(|x| line(name, x))
}

fn at(name: &str, v: &str) -> Option<String> {
    (!is_at(v)).then(|| format!("{name} \"{v}\" is not a time YYYY-MM-DD HH:MM"))
}

fn ids(name: &str, v: &[String]) -> Option<String> {
    v.iter()
        .find(|x| !is_id(x))
        .map(|x| format!("{name} \"{x}\" is not an item id"))
}

fn needs_fault(v: &[String]) -> Option<String> {
    v.iter()
        .find(|x| !super::parts::is_need(x))
        .map(|x| format!("needs \"{x}\" is not an item id"))
}

fn why_fault(name: &str, w: Option<&Why>) -> Option<String> {
    let w = w?;
    at(&format!("{name}.at"), &w.at).or_else(|| line(&format!("{name}.why"), &w.why))
}

fn step_fault(s: &Step) -> Option<String> {
    ids("steps", std::slice::from_ref(&s.id))
        .or_else(|| line("a step's title", &s.title))
        .or_else(|| {
            s.done
                .as_deref()
                .filter(|d| !is_sha(d))
                .map(|d| format!("a step's done \"{d}\" is not a commit"))
        })
}

fn id_fault(item: &Item, stem: &str) -> Option<String> {
    if !is_id(&item.id) {
        return Some(format!(
            "id \"{}\" is not a name of letters, digits, . _ -",
            item.id
        ));
    }
    if item.id != stem {
        return Some(format!(
            "id \"{}\" is not its file name \"{stem}\"",
            item.id
        ));
    }
    None
}

fn fault(item: &Item) -> Option<String> {
    line("title", &item.title)
        .or_else(|| item.queued.as_deref().and_then(|q| at("queued", q)))
        .or_else(|| item.retry.as_deref().and_then(|v| line("retry", v)))
        .or_else(|| lines("confirmed", &item.confirmed))
        .or_else(|| lines("waits", &item.waits))
        .or_else(|| needs_fault(&item.needs))
        .or_else(|| {
            item.group
                .as_deref()
                .and_then(|g| ids("group", &[g.to_string()]))
        })
        .or_else(|| item.steps.iter().find_map(step_fault))
        .or_else(|| item.valuable.as_deref().and_then(|v| line("valuable", v)))
        .or_else(|| why_fault("parked", item.parked.as_ref()))
        .or_else(|| why_fault("cut", item.cut.as_ref()))
        .or_else(|| item.done.as_ref().and_then(done_fault))
}

fn done_fault(d: &Done) -> Option<String> {
    if d.sha.is_none() && d.version.is_none() {
        return Some("done is not {sha?, version?}, one at least".into());
    }
    let sha = d
        .sha
        .as_deref()
        .filter(|s| !is_sha(s))
        .map(|s| format!("done.sha \"{s}\" is not a commit"));
    sha.or_else(|| {
        d.version
            .as_deref()
            .filter(|v| !is_version(v))
            .map(|v| format!("done.version \"{v}\" is not vN.N.N"))
    })
}

pub fn check(text: &str, rel: &str, folder: &str) -> Result<Item, Error> {
    let at = |why: String| Error::Item {
        rel: rel.into(),
        why,
    };
    let mut json: serde_json::Value = serde_json::from_str(text).map_err(|e| at(e.to_string()))?;
    let legacy_content: Vec<String> = json
        .get("content")
        .and_then(serde_json::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(serde_json::Value::as_str)
                .filter(|p| is_legacy_path(p))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let Some(o) = json.as_object_mut() {
        o.remove("pinned");
        o.remove("content");
        if let Some(steps) = o.get_mut("steps").and_then(serde_json::Value::as_array_mut) {
            for step in steps {
                if let Some(so) = step.as_object_mut() {
                    so.remove("content");
                }
            }
        }
    }
    if let Some((key, _)) = json
        .as_object()
        .and_then(|o| o.iter().find(|(_, v)| v.is_null()))
    {
        return Err(at(format!("{key} is null, leave it out")));
    }
    let mut item: Item = serde_json::from_value(json).map_err(|e| at(e.to_string()))?;
    item.legacy_content = legacy_content;
    let file = rel.rsplit('/').next().unwrap_or(rel);
    let stem = file.strip_suffix(".json").unwrap_or(file);
    if let Some(why) = id_fault(&item, stem) {
        return Err(at(why));
    }
    if item.lane != folder {
        return Err(Error::WrongLane {
            rel: rel.into(),
            lane: item.lane,
            folder: folder.into(),
        });
    }
    match fault(&item) {
        Some(why) => Err(at(why)),
        None => Ok(item),
    }
}

pub fn folder(kept: &mut Kept, queue: &Path, sub: &str) -> Listed<(Item, String, PathBuf)> {
    read_folder(kept, queue, sub, true)
}

pub fn fields_in(kept: &mut Kept, queue: &Path, sub: &str) -> Listed<(Item, String, PathBuf)> {
    read_folder(kept, queue, sub, false)
}

fn read_folder(
    kept: &mut Kept,
    queue: &Path,
    sub: &str,
    with_md: bool,
) -> Listed<(Item, String, PathBuf)> {
    let mut out = Listed::default();
    let mut names: Vec<String> = match fs::read_dir(queue.join(sub)) {
        Ok(entries) => entries
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect(),
        Err(e) if e.kind() == ErrorKind::NotFound => return out,
        Err(e) => {
            out.bad.push(format!("{sub}: cannot list: {e}"));
            return out;
        }
    };
    names.retain(|n| Path::new(n).extension().is_some_and(|e| e == "json") && !n.starts_with('.'));
    names.sort();
    let lane = sub.rsplit('/').next().unwrap_or(sub);
    for name in names {
        let path = queue.join(sub).join(&name);
        let Some(text) = kept.read(&path) else {
            if path.exists() {
                out.bad.push(format!("{sub}/{name}: cannot read the file"));
            }
            continue;
        };
        match check(&text, &format!("{sub}/{name}"), lane) {
            Ok(item) => {
                let md = if with_md {
                    item.read_md(|rel| kept.read(&queue.join(rel)))
                } else {
                    String::new()
                };
                out.rows.push((item, md.trim().to_string(), path));
            }
            Err(why) => out.bad.push(why.to_string()),
        }
    }
    out
}

pub(crate) fn unread<T>(card: &str, lanes: &[(&'static str, Listed<T>)]) -> Vec<String> {
    let line = |(key, l): &(&str, Listed<T>)| {
        l.bad
            .iter()
            .map(|b| format!("{}'s {card}: {b}", super::done::name(key)))
            .collect::<Vec<_>>()
    };
    lanes.iter().flat_map(line).collect()
}

pub(crate) fn dots_off(title: &str) -> String {
    title.trim_end_matches('.').to_string()
}

pub(crate) fn title_words(title: &str) -> String {
    dots_off(title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn same_title(a: &str, b: &str) -> bool {
    title_words(a) == title_words(b)
}

pub(crate) fn titles(kept: &mut Kept, queue: &Path, sub: &str) -> Vec<String> {
    folder(kept, queue, sub)
        .rows
        .iter()
        .map(|(item, _, _)| plain(&item.title))
        .collect()
}
