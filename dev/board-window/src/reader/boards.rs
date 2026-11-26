use super::donegit::{git, kept_git, MAIN};
use super::holds::iso;
use super::kept::save;
use super::releases::{Made, Release};
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::whatsnew;
use crate::Error;
use jiff::Zoned;
use regex::Regex;
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::LazyLock;

const READ: &str = "40";

const PLUGINS: [&str; 2] = [
    "dev/ticketboard/ticketboard/.claude-plugin/plugin.json",
    "plugins/ticketboard/ticketboard/.claude-plugin/plugin.json",
];
const NAME: &str = "Ticket board";

static SKIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(work\.md:|WORK\.md:|Merge |Release )").expect("a fixed pattern")
});
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^ticket ?board( mod)? \d+\.\d+\.\d+: ").expect("a fixed pattern")
});

pub(super) struct Boards<'a> {
    pub(super) tools: &'a Path,
    pub(super) now: &'a Zoned,
}

impl Boards<'_> {
    fn version_of(json: &str) -> Option<String> {
        let v: Value = serde_json::from_str(json).ok()?;
        v["version"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(String::from)
    }

    pub(super) fn read(&self, kept: &mut Kept, bad: &mut Vec<String>) -> Vec<Release> {
        let mut out = self.ticketboard(kept, bad);
        out.extend(self.devboard());
        out
    }

    fn devboard(&self) -> Vec<Release> {
        let mut rows: Vec<Release> = whatsnew::starts(self.tools)
            .into_iter()
            .filter_map(|s| {
                let at = s.at.filter(|_| !s.titles.is_empty())?;
                let when = When::said(jiff::Timestamp::from_second(at).ok()?, self.now);
                Some(Release {
                    made: Made::Devboard,
                    tag: "Devboard".into(),
                    at,
                    when,
                    titles: s.titles,
                    sha: s.sha,
                })
            })
            .collect();
        rows.reverse();
        rows
    }

    fn plugin_at(repo: &Path, sha: &str) -> Result<String, Error> {
        let shown = git(
            repo,
            &["show", &format!("{sha}:{}", PLUGINS[0])],
            "git show of a plugin.json",
        );
        shown.or_else(|_| {
            git(
                repo,
                &["show", &format!("{sha}:{}", PLUGINS[1])],
                "git show of a plugin.json",
            )
        })
    }

    fn ticketboard(&self, kept: &mut Kept, bad: &mut Vec<String>) -> Vec<Release> {
        let (tools, now) = (self.tools, self.now);
        let repo = tools.parent().unwrap_or(tools);
        let args = [
            "log",
            "--first-parent",
            "--format=%x00%H%x09%cI%x09%s",
            "-n",
            READ,
            "origin/main",
            "--",
            PLUGINS[0],
            PLUGINS[1],
        ];
        let log = match kept_git(kept, repo, MAIN, &args, "git log of main") {
            Ok(log) => log,
            Err(why) => {
                bad.push(format!("Released: {why}"));
                return vec![];
            }
        };
        let file = DevHome::of(tools).join("state/.progress-boards.json");
        let mut versions: Map<String, Value> = kept
            .json(&file)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let mut changed = false;
        let mut out = vec![];
        for block in log.split('\0').skip(1) {
            let mut head = block.lines().next().unwrap_or("").splitn(3, '\t');
            let (sha, time, subject) = (
                head.next().unwrap_or(""),
                head.next().unwrap_or(""),
                head.next().unwrap_or(""),
            );
            if sha.is_empty() || SKIP.is_match(subject) {
                continue;
            }
            let Some(at) = iso(time) else {
                bad.push(format!(
                    "Released: the time of commit {} does not read: \"{time}\"",
                    &sha[..sha.len().min(7)]
                ));
                continue;
            };
            let key = format!("{sha}:ticketboard");
            let version = match versions
                .get(&key)
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
            {
                Some(v) => v.to_string(),
                None => {
                    let text = Self::plugin_at(repo, sha);
                    match text.and_then(|t| {
                        Self::version_of(&t).ok_or_else(|| {
                            Error::Unread(format!(
                                "{} at {} has no version",
                                PLUGINS[0],
                                &sha[..7.min(sha.len())]
                            ))
                        })
                    }) {
                        Ok(v) => {
                            versions.insert(key, Value::from(v.clone()));
                            changed = true;
                            v
                        }
                        Err(why) => {
                            bad.push(format!("Released: {why}"));
                            continue;
                        }
                    }
                }
            };
            out.push(Release {
                made: Made::Ticketboard,
                tag: format!("{NAME} {version}"),
                at: at.as_second(),
                when: When::said(at, now),
                titles: vec![NAMED.replace(subject, "").into_owned()],
                sha: sha.to_string(),
            });
        }
        if changed {
            save(&file, &Value::Object(versions).to_string());
        }
        out
    }
}
