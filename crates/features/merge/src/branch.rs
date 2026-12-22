use prw_core::config::Settings;
use prw_core::githost::{GitHost, Wrote, CALL_LIMIT};
use prw_core::log::{self, OrLog};
use prw_core::HostError;
use prw_pr::engine::{Ctx, BRANCH_DELETED, MERGED_GONE};
use prw_pr::picture::BranchState;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use serde_json::{json, Value};

pub const REFUSED: &str = "branch-refused";

type Answer = (u16, Value);

#[derive(Clone)]
pub struct AskedPr {
    pub key: String,
    pub tip: Option<CommitSha>,
}

impl AskedPr {
    fn read(request: &Value) -> Option<AskedPr> {
        let tip = match &request["tip"] {
            Value::Null => None,
            tip => Some(tip.as_str()?.parse().ok()?),
        };
        Some(AskedPr {
            key: Branch::asked(request)?,
            tip,
        })
    }
}

pub struct Deleting {
    key: String,
    repo: Repo,
    branch: String,
    last_seen: BranchState,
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

    pub fn plan(ctx: &Ctx, asked: &AskedPr) -> Result<Deleting, Answer> {
        let key = asked.key.as_str();
        Self::merged(ctx, key)?;
        let picture = ctx
            .picture(key)
            .map_err(|why| Self::said(500, false, why.line))?;
        let branch = picture.branch;
        if branch.is_empty() {
            return Err(Self::said(
                409,
                false,
                format!("Not deleted: PR Watch does not know the branch of {key}"),
            ));
        }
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
            .map_err(|why| Self::said(500, false, why.line))?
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
        let last_seen = picture.branch_state;
        if last_seen.branch_there {
            Self::check_asked(&branch, &last_seen, asked)?;
        }
        Ok(Deleting {
            key: key.to_string(),
            repo,
            branch,
            last_seen,
        })
    }

    fn check_asked(branch: &str, last_seen: &BranchState, asked: &AskedPr) -> Result<(), Answer> {
        if asked.tip.is_none() || last_seen.branch_tip.is_none() {
            return Err(Self::said(
                409,
                false,
                format!(
                    "Not deleted: PR Watch has not read where {branch} stands: try again after the next check"
                ),
            ));
        }
        if !last_seen.stands_at(asked.tip.as_ref()) {
            return Err(Self::said(
                409,
                false,
                format!(
                    "Not deleted: {branch} got new commits since the question opened. Press Delete branch again: it names them now."
                ),
            ));
        }
        Ok(())
    }

    pub fn call(&self, deleting: &Deleting) -> Verdict {
        let Deleting { repo, branch, .. } = deleting;
        if let Err(answer) = self.no_open_pr_on(deleting) {
            return Verdict::Stop(answer);
        }
        let deleted = match self.tip_as_last_seen(deleting) {
            Err(answer) => return Verdict::Stop(answer),
            Ok(None) => Wrote::Already,
            Ok(Some(_)) => self.branches.delete_branch(repo, branch),
        };
        match deleted {
            Wrote::Done(_) => Verdict::Deleted(format!("Deleted {branch} on GitHub")),
            Wrote::Already => Verdict::Deleted(format!("{branch} was already deleted on GitHub")),
            Wrote::Unsure(why) | Wrote::Unreached(why) | Wrote::Refused(why) => {
                Verdict::Refused(why.to_string())
            }
        }
    }

    fn no_open_pr_on(&self, deleting: &Deleting) -> Result<(), Answer> {
        let Deleting { repo, branch, .. } = deleting;
        let open = self.branches.open_prs_on(repo, branch).map_err(|why| {
            Self::said(
                502,
                false,
                format!("Not deleted: GitHub did not say which PRs are open on {branch}: {why}"),
            )
        })?;
        if open.is_empty() {
            return Ok(());
        }
        let (list, verb) = (
            format!("#{}", open.join(", #")),
            if open.len() == 1 { "is" } else { "are" },
        );
        Err(Self::said(
            409,
            false,
            format!("Not deleted: {list} {verb} open on {branch}; GitHub would close it"),
        ))
    }

