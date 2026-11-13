//! The git of a reference repo: its default branch, its tip and the fetch that moves only origin's own branch, and the
//! record each sync leaves in refs.json.
use std::fs;
use std::path::Path;

use prw_core::clock;
use prw_core::git::Git;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::refdocs;
use crate::refreport::{close_removed, one_at_a_time, told};
use crate::refs::{blank, folders, saved, status, Kind, FETCH, STATE};
use crate::refsread::github_web_url;
use crate::Error;

pub(crate) fn git(path: &str, args: &[&str]) -> Result<String, Error> {
    Ok(Git::find()
        .map_err(Error::Git)?
        .run(Path::new(path), args)?)
}

/// Origin's default branch: the branch its HEAD names, else main, else master.
fn origins_default(listed: &str) -> Result<String, Error> {
    let (mut head, mut names) = (None, Vec::new());
    for row in listed.lines() {
        let (value, name) = row.split_once('\t').unwrap_or((row, ""));
        if name == "HEAD" {
            head = value.strip_prefix("ref: refs/heads/").map(String::from);
        }
        names.push(name.to_string());
    }
    head.or_else(|| {
        ["main", "master"]
            .iter()
            .find(|b| names.contains(&format!("refs/heads/{b}")))
            .map(|b| b.to_string())
    })
    .ok_or_else(|| Error::from("default branch unknown: origin has no HEAD, main or master"))
}

/// The branch the last sync recorded, else origin/HEAD's branch, else main, else master: the first origin has here.
fn default_branch(path: &str, recorded: Option<&str>) -> Result<String, Error> {
    let head = git(
        path,
        &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"],
    )
    .ok()
    .and_then(|r| r.strip_prefix("refs/remotes/origin/").map(String::from));
    recorded
        .map(String::from)
        .into_iter()
        .chain(head)
        .chain(["main".into(), "master".into()])
        .find(|branch| {
            git(
                path,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("refs/remotes/origin/{branch}"),
                ],
            )
            .is_ok()
        })
        .ok_or_else(|| Error::from("origin has no main or master branch here"))
}

fn tip(path: &str, branch: &str) -> Result<String, Error> {
    git(
        path,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/remotes/origin/{branch}^{{commit}}"),
        ],
    )
}

/// Origin's tip after a fetch of its default branch: (tip, branch, GitHub web address).
fn fetched(path: &str) -> Result<(String, String, Option<String>), Error> {
    let listed = git(
        path,
        &[
            "ls-remote",
            "--symref",
            "origin",
            "HEAD",
            "refs/heads/main",
            "refs/heads/master",
        ],
    )
    .map_err(|why| Error::Refused(format!("fetch failed: {why}")))?;
    let branch = origins_default(&listed)?;
    let mut args = FETCH.to_vec();
    let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
    args.extend(["origin", &spec]);
    git(path, &args).map_err(|why| Error::Refused(format!("fetch failed: {why}")))?;
    let web = git(path, &["config", "--get", "remote.origin.url"])
        .ok()
        .and_then(|remote| github_web_url(&remote));
    Ok((tip(path, &branch)?, branch, web))
}

fn failed(record: &mut Value, why: &str, now: &str) {
    record["error"] = json!(why.chars().take(200).collect::<String>());
    record["failedAt"] = json!(now);
}

fn recorded(record: &mut Value, sha: &str, branch: Option<String>, web: Option<String>, now: &str) {
    record.as_object_mut().into_iter().for_each(|map| {
        map.extend([
            ("branch".into(), json!(branch)),
            ("sha".into(), json!(sha)),
            ("web".into(), json!(web)),
            ("fetchedAt".into(), json!(now)),
            ("error".into(), Value::Null),
            ("failedAt".into(), Value::Null),
        ])
    });
}

fn sync_one(path: &str, name: &str, before: &Value) -> Value {
    let now = clock::stamp(clock::now());
    let mut record = blank(path, name);
    let kind = match Kind::at(path) {
        Ok(kind) => kind,
        Err(why) => {
            failed(&mut record, &why.to_string(), &now);
            return record;
        }
    };
    for (key, value) in before.as_object().into_iter().flatten() {
        record[key.as_str()] = value.clone();
    }
    record["kind"] = json!(kind.word());
    match kind {
        Kind::Docs => match refdocs::hash(path) {
            Ok(sha) => recorded(&mut record, &sha, None, None, &now),
            Err(why) => failed(&mut record, &why.to_string(), &now),
        },
        Kind::Git => match fetched(path) {
            Ok((sha, branch, web)) => recorded(&mut record, &sha, Some(branch), web, &now),
            Err(why) => {
                failed(&mut record, &why.to_string(), &now);
                if record["sha"].is_null() {
                    if let Ok(branch) = default_branch(path, None) {
                        if let Ok(sha) = tip(path, &branch) {
                            record["branch"] = json!(branch);
                            record["sha"] = json!(sha);
                        }
                    }
                }
            }
        },
    }
    record
}

