//! The merged PRs' lines on the page: × takes one off the page (nothing on GitHub), Delete branch deletes its head
//! branch on GitHub, and the two for many at once. A branch is deleted only when it is of the PR's own repo, still
//! there, and no open PR is based on it or opened from it (GitHub would close that PR).

use prw_core::config::Settings;
use prw_core::github::{Github, Wrote};
use prw_core::prkey::PrKey;
use prw_core::{keep, log};
use prw_pr::engine::{Ctx, BRANCH_DELETED, MERGED_GONE};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use serde_json::{json, Value};

/// What GitHub answered when it refused to delete the branch (until it is deleted).
pub const REFUSED: &str = "branch-refused";

type Answer = (u16, Value);

/// The merged PRs' lines on the page.
pub struct Branch;

impl Branch {
    fn said(status: u16, ok: bool, message: impl Into<String>) -> Answer {
        (status, json!({"ok": ok, "message": message.into()}))
    }

    /// The key of a merged PR the page names, or the answer that says it is not one.
    fn merged(ctx: &Ctx, key: &str) -> Result<String, Answer> {
        match PullRequest::read(ctx, key) {
            Ok(Some(pr)) if pr.state() == Pr::Merged => Ok(key.to_string()),
            _ => Err(Self::said(
                404,
                false,
                format!("{key} is not a merged PR on this page"),
            )),
        }
    }

    fn remove_one(ctx: &mut Ctx, key: &str) -> Answer {
        if let Err(answer) = Self::merged(ctx, key) {
            return answer;
        }
        match keep::Keep::on(ctx.conn).note_put(MERGED_GONE, key, "1") {
            Ok(()) => Self::said(
                200,
                true,
                format!("{key} removed from this page; nothing changed on GitHub"),
            ),
            Err(why) => Self::said(500, false, why.line),
        }
    }

    fn delete_one(ctx: &mut Ctx, key: &str) -> Answer {
        if let Err(answer) = Self::merged(ctx, key) {
            return answer;
        }
        let picture = ctx.picture(key).unwrap_or_default();
        let branch = picture.branch;
        let name = PrKey::repo_of(key).unwrap_or(key);
        let Some(repo) = Settings::of(ctx.state_dir).repo(name) else {
            return Self::said(404, false, format!("{key}: its repo is no longer watched"));
        };
        if keep::Keep::on(ctx.conn)
            .note_get(BRANCH_DELETED, key)
            .ok()
            .flatten()
            .is_some()
        {
            return Self::said(200, true, format!("{branch} is already deleted"));
        }
        if picture.fork {
            return Self::said(
                409,
                false,
                format!("{branch} lives in a fork: delete it there"),
            );
        }
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return Self::said(502, false, format!("{branch} not deleted: {why}")),
        };
        match github.open_prs_on(&repo, &branch) {
            Err(why) => {
                return Self::said(
                    502,
                    false,
                    format!(
                        "Not deleted: GitHub did not say which PRs are open on {branch}: {why}"
                    ),
                )
            }
            Ok(open) if !open.is_empty() => {
                let (list, verb) = (
                    format!("#{}", open.join(", #")),
                    if open.len() == 1 { "is" } else { "are" },
                );
                return Self::said(
                    409,
                    false,
                    format!("Not deleted: {list} {verb} open on {branch}; GitHub would close it"),
                );
            }
            Ok(_) => {}
        }
        let told = match github.delete_branch(&repo, &branch) {
            Wrote::Done(_) => format!("Deleted {branch} on GitHub"),
            Wrote::Already => format!("{branch} was already deleted on GitHub"),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => {
                let why = why.to_string();
                let _ = keep::Keep::on(ctx.conn).note_put(REFUSED, key, &why);
                return Self::said(502, false, format!("{branch} not deleted: {why}"));
            }
        };
        let _ = keep::Keep::on(ctx.conn).note_del(REFUSED, key);
        if let Err(why) = keep::Keep::on(ctx.conn).note_put(BRANCH_DELETED, key, "1") {
            return Self::said(500, false, why.line);
        }
        log::action(&format!(
            "{key}: deleted its merged branch {branch} on GitHub (Delete branch)"
        ));
        Self::said(200, true, told)
    }

    fn asked(request: &Value) -> Option<String> {
        Some(PrKey::new(request["repo"].as_str()?, request["pr"].as_u64()?).to_string())
    }

    fn one(request: &Value, act: &mut dyn FnMut(&str) -> Answer) -> Answer {
        match Self::asked(request) {
            Some(key) => act(&key),
            None => Self::said(400, false, "send {\"repo\": <name>, \"pr\": <number>}"),
        }
    }

    /// The same for each of `request["prs"]`, one after another: {"ok", "message", "results"}.
    fn many(request: &Value, did: &str, what: &str, act: &mut dyn FnMut(&str) -> Answer) -> Answer {
        let keys: Option<Vec<String>> = request["prs"]
            .as_array()
            .filter(|list| !list.is_empty())
            .and_then(|list| list.iter().map(Self::asked).collect());
        let Some(mut keys) = keys else {
            return Self::said(
                400,
                false,
                "send {\"prs\": [{\"repo\": <name>, \"pr\": <number>}, …]}",
            );
        };
        keys.dedup();
        let (mut results, mut status) = (Vec::new(), 200);
        for key in &keys {
            let (code, mut answer) = act(key);
            let (repo, number) = PrKey::parts_of(key);
            answer["repo"] = json!(repo);
            answer["pr"] = json!(number);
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
        Self::one(request, &mut |key| Self::remove_one(ctx, key))
    }

    /// POST /api/merged/branch {"repo", "pr"}.
    pub fn branch(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::one(request, &mut |key| Self::delete_one(ctx, key))
    }

    /// POST /api/merged/clear {"prs": [{"repo", "pr"}, …]}.
    pub fn clear(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::many(
            request,
            "Removed",
            "from this page; nothing changed on GitHub",
            &mut |key| Self::remove_one(ctx, key),
        )
    }

    /// POST /api/merged/branches {"prs": [{"repo", "pr"}, …]}.
    pub fn branches(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::many(
            request,
            "Deleted",
            "merged branches on GitHub",
            &mut |key| Self::delete_one(ctx, key),
        )
    }
}
