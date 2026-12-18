use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::githost::Wrote;
use prw_core::log::{self, OrLog};
use prw_pr::engine::{Ctx, BRANCH_DELETED, MERGED_GONE};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use serde_json::{json, Value};

pub const REFUSED: &str = "branch-refused";

type Answer = (u16, Value);

pub struct Deleting {
    key: String,
    repo: Repo,
    branch: String,
}

pub enum Verdict {
    Stop(Answer),
    Refused(String),
    Deleted(String),
}

pub struct Branch<'a> {
    branches: &'a dyn GitHost,
}

impl Branch<'_> {
    pub(crate) fn said(status: u16, ok: bool, message: impl Into<String>) -> Answer {
        (status, json!({"ok": ok, "message": message.into()}))
    }

    pub(crate) fn merged(ctx: &Ctx, key: &str) -> Result<String, Answer> {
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

    fn delete_one(&self, ctx: &mut Ctx, key: &str) -> Answer {
        let deleting = match Self::plan(ctx, key) {
            Ok(deleting) => deleting,
            Err(answer) => return answer,
        };
        match self.call(&deleting) {
            Verdict::Stop(answer) => answer,
            verdict => Self::keep_deleted(ctx, &deleting, verdict),
        }
    }

    pub fn plan(ctx: &Ctx, key: &str) -> Result<Deleting, Answer> {
        Self::merged(ctx, key)?;
        let picture = ctx.picture(key).unwrap_or_default();
        let branch = picture.branch;
        let Some(repo) = PrKey::repo_of(key)
            .unwrap_or(key)
            .parse()
            .ok()
            .and_then(|name| Settings::of(ctx.state_dir).repo(&name))
        else {
            return Err(Self::said(
                404,
                false,
                format!("{key}: its repo is no longer watched"),
            ));
        };
        if keep::Keep::on(ctx.conn)
            .note_get(BRANCH_DELETED, key)
            .ok()
            .flatten()
            .is_some()
        {
            return Err(Self::said(
                200,
                true,
                format!("{branch} is already deleted"),
            ));
        }
        if picture.branch_state.fork {
            return Err(Self::said(
                409,
                false,
                format!("{branch} lives in a fork: delete it there"),
            ));
        }
        Ok(Deleting {
            key: key.to_string(),
            repo,
            branch,
        })
    }

    pub fn call(&self, deleting: &Deleting) -> Verdict {
        let Deleting { repo, branch, .. } = deleting;
        match self.branches.open_prs_on(repo, branch) {
            Err(why) => {
                return Verdict::Stop(Self::said(
                    502,
                    false,
                    format!(
                        "Not deleted: GitHub did not say which PRs are open on {branch}: {why}"
                    ),
                ))
            }
            Ok(open) if !open.is_empty() => {
                let (list, verb) = (
                    format!("#{}", open.join(", #")),
                    if open.len() == 1 { "is" } else { "are" },
                );
                return Verdict::Stop(Self::said(
                    409,
                    false,
                    format!("Not deleted: {list} {verb} open on {branch}; GitHub would close it"),
                ));
            }
            Ok(_) => {}
        }
        match self.branches.delete_branch(repo, branch) {
            Wrote::Done(_) => Verdict::Deleted(format!("Deleted {branch} on GitHub")),
            Wrote::Already => Verdict::Deleted(format!("{branch} was already deleted on GitHub")),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => {
                Verdict::Refused(why.to_string())
            }
        }
    }

    pub fn keep_deleted(ctx: &mut Ctx, deleting: &Deleting, verdict: Verdict) -> Answer {
        let Deleting { key, branch, .. } = deleting;
        if let Err(answer) = Self::merged(ctx, key) {
            return answer;
        }
        let told = match verdict {
            Verdict::Stop(answer) => return answer,
            Verdict::Refused(why) => {
                keep::Keep::on(ctx.conn)
                    .note_put(REFUSED, key, &why)
                    .or_log("refused note");
                return Self::said(502, false, format!("{branch} not deleted: {why}"));
            }
            Verdict::Deleted(told) => told,
        };
        keep::Keep::on(ctx.conn)
            .note_del(REFUSED, key)
            .or_log("refused note");
        if let Err(why) = keep::Keep::on(ctx.conn).note_put(BRANCH_DELETED, key, "1") {
            return Self::said(500, false, why.line);
        }
        log::action(&format!(
            "{key}: deleted its merged branch {branch} on GitHub (Delete branch)"
        ));
        Self::said(200, true, told)
    }

    pub(crate) fn asked(request: &Value) -> Option<String> {
        Some(
            PrKey::new(
                request["repo"].as_str()?.parse().ok()?,
                prw_types::PrNumber::new(request["pr"].as_u64()?),
            )
            .to_string(),
        )
    }

    fn one(request: &Value, act: &mut dyn FnMut(&str) -> Answer) -> Answer {
        match Self::asked(request) {
            Some(key) => act(&key),
            None => Self::said(400, false, "send {\"repo\": <name>, \"pr\": <number>}"),
        }
    }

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

    pub fn remove(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::one(request, &mut |key| Self::remove_one(ctx, key))
    }

    pub fn branch(ctx: &mut Ctx, request: &Value, branches: Result<&dyn GitHost, &str>) -> Answer {
        Self::branch_with(request, branches, &mut |branch, key| {
            branch.delete_one(ctx, key)
        })
    }

    pub fn branch_with(
        request: &Value,
        branches: Result<&dyn GitHost, &str>,
        act: &mut dyn FnMut(&Branch, &str) -> Answer,
    ) -> Answer {
        Self::hosted(branches, |branch| {
            Self::one(request, &mut |key| act(branch, key))
        })
    }

    fn hosted(branches: Result<&dyn GitHost, &str>, run: impl FnOnce(&Branch) -> Answer) -> Answer {
        match branches {
            Ok(branches) => run(&Branch { branches }),
            Err(why) => Self::said(502, false, format!("not deleted: {why}")),
        }
    }

    pub fn clear(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::many(
            request,
            "Removed",
            "from this page; nothing changed on GitHub",
            &mut |key| Self::remove_one(ctx, key),
        )
    }

    pub fn branches(
        ctx: &mut Ctx,
        request: &Value,
        branches: Result<&dyn GitHost, &str>,
    ) -> Answer {
        Self::branches_with(request, branches, &mut |branch, key| {
            branch.delete_one(ctx, key)
        })
    }

    pub fn branches_with(
        request: &Value,
        branches: Result<&dyn GitHost, &str>,
        act: &mut dyn FnMut(&Branch, &str) -> Answer,
    ) -> Answer {
        Self::hosted(branches, |branch| {
            let each = &mut |key: &str| act(branch, key);
            Self::many(request, "Deleted", "merged branches on GitHub", each)
        })
    }
}

#[cfg(test)]
#[path = "tests/branch.rs"]
mod tests;
