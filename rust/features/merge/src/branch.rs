//! The merged PRs' lines on the page: × takes one off the page (nothing on GitHub), Delete branch deletes its head
//! branch on GitHub, and the two for many at once. A branch is deleted only when it is of the PR's own repo, still
//! there, and no open PR is based on it or opened from it (GitHub would close that PR).
use std::path::Path;

use prw_core::settings;
use prw_core::{door, keep, log};
use prw_pr::engine::{Ctx, PR};
use serde_json::{json, Value};

use crate::gh;

/// The notes of a merged PR: taken off the page, and its branch deleted.
pub const GONE: &str = "merged-gone";
pub const DELETED: &str = "branch-deleted";
/// What GitHub answered when it refused to delete the branch (until it is deleted).
pub const REFUSED: &str = "branch-refused";
const MISSING: &str = "reference does not exist";

type Answer = (u16, Value);

fn said(status: u16, ok: bool, message: impl Into<String>) -> Answer {
    (status, json!({"ok": ok, "message": message.into()}))
}

/// The key of a merged PR the page names, or the answer that says it is not one.
fn merged(ctx: &Ctx, key: &str) -> Result<String, Answer> {
    match door::read(ctx.conn, PR, key) {
        Ok(Some(kept)) if kept.state == "merged" => Ok(key.to_string()),
        _ => Err(said(
            404,
            false,
            format!("{key} is not a merged PR on this page"),
        )),
    }
}

fn remove_one(ctx: &mut Ctx, key: &str) -> Answer {
    if let Err(answer) = merged(ctx, key) {
        return answer;
    }
    match keep::note_put(ctx.conn, GONE, key, "1") {
        Ok(()) => said(
            200,
            true,
            format!("{key} removed from this page; nothing changed on GitHub"),
        ),
        Err(why) => said(500, false, why.line),
    }
}