    fn tip_as_last_seen(&self, deleting: &Deleting) -> Result<Option<CommitSha>, Answer> {
        let Deleting {
            branch, last_seen, ..
        } = deleting;
        let tip = self.tip_now(deleting).map_err(|why| {
            Self::said(
                502,
                false,
                format!("Not deleted: GitHub did not say where {branch} stands: {why}"),
            )
        })?;
        if tip.is_some() && !last_seen.stands_at(tip.as_ref()) {
            return Err(Self::said(
                409,
                false,
                format!(
                    "Not deleted: {branch} got new commits since the last check. The next check names them, then press Delete branch again."
                ),
            ));
        }
        Ok(tip)
    }

    fn tip_now(&self, deleting: &Deleting) -> Result<Option<CommitSha>, HostError> {
        let Deleting { repo, branch, .. } = deleting;
        let mut tips = self
            .branches
            .branch_tips(repo, std::slice::from_ref(branch), CALL_LIMIT)?;
        tips.pop()
            .ok_or_else(|| HostError::Said("its answer names no branch".into()))?
            .result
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

    fn one(request: &Value, act: &mut dyn FnMut(&AskedPr) -> Answer) -> Answer {
        match AskedPr::read(request) {
            Some(asked) => act(&asked),
            None => Self::said(400, false, "send {\"repo\": <name>, \"pr\": <number>}"),
        }
    }

    fn many(
        request: &Value,
        did: &str,
        what: &str,
        act: &mut dyn FnMut(&AskedPr) -> Answer,
    ) -> Answer {
        let asked: Option<Vec<AskedPr>> = request["prs"]
            .as_array()
            .filter(|list| !list.is_empty())
            .and_then(|list| list.iter().map(AskedPr::read).collect());
        let Some(mut asked) = asked else {
            return Self::said(
                400,
                false,
                "send {\"prs\": [{\"repo\": <name>, \"pr\": <number>}, …]}",
            );
        };
        asked.dedup_by(|one, before| one.key == before.key);
        let (mut results, mut status) = (Vec::new(), 200);
        for one in &asked {
            let (code, mut answer) = act(one);
            let (repo, number) = PrKey::parts_of(&one.key);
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
        Self::one(request, &mut |asked| Self::remove_one(ctx, &asked.key))
    }

    pub fn branch_with(
        request: &Value,
        branches: Result<&dyn GitHost, &str>,
        act: &mut dyn FnMut(&Branch, &AskedPr) -> Answer,
    ) -> Answer {
        Self::hosted(branches, |branch| {
            Self::one(request, &mut |asked| act(branch, asked))
        })
    }

    fn hosted(branches: Result<&dyn GitHost, &str>, run: impl FnOnce(&Branch) -> Answer) -> Answer {
        match branches {
            Ok(branches) => run(&Branch { branches }),
            Err(why) => Self::said(502, false, format!("Not deleted: {why}")),
        }
    }

    pub fn clear(ctx: &mut Ctx, request: &Value) -> Answer {
        Self::many(
            request,
            "Removed",
            "from this page; nothing changed on GitHub",
            &mut |asked| Self::remove_one(ctx, &asked.key),
        )
    }

    pub fn branches_with(
        request: &Value,
        branches: Result<&dyn GitHost, &str>,
        act: &mut dyn FnMut(&Branch, &AskedPr) -> Answer,
    ) -> Answer {
        Self::hosted(branches, |branch| {
            let each = &mut |asked: &AskedPr| act(branch, asked);
            Self::many(request, "Deleted", "merged branches on GitHub", each)
        })
    }
}

#[cfg(test)]
#[path = "tests/branch.rs"]
mod tests;
