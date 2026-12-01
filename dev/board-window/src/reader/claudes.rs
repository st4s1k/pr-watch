use super::procs::Proc;
use super::sessions::{Dirs, Own, Sessions};
use super::transcripts::project_folder;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const SLACK_MS: i64 = 60_000;
const HEAD: u64 = 65_536;
const MOST: usize = 100;

pub(super) struct Claudes<'a> {
    pub(super) dirs: &'a Dirs,
    pub(super) table: &'a [Proc],
    pub(super) now: Timestamp,
}

impl Claudes<'_> {
    fn has_topic(&self, name: &str) -> bool {
        let tools = &self.dirs.tools;
        !name.is_empty()
            && !name.contains('/')
            && ["topics", "topics/done"].iter().any(|d| {
                DevHome::of(tools)
                    .join(d)
                    .join(format!("{name}.md"))
                    .exists()
            })
    }

    fn runs_claude(command: &str) -> bool {
        command.match_indices("claude").any(|(i, word)| {
            let (before, after) = (&command[..i], &command[i + word.len()..]);
            (before.is_empty() || before.ends_with('/'))
                && (after.is_empty() || after.starts_with(' '))
        })
    }

    fn typed(entry: &Value) -> String {
        if entry["type"] != "user" || entry["isMeta"] == true {
            return String::new();
        }
        let text = match &entry["message"]["content"] {
            Value::String(s) => s.clone(),
            Value::Array(parts) => parts
                .iter()
                .map(|c| {
                    if c["type"] == "text" {
                        c["text"].as_str().unwrap_or("")
                    } else {
                        ""
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        };
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.starts_with('<') || words.starts_with("Caveat:") {
            String::new()
        } else {
            words
        }
    }

    fn first_ask(&self, cwd: &str, sid: &str) -> String {
        if sid.is_empty() || cwd.is_empty() {
            return String::new();
        }
        let path = self
            .dirs
            .claude
            .join("projects")
            .join(project_folder(cwd))
            .join(format!("{sid}.jsonl"));
        let mut head = Vec::new();
        if File::open(path)
            .and_then(|f| f.take(HEAD).read_to_end(&mut head))
            .is_err()
        {
            return String::new();
        }
        let text = String::from_utf8_lossy(&head);
        let words = text
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .map(|e| Self::typed(&e))
            .find(|w| !w.is_empty());
        match words {
            Some(w) if w.chars().count() > MOST => format!(
                "{}…",
                w.chars().take(MOST - 1).collect::<String>().trim_end()
            ),
            Some(w) => w,
            None => String::new(),
        }
    }

    fn related(&self, cwd: &str) -> bool {
        let dirs = self.dirs;
        let tops: Vec<PathBuf> = [&dirs.clone, &dirs.work]
            .iter()
            .flat_map(|d| [Some((*d).clone()), fs::canonicalize(d).ok()])
            .flatten()
            .filter(|d| !d.as_os_str().is_empty())
            .collect();
        let inside = |p: &Path| tops.iter().any(|top| p.starts_with(top));
        !cwd.is_empty()
            && (inside(Path::new(cwd)) || fs::canonicalize(cwd).is_ok_and(|real| inside(&real)))
    }

    fn shown(&self, kept: &mut Kept, record: &Value) -> Own {
        let dirs = self.dirs;
        let text = |key: &str| record[key].as_str().unwrap_or("").to_string();
        let (cwd, sid) = (text("cwd"), text("sessionId"));
        let made_up = text("nameSource") == "derived" || text("name").is_empty();
        let asked = if made_up {
            self.ask_of(kept, &cwd, &sid)
        } else {
            String::new()
        };
        let state = if text("status").is_empty() {
            text("state")
        } else {
            text("status")
        };
        let folder = if dirs.home.as_os_str().is_empty() {
            cwd.clone()
        } else {
            cwd.replace(&*dirs.home.to_string_lossy(), "~")
        };
        let now_ms = self.now.as_millisecond();
        let started = record["startedAt"].as_i64().unwrap_or(now_ms);
        Own {
            name: if asked.is_empty() {
                text("name")
            } else {
                asked
            },
            folder,
            state,
            pid: record["pid"].to_string().trim_matches('"').to_string(),
            sid,
            minutes: (now_ms - started).div_euclid(60_000),
            by_hand: text("nameSource") == "user",
        }
    }

    fn ask_of(&self, kept: &mut Kept, cwd: &str, sid: &str) -> String {
        if let Some(found) = kept.asks.get(sid) {
            return found.clone();
        }
        let found = self.first_ask(cwd, sid);
        if !found.is_empty() {
            kept.asks.insert(sid.to_string(), found.clone());
        }
        found
    }

    fn running(&self, pid: &str) -> Option<i64> {
        let now_ms = self.now.as_millisecond();
        self.table
            .iter()
            .find(|p| p.pid == pid && Self::runs_claude(&p.command))
            .map(|p| now_ms - p.secs.cast_signed() * 1000)
    }

    pub(super) fn read(&self, kept: &mut Kept, runner_pids: &HashSet<&str>) -> Sessions {
        let dirs = self.dirs;
        let folder = dirs.claude.join("sessions");
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.retain(|f| f.is_file() && f.extension().is_some_and(|e| e == "json"));
        files.sort_by_key(|f| {
            (
                f.file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse::<u64>().ok()),
                f.clone(),
            )
        });
        let mut made = Sessions::default();
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let name = file
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            let Ok(record) = serde_json::from_str::<Value>(&text) else {
                let stem = name.trim_end_matches(".json");
                if self.running(stem).is_some() {
                    made.bad
                        .push(format!("Sessions: {} is not JSON", file.display()));
                }
                continue;
            };
            let pid = record["pid"].to_string().trim_matches('"').to_string();
            let live = matches!((self.running(&pid), record["startedAt"].as_i64()), (Some(at), Some(rec)) if at <= rec + SLACK_MS);
            if !live || runner_pids.contains(pid.as_str()) {
                continue;
            }
            let own = self.shown(kept, &record);
            if self.related(record["cwd"].as_str().unwrap_or("")) {
                made.yours.push(own);
            } else {
                made.others.push(own);
            }
        }
        made.cleanup = made
            .yours
            .iter()
            .filter(|o| {
                o.state == "idle"
                    && !o.by_hand
                    && !self.has_topic(&o.name)
                    && !o.pid.is_empty()
                    && !o.sid.is_empty()
            })
            .cloned()
            .collect();
        made
    }
}
