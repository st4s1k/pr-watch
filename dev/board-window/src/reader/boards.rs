// The Released card's board rows (the read in Rust, part 11). The maintainer, 2026-10-13: "any changes pushed to the repo
// should be included into the release card and have a notification, I wanna see a notification when I improve ticketboard or
// devboard"; narrowed 2026-11-10: Released shows app releases (releases.rs), the Ticket board's pushes and the Devboard's
// updates. A Ticket board row is a main commit (origin/main, --first-parent, newest first) that changes its plugin.json: the
// version it has there ("Ticket board 0.37.4"). A version is read once per commit and kept in state/.progress-boards.json (a
// commit never changes). A Devboard row is one start of the window on new code (the restart record, whatsnew.rs), no git. A
// git call that fails, or a version it cannot read, is a line in `bad` and that row is left out.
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

/// The commits looked at, newest first
const READ: &str = "40";

/// The Ticket board's plugin.json: where it is now, then where it was before 2026-11-23 (the move to dev/ticketboard); an old
/// version keeps its row
const PLUGINS: [&str; 2] = [
    "dev/ticketboard/ticketboard/.claude-plugin/plugin.json",
    "plugins/ticketboard/ticketboard/.claude-plugin/plugin.json",
];
/// The name a board row's tag starts with
const NAME: &str = "Ticket board";

static SKIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(work\.md:|WORK\.md:|Merge |Release )").expect("a fixed pattern")
});
/// "Ticketboard 0.37.4: …": the line names the board already
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^ticket ?board( mod)? \d+\.\d+\.\d+: ").expect("a fixed pattern")
});

/// The tools folder and the moment the board rows are read at
pub(super) struct Boards<'a> {
    pub(super) tools: &'a Path,
    pub(super) now: &'a Zoned,
}

impl Boards<'_> {
    /// The version in a plugin.json's text; none when it has none
    fn version_of(json: &str) -> Option<String> {
        let v: Value = serde_json::from_str(json).ok()?;
        v["version"]
            .as_str()
            .filter(|v| !v.is_empty())
            .map(String::from)
    }

    /// The Ticket board's pushes to main and the Devboard's starts on new code, newest first among each; the reasons for the rows
    /// it could not make go to `bad`
    pub(super) fn read(&self, kept: &mut Kept, bad: &mut Vec<String>) -> Vec<Release> {
        let mut out = self.ticketboard(kept, bad);
        out.extend(self.devboard());
        out
    }

    /// One Devboard row for each start on new code the record holds that told something, newest first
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

    /// The plugin.json's text at a commit: at the new place, else at the old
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

    /// The Ticket board's own releases of main's newest commits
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
        let file = DevHome::of(&tools).join("state/.progress-boards.json");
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
            // node kept "" for a version it could not read: that is read again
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