/// Percent-encoded for a URL's query (or, with `slashes`, a path that keeps its `/`).
fn encode(text: &str, slashes: bool) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            b'/' if slashes => "/".into(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// The open PRs on `branch`: based on it or opened from it.
fn open_on(repo: &settings::Repo, branch: &str) -> Result<Vec<String>, String> {
    let owner = repo.repo.split('/').next().unwrap_or_default();
    let quoted = encode(branch, false);
    let mut found = Vec::new();
    for side in [format!("base={quoted}"), format!("head={owner}:{quoted}")] {
        let path = format!("repos/{}/pulls?state=open&{side}&per_page=10", repo.repo);
        let out = gh::call(repo, &["api", &path, "--jq", ".[].number"])
            .map_err(|failed| gh::said(&failed))?;
        found.extend(out.split_whitespace().map(String::from));
    }
    found.sort();
    found.dedup();
    Ok(found)
}

fn delete_one(ctx: &mut Ctx, state_dir: &Path, key: &str) -> Answer {
    if let Err(answer) = merged(ctx, key) {
        return answer;
    }
    let picture = ctx.picture(key).unwrap_or_default();
    let branch = picture.branch;
    let name = key.split('#').next().unwrap_or_default();
    let Some(repo) = settings::repo(state_dir, name) else {
        return said(404, false, format!("{key}: its repo is no longer watched"));
    };
    if keep::note_get(ctx.conn, DELETED, key)
        .ok()
        .flatten()
        .is_some()
    {
        return said(200, true, format!("{branch} is already deleted"));
    }
    if picture.fork {
        return said(
            409,
            false,
            format!("{branch} lives in a fork: delete it there"),
        );
    }
    match open_on(&repo, &branch) {
        Err(why) => {
            return said(
                502,
                false,
                format!("Not deleted: GitHub did not say which PRs are open on {branch}: {why}"),
            )
        }
        Ok(open) if !open.is_empty() => {
            let (list, verb) = (
                format!("#{}", open.join(", #")),
                if open.len() == 1 { "is" } else { "are" },
            );
            return said(
                409,
                false,
                format!("Not deleted: {list} {verb} open on {branch}; GitHub would close it"),
            );
        }
        Ok(_) => {}
    }
    let path = format!(
        "repos/{}/git/refs/heads/{}",
        repo.repo,
        encode(&branch, true)
    );
    let told = match gh::call(&repo, &["api", "-X", "DELETE", &path]) {
        Ok(_) => format!("Deleted {branch} on GitHub"),
        Err(failed) if gh::said(&failed).to_lowercase().contains(MISSING) => {
            format!("{branch} was already deleted on GitHub")
        }
        Err(failed) => {
            let why = gh::said(&failed);
            let _ = keep::note_put(ctx.conn, REFUSED, key, &why);
            return said(502, false, format!("{branch} not deleted: {why}"));
        }
    };
    let _ = keep::note_del(ctx.conn, REFUSED, key);
    if let Err(why) = keep::note_put(ctx.conn, DELETED, key, "1") {
        return said(500, false, why.line);
    }
    log::action(&format!(
        "{key}: deleted its merged branch {branch} on GitHub (Delete branch)"
    ));
    said(200, true, told)
}

fn asked(request: &Value) -> Option<String> {
    Some(prw_push::key_of(
        request["repo"].as_str()?,
        request["pr"].as_u64()?,
    ))
}

fn one(request: &Value, act: &mut dyn FnMut(&str) -> Answer) -> Answer {
    match asked(request) {
        Some(key) => act(&key),
        None => said(400, false, "send {\"repo\": <name>, \"pr\": <number>}"),
    }
}

/// The same for each of `request["prs"]`, one after another: {"ok", "message", "results"}.
fn many(request: &Value, did: &str, what: &str, act: &mut dyn FnMut(&str) -> Answer) -> Answer {
    let keys: Option<Vec<String>> = request["prs"]
        .as_array()
        .filter(|list| !list.is_empty())
        .and_then(|list| list.iter().map(asked).collect());
    let Some(mut keys) = keys else {
        return said(
            400,
            false,
            "send {\"prs\": [{\"repo\": <name>, \"pr\": <number>}, …]}",
        );
    };
    keys.dedup();
    let (mut results, mut status) = (Vec::new(), 200);
    for key in &keys {
        let (code, mut answer) = act(key);
        let (repo, number) = key.split_once('#').unwrap_or((key, ""));
        answer["repo"] = json!(repo);
        answer["pr"] = json!(number.parse::<u64>().unwrap_or(0));
        if status == 200 {
            status = code;
        }
        results.push(answer);
    }
    let done = results.iter().filter(|answer| answer["ok"] == true).count();
    let failed: Vec<&str> = results
        .iter()
        .filter(|answer| answer["ok"] != true)
        .filter_map(|answer| answer["message"].as_str())
        .collect();
    let told = if failed.is_empty() {
        format!("{did} {done} {what}")
    } else {
        format!(
            "{did} {done} of {} {what}; {}",
            results.len(),
            failed.join("; ")
        )
    };
    (
        status,
        json!({"ok": status == 200, "message": told, "results": results}),
    )
}

/// POST /api/merged/remove {"repo", "pr"}.
pub fn remove(ctx: &mut Ctx, request: &Value) -> Answer {
    one(request, &mut |key| remove_one(ctx, key))
}

/// POST /api/merged/branch {"repo", "pr"}.
pub fn branch(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Answer {
    one(request, &mut |key| delete_one(ctx, state_dir, key))
}

/// POST /api/merged/clear {"prs": [{"repo", "pr"}, …]}.
pub fn clear(ctx: &mut Ctx, request: &Value) -> Answer {
    many(
        request,
        "Removed",
        "from this page; nothing changed on GitHub",
        &mut |key| remove_one(ctx, key),
    )
}

/// POST /api/merged/branches {"prs": [{"repo", "pr"}, …]}.
pub fn branches(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Answer {
    many(
        request,
        "Deleted",
        "merged branches on GitHub",
        &mut |key| delete_one(ctx, state_dir, key),
    )
}
