//! The git of a reference repo: its default branch, its tip and the fetch that moves only origin's own branch, and the
//! words of a record in refs.json.
use std::path::Path;

use prw_core::clock;
use prw_core::git::Git;
use serde_json::{json, Value};

use crate::refdocs::RefDocs;
use crate::refs::{Kind, RefRepos, FETCH};
use crate::refsread::RefRead;
use crate::Error;

/// The git of one reference folder.
pub(crate) struct RefSync<'a> {
    path: &'a str,
}

impl<'a> RefSync<'a> {
    pub(crate) fn of(path: &'a str) -> Self {
        Self { path }
    }

    pub(crate) fn git(&self, args: &[&str]) -> Result<String, Error> {
        Ok(Git::find()?.run(Path::new(self.path), args)?)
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
    pub(crate) fn default_branch(&self, recorded: Option<&str>) -> Result<String, Error> {
        let head = self
            .git(&["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"])
            .ok()
            .and_then(|r| r.strip_prefix("refs/remotes/origin/").map(String::from));
        recorded
            .map(String::from)
            .into_iter()
            .chain(head)
            .chain(["main".into(), "master".into()])
            .find(|branch| {
                self.git(&[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("refs/remotes/origin/{branch}"),
                ])
                .is_ok()
            })
            .ok_or_else(|| Error::from("origin has no main or master branch here"))
    }

    pub(crate) fn tip(&self, branch: &str) -> Result<String, Error> {
        self.git(&[
            "rev-parse",
            "--verify",
            &format!("refs/remotes/origin/{branch}^{{commit}}"),
        ])
    }

    /// Origin's tip after a fetch of its default branch: (tip, branch, GitHub web address).
    fn fetched(&self) -> Result<(String, String, Option<String>), Error> {
        let listed = self
            .git(&[
                "ls-remote",
                "--symref",
                "origin",
                "HEAD",
                "refs/heads/main",
                "refs/heads/master",
            ])
            .map_err(|why| Error::Refused(format!("fetch failed: {why}")))?;
        let branch = Self::origins_default(&listed)?;
        let mut args = FETCH.to_vec();
        let spec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        args.extend(["origin", &spec]);
        self.git(&args)
            .map_err(|why| Error::Refused(format!("fetch failed: {why}")))?;
        let web = self
            .git(&["config", "--get", "remote.origin.url"])
            .ok()
            .and_then(|remote| RefRead::github_web_url(&remote));
        Ok((self.tip(&branch)?, branch, web))
    }

    pub(crate) fn sync_one(&self, name: &str, before: &Value) -> Value {
        let path = self.path;
        let now = clock::stamp(clock::now());
        let mut record = RefRepos::blank(path, name);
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
            Kind::Docs => match RefDocs::of(path).hash() {
                Ok(sha) => recorded(&mut record, &sha, None, None, &now),
                Err(why) => failed(&mut record, &why.to_string(), &now),
            },
            Kind::Git => match self.fetched() {
                Ok((sha, branch, web)) => recorded(&mut record, &sha, Some(branch), web, &now),
                Err(why) => {
                    failed(&mut record, &why.to_string(), &now);
                    if record["sha"].is_null() {
                        if let Ok(branch) = self.default_branch(None) {
                            if let Ok(sha) = self.tip(&branch) {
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
