// The boards' and the tools' own releases (the read in Rust, part 11; twin of devboard/hooks/reader/boardreleases.ts). The
// maintainer, 2026-10-13: "any changes pushed to the repo should be included into the release card and have a notification,
// I wanna see a notification when I improve ticketboard or devboard": main's own commits (origin/main, --first-parent) that
// touch dev/ or plugins/, newest first. One that changes a board's plugin.json is that board at the version it has there
// ("Dev board 1.27.3", "Ticket board 0.37.4"), the rest "Tools"; queue, memory and notes commits and merges are none, and so
// is a push of only design documents (dev/specs/; the maintainer, 2026-10-15, "ok": a spec is not yet shipped). A board's
// version is read once per commit and kept in state/.progress-boards.json (a commit never changes). PR Watch's own releases
// leave these out (releases.rs): the app never ships dev/ or plugins/. A git call that fails, or a version it cannot read, is
// a line in `bad` and that row is left out.
use super::donegit::git;
use super::holds::iso;
use super::kept::save;
use super::releases::{Made, Release};
use super::when::said;
use super::Kept;
use jiff::Zoned;
use regex::Regex;
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::LazyLock;

/// The commits looked at, newest first
const READ: &str = "40";

/// A board: who made the release, the name its tag starts with, and its plugin.json
const BOARDS: [(Made, &str, &str, &str); 2] = [
    (Made::Devboard, "devboard", "Dev board", "dev/devboard/.claude-plugin/plugin.json"),
    (Made::Ticketboard, "ticketboard", "Ticket board", "plugins/ticketboard/ticketboard/.claude-plugin/plugin.json"),
];

static SKIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(dev/(work|memory|notes)|work\.md:|WORK\.md:|Merge |Release )").expect("a fixed pattern"));
/// "Ticketboard 0.37.4: …": the line names the board already
static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(dev ?board|ticket ?board)( mod)? \d+\.\d+\.\d+: ").expect("a fixed pattern"));

/// The version in a plugin.json's text; none when it has none
fn version_of(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    v["version"].as_str().filter(|v| !v.is_empty()).map(String::from)
}

/// The boards' and the tools' own releases of main's newest commits; the reasons for the rows it could not make go to `bad`
pub fn read(kept: &mut Kept, tools: &Path, now: &Zoned, bad: &mut Vec<String>) -> Vec<Release> {
    let repo = tools.parent().unwrap_or(tools);
    let args = ["log", "--first-parent", "--format=%x00%H%x09%cI%x09%s", "--name-only", "-n", READ, "origin/main", "--", "dev", "plugins"];
    let log = match git(repo, &args, "git log of main") {
        Ok(log) => log,
        Err(why) => {
            bad.push(format!("Released: {why}"));
            return vec![];
        }
    };
    let file = tools.join("state/.progress-boards.json");
    let mut versions: Map<String, Value> = kept.json(&file).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut changed = false;
    let mut out = vec![];
    for block in log.split('\0').skip(1) {
        let mut lines = block.lines();
        let mut head = lines.next().unwrap_or("").splitn(3, '\t');
        let (sha, time, subject) = (head.next().unwrap_or(""), head.next().unwrap_or(""), head.next().unwrap_or(""));
        let files: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
        let specs_only = !files.is_empty() && files.iter().all(|f| f.starts_with("dev/specs/"));
        if sha.is_empty() || SKIP.is_match(subject) || specs_only {
            continue;
        }
        let Some(at) = iso(time) else {
            bad.push(format!("Released: the time of commit {} does not read: \"{time}\"", &sha[..sha.len().min(7)]));
            continue;
        };
        let board = BOARDS.iter().find(|(_, _, _, plugin)| files.contains(plugin));
        let (made, tag) = match board {
            None => (Made::Tools, "Tools".to_string()),
            Some((made, kind, name, plugin)) => {
                let key = format!("{sha}:{kind}");
                // node kept "" for a version it could not read: that is read again
                let version = match versions.get(&key).and_then(Value::as_str).filter(|v| !v.is_empty()) {
                    Some(v) => v.to_string(),
                    None => {
                        let text = git(repo, &["show", &format!("{sha}:{plugin}")], "git show of a plugin.json");
                        match text.and_then(|t| version_of(&t).ok_or_else(|| format!("{plugin} at {} has no version", &sha[..7.min(sha.len())]))) {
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
                (*made, format!("{name} {version}"))
            }
        };
        out.push(Release {
            made,
            tag,
            at: at.as_second(),
            when: said(at, now),
            titles: vec![NAMED.replace(subject, "").into_owned()],
            sha: sha.to_string(),
        });
    }
    if changed {
        save(&file, &Value::Object(versions).to_string());
    }
    out
}
