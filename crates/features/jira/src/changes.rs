//! `prw jira changes [--mark] <KEY>...`: what changed since the baseline, the last `--mark` else the local export's
//! `updated`. One search reads every issue's `updated`; only the issues that moved get their changelog and comments
//! read. `--mark` records "seen up to now" for each issue in `<tickets_dir>/.jira-seen.json`.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset};
use prw_core::jira::Jira;
use prw_core::wire::{usage, Failure, Reply};
use serde_json::Value;

use crate::{failure, Filing, IssueXml, Word};

const TEXT_FIELDS: [&str; 4] = [
    "description",
    "summary",
    "Acceptance Criteria",
    "environment",
];
const MOST: usize = 40;

/// What changed on some issues since the baseline.
pub(crate) struct Changes<'a> {
    pub keys: &'a [&'a str],
}

impl Changes<'_> {
    fn time(text: &str) -> Option<DateTime<FixedOffset>> {
        let text = text.trim();
        // Jira's own: 2026-10-28T10:00:00.000+0200, the fraction dropped
        let plain = match (text.find('.'), text.rfind(['+', '-'])) {
            (Some(dot), Some(zone)) if zone > dot => format!("{}{}", &text[..dot], &text[zone..]),
            _ => text.to_string(),
        };
        DateTime::parse_from_str(&plain, "%Y-%m-%dT%H:%M:%S%z")
            .or_else(|_| DateTime::parse_from_rfc2822(text))
            .ok()
    }

    fn seen_file(tickets: &Path) -> PathBuf {
        tickets.join(".jira-seen.json")
    }

    /// The `<updated>` of the local export of `key`, found anywhere under the tickets folder.
    fn export_updated(folder: &Path, key: &str) -> Option<(DateTime<FixedOffset>, String)> {
        for entry in fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = Self::export_updated(&path, key) {
                    return Some(found);
                }
            } else if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy() == format!("{key}.xml"))
            {
                let text = fs::read_to_string(&path).unwrap_or_default();
                let it = &text[text.find("<item>").unwrap_or(0)..];
                if let Some(when) = Self::time(IssueXml::of(it).field("updated")) {
                    return Some((when, format!("export {}", path.display())));
                }
            }
        }
        None
    }

    /// The changed lines of two texts: `-` removed and `+` added, the first MOST, each indented.
    fn text_diff(before: &str, after: &str) -> String {
        let (old, new): (Vec<&str>, Vec<&str>) =
            (before.lines().collect(), after.lines().collect());
        let mut common = vec![vec![0usize; new.len() + 1]; old.len() + 1];
        for i in (0..old.len()).rev() {
            for j in (0..new.len()).rev() {
                common[i][j] = if old[i] == new[j] {
                    common[i + 1][j + 1] + 1
                } else {
                    common[i + 1][j].max(common[i][j + 1])
                };
            }
        }
        let (mut i, mut j, mut lines) = (0, 0, Vec::new());
        while i < old.len() || j < new.len() {
            if i < old.len() && j < new.len() && old[i] == new[j] {
                (i, j) = (i + 1, j + 1);
            } else if j < new.len() && (i == old.len() || common[i][j + 1] >= common[i + 1][j]) {
                lines.push(format!("+{}", new[j]));
                j += 1;
            } else {
                lines.push(format!("-{}", old[i]));
                i += 1;
            }
        }
        lines.retain(|line| !line[1..].trim().is_empty());
        let mut out: Vec<String> = lines
            .iter()
            .take(MOST)
            .map(|line| format!("      {}", line.chars().take(220).collect::<String>()))
            .collect();
        if lines.len() > MOST {
            out.push(format!("      … {} more lines", lines.len() - MOST));
        }
        out.join("\n")
    }

    fn who(author: &Value, me: &str) -> String {
        if author["accountId"].as_str() == Some(me) {
            "you".into()
        } else {
            author["displayName"].as_str().unwrap_or("?").into()
        }
    }

    fn changelog(
        jira: &Jira,
        key: &str,
        since: Option<DateTime<FixedOffset>>,
        me: &str,
    ) -> Result<String, Failure> {
        let mut out = String::new();
        let mut start = 0;
        loop {
            let page = jira
                .get(&format!(
                    "/rest/api/3/issue/{key}/changelog?startAt={start}&maxResults=100"
                ))
                .map_err(failure)?;
            let values = page["values"].as_array().cloned().unwrap_or_default();
            for history in &values {
                let when = Self::time(history["created"].as_str().unwrap_or(""));
                if let (Some(since), Some(when)) = (since, when) {
                    if when <= since {
                        continue;
                    }
                }
                let stamp = when.map_or(String::new(), |when| {
                    when.format("%Y-%m-%d %H:%M").to_string()
                });
                for item in history["items"].as_array().into_iter().flatten() {
                    let field = item["field"].as_str().unwrap_or("");
                    let head =
                        format!("  {stamp}Z  {}  {field}", Self::who(&history["author"], me));
                    if TEXT_FIELDS.contains(&field) {
                        let diff = Self::text_diff(
                            item["fromString"].as_str().unwrap_or(""),
                            item["toString"].as_str().unwrap_or(""),
                        );
                        out.push_str(&if diff.is_empty() {
                            format!("{head}: whitespace or formatting only\n")
                        } else {
                            format!("{head}:\n{diff}\n")
                        });
                    } else {
                        let word = |name: &str| {
                            item[name]
                                .as_str()
                                .filter(|text| !text.is_empty())
                                .unwrap_or("-")
                                .to_string()
                        };
                        out.push_str(&format!(
                            "{head}: {} -> {}\n",
                            word("fromString"),
                            word("toString")
                        ));
                    }
                }
            }
            if page["isLast"].as_bool().unwrap_or(true) || values.is_empty() {
                return Ok(out);
            }
            start += values.len();
        }
    }

    pub(crate) fn run(self, word: &Word) -> Reply {
        let args = word.args();
        let keys: Vec<String> = self.keys.iter().map(|key| key.to_uppercase()).collect();
        let jira = word.open()?;
        let tickets = Filing::of(word.state_dir())?.dir().to_path_buf();
        let me = jira.get("/rest/api/3/myself").map_err(failure)?["accountId"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let mut seen: BTreeMap<String, String> = fs::read_to_string(Self::seen_file(&tickets))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let jql: String = keys.join(",").replace(' ', "");
        let found = jira
            .get(&format!("/rest/api/3/search/jql?jql=key%20in%20({jql})&fields=updated,summary,status&maxResults={}", keys.len()))
            .map_err(failure)?;
        let current: BTreeMap<String, Value> = found["issues"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|issue| Some((issue["key"].as_str()?.to_string(), issue["fields"].clone())))
            .collect();
        let mut out = String::new();
        for key in &keys {
            let Some(fields) = current.get(key) else {
                out.push_str(&format!("{key}  not found or no access\n"));
                continue;
            };
            let updated = Self::time(fields["updated"].as_str().unwrap_or(""));
            let status = fields["status"]["name"].as_str().unwrap_or("");
            let (baseline, source) = match seen.get(key) {
                Some(mark) => (Self::time(mark), "last --mark".to_string()),
                None => Self::export_updated(&tickets, key)
                    .map_or((None, "no baseline".into()), |(when, from)| {
                        (Some(when), from)
                    }),
            };
            if let (Some(base), Some(now)) = (baseline, updated) {
                if now <= base {
                    out.push_str(&format!(
                        "{key}  unchanged since {}Z ({source}) · {status}\n",
                        base.format("%Y-%m-%d %H:%M")
                    ));
                    continue;
                }
            }
            let since = baseline.map_or("ever (no baseline)".to_string(), |base| {
                format!("{}Z ({source})", base.format("%Y-%m-%d %H:%M"))
            });
            let title: String = fields["summary"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(70)
                .collect();
            out.push_str(&format!(
                "{key}  CHANGED since {since} · now {status} · {title}\n"
            ));
            out.push_str(&Self::changelog(&jira, key, baseline, &me)?);
            let comments = jira
                .get(&format!(
                    "/rest/api/3/issue/{key}/comment?orderBy=-created&maxResults=50"
                ))
                .map_err(failure)?;
            for comment in comments["comments"].as_array().into_iter().flatten() {
                let when = Self::time(
                    comment["updated"]
                        .as_str()
                        .or(comment["created"].as_str())
                        .unwrap_or(""),
                );
                if let (Some(base), Some(when)) = (baseline, when) {
                    if when <= base {
                        continue;
                    }
                }
                let stamp = when.map_or(String::new(), |when| {
                    when.format("%Y-%m-%d %H:%M").to_string()
                });
                out.push_str(&format!(
                    "  {stamp}Z  {}  comment\n",
                    Self::who(&comment["author"], &me)
                ));
            }
            if args.has("--mark") {
                seen.insert(key.clone(), fields["updated"].as_str().unwrap_or("").into());
            }
        }
        if args.has("--mark") {
            let text = serde_json::to_string_pretty(&seen).unwrap_or_default();
            fs::create_dir_all(&tickets)
                .map_err(|why| usage(format!("{}: {why}", tickets.display())))?;
            fs::write(Self::seen_file(&tickets), text)
                .map_err(|why| usage(format!("{}: {why}", Self::seen_file(&tickets).display())))?;
        }
        Ok(out)
    }
}
