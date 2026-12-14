use super::procs::Proc;
use super::sessions::{Dirs, Own, Sessions};
use super::transcripts::project_folder;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::Timestamp;
use prw_core::cli::{log::SessionLog, logwho::LogWho, Cli};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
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
        command.match_indices(Cli::Claude.word()).any(|(i, word)| {
            let (before, after) = (&command[..i], &command[i + word.len()..]);
            (before.is_empty() || before.ends_with('/'))
                && (after.is_empty() || after.starts_with(' '))
        })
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
        let words = SessionLog::parse(Cli::Claude, &text)
            .into_iter()
            .filter(|e| e.who == LogWho::User && !e.meta)
            .map(|e| e.text.split_whitespace().collect::<Vec<_>>().join(" "))
            .find(|w| !w.is_empty() && !w.starts_with('<') && !w.starts_with("Caveat:"));
        match words {
            Some(w) => Self::trim_ask(&w),
            None => String::new(),
        }
    }

    fn trim_ask(text: &str) -> String {
        let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.chars().count() > MOST {
            format!(
                "{}…",
                collapsed
                    .chars()
                    .take(MOST - 1)
                    .collect::<String>()
                    .trim_end()
            )
        } else {
            collapsed
        }
    }

    fn is_interactive_agy(command: &str) -> bool {
        let mut words = command.split_whitespace();
        let Some(program) = words.next() else {
            return false;
        };
        let agy = Cli::Agy.word();
        let is_agy = program == agy || program.ends_with(&format!("/{agy}"));
        if !is_agy {
            return false;
        }
        if command.contains("agy-watchdog") || command.contains("pr-watch-session") {
            return false;
        }
        !words.any(|w| w == "--hub" || w == "-p" || w == "--prompt")
    }

    fn agy_label(command: &str, cwd: &str) -> String {
        if let Some((_, rest)) = command.split_once(" -i ") {
            let prompt = Self::trim_ask(rest);
            if !prompt.is_empty() {
                return prompt;
            }
        }
        let base = Path::new(cwd)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if base.is_empty() {
            Cli::Agy.word().to_string()
        } else {
            format!("{} ({base})", Cli::Agy.word())
        }
    }

    fn format_folder(&self, cwd: &str) -> String {
        if self.dirs.home.as_os_str().is_empty() {
            cwd.to_string()
        } else {
            cwd.replace(&*self.dirs.home.to_string_lossy(), "~")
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
        let folder = self.format_folder(&cwd);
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

    pub(super) fn read(
        &self,
        kept: &mut Kept,
        runner_pids: &HashSet<&str>,
        cwds: &dyn Fn(&[&str]) -> BTreeMap<String, String>,
    ) -> Sessions {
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
        self.add_agy(&mut made, runner_pids, cwds);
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

    fn add_agy(
        &self,
        made: &mut Sessions,
        runner_pids: &HashSet<&str>,
        cwds: &dyn Fn(&[&str]) -> BTreeMap<String, String>,
    ) {
        let agy_procs: Vec<&Proc> = self
            .table
            .iter()
            .filter(|p| {
                !runner_pids.contains(p.pid.as_str()) && Self::is_interactive_agy(&p.command)
            })
            .collect();
        if agy_procs.is_empty() {
            return;
        }
        let pids: Vec<&str> = agy_procs.iter().map(|p| p.pid.as_str()).collect();
        let cwd_map = cwds(&pids);
        for p in agy_procs {
            let cwd = cwd_map.get(&p.pid).map_or("", String::as_str);
            let own = Own {
                name: Self::agy_label(&p.command, cwd),
                folder: self.format_folder(cwd),
                state: "live".to_string(),
                pid: p.pid.clone(),
                sid: String::new(),
                minutes: i64::try_from(p.secs / 60).unwrap_or(0),
                by_hand: false,
            };
            if self.related(cwd) {
                made.yours.push(own);
            } else {
                made.others.push(own);
            }
        }
    }
}