/// Fetches every reference repo, records the results in refs.json and returns them (as `status` does).
pub fn sync(state_dir: &StateDir) -> Vec<Value> {
    let repos = folders(state_dir);
    close_removed(state_dir, &repos);
    if repos.is_empty() {
        return Vec::new();
    }
    // one sync at a time: a review pass and Fetch now wait for each other
    let _alone = one_at_a_time(state_dir);
    let mut known = saved(state_dir);
    let records: Vec<Value> = repos
        .iter()
        .map(|(path, name)| sync_one(path, name, known.get(path).unwrap_or(&Value::Null)))
        .collect();
    for record in &records {
        told(state_dir, record);
        known.insert(
            record["path"].as_str().unwrap_or("").to_string(),
            record.clone(),
        );
    }
    let temp = state_dir.join(format!("{STATE}.tmp"));
    let _ = fs::write(
        &temp,
        serde_json::to_string_pretty(&Value::Object(known)).unwrap_or_default(),
    )
    .and_then(|()| fs::rename(&temp, state_dir.join(STATE)));
    records
}

/// POST /api/refs/fetch: Fetch now. `{ok, message (for the toast), repos}`.
pub fn fetch_now(state_dir: &StateDir) -> Value {
    let records = sync(state_dir);
    let failed: Vec<String> = records
        .iter()
        .filter(|r| !r["error"].is_null())
        .map(|r| {
            format!(
                "{}: {}",
                r["name"].as_str().unwrap_or(""),
                r["error"].as_str().unwrap_or("")
            )
        })
        .collect();
    let message = if failed.is_empty() {
        format!(
            "fetched {} reference repo{}",
            records.len(),
            if records.len() == 1 { "" } else { "s" }
        )
    } else {
        failed.join("; ").chars().take(300).collect()
    };
    json!({"ok": failed.is_empty(), "message": message, "repos": records})
}

/// The words after a repo's name: "main at abc1234", or "docs 3fa91c2" for a folder with no git.
pub fn label(record: &Value) -> Option<String> {
    let sha = record["sha"].as_str()?;
    let short = &sha[..7.min(sha.len())];
    Some(match Kind::of(record) {
        Kind::Git => format!("{} at {short}", record["branch"].as_str().unwrap_or("")),
        Kind::Docs => format!("{} {short}", Kind::Docs.word()),
    })
}

/// The Settings line of a record: "fetched 5 min ago · main at abc1234".
pub fn line(record: &Value, now: i64) -> String {
    let at = label(record);
    if let Some(error) = record["error"].as_str() {
        return at.map_or_else(|| error.to_string(), |at| format!("{error} · reading {at}"));
    }
    match record["fetchedAt"].as_str().and_then(clock::parse) {
        None => "not fetched yet".into(),
        Some(then) => format!(
            "fetched {} · {}",
            ago((now - then).max(0)),
            at.unwrap_or_default()
        ),
    }
}

fn ago(seconds: i64) -> String {
    match seconds {
        0..=9 => "just now".into(),
        10..=59 => format!("{seconds} s ago"),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86399 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}

/// The commit a read uses: the last sync's, else what origin/<default branch> has here now.
pub fn commit_read(state_dir: &StateDir, path: &str, name: &str) -> Result<(Value, String), Error> {
    let mut record = status(state_dir)
        .into_iter()
        .find(|r| r["path"] == json!(path))
        .unwrap_or_else(|| blank(path, name));
    let kind = Kind::at(path).map_err(|why| Error::Refused(format!("{name}: {why}")))?;
    record["kind"] = json!(kind.word());
    if kind == Kind::Docs {
        return Ok((record, String::new()));
    }
    if let Some(sha) = record["sha"]
        .as_str()
        .filter(|sha| git(path, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_ok())
    {
        return Ok((record.clone(), sha.to_string()));
    }
    let branch = default_branch(path, record["branch"].as_str()).map_err(|_| {
        Error::Refused(format!(
            "{name}: nothing fetched here yet; run prw read refs sync"
        ))
    })?;
    record["branch"] = json!(branch);
    let sha = tip(path, &branch)?;
    Ok((record, sha))
}

/// Of `paths`, those the repo's commit read (the last sync's) changed since `since`. A `since` the folder does not
/// have (a force-push on its main) counts every path as changed.
pub fn changed(state_dir: &StateDir, name: &str, since: &str, paths: &[String]) -> Vec<String> {
    let Ok((folder, _)) = crate::refs::find(state_dir, name) else {
        return Vec::new();
    };
    let record = saved(state_dir).get(&folder).cloned().unwrap_or_default();
    if Kind::of(&record) == Kind::Docs {
        return paths
            .iter()
            .filter(|one| refdocs::file_hash(&folder, one) != since)
            .cloned()
            .collect();
    }
    let Some(commit) = record["sha"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from)
    else {
        return Vec::new();
    };
    if git(&folder, &["cat-file", "-e", &format!("{since}^{{commit}}")]).is_err() {
        return paths.to_vec();
    }
    let Ok(out) = git(&folder, &["diff", "--name-only", "-z", since, &commit]) else {
        return Vec::new();
    };
    let listed: Vec<&str> = out.split('\0').filter(|s| !s.is_empty()).collect();
    paths
        .iter()
        .filter(|one| listed.contains(&one.as_str()))
        .cloned()
        .collect()
}
