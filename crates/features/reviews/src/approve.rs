use prw_core::config::Settings;
use prw_core::githost::{GitHost, Wrote};
use prw_pr::engine::Ctx;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claim::Claim;
use crate::lock::Lock;
use crate::rules::approve::{ApproveRefusalSnap, ApproveRule};

pub struct Asked {
    repo: prw_types::settings::Repo,
    number: prw_types::PrNumber,
    key: String,
    head: String,
}

pub struct Taken {
    offered: Option<String>,
    offered_at: Option<String>,
    dropped: Option<String>,
}

pub struct Approve<'a> {
    state_dir: &'a StateDir,
    host: Result<&'a dyn GitHost, &'a str>,
    resolve_login: bool,
}

impl<'a> Approve<'a> {
    pub fn of(state_dir: &'a StateDir, host: Result<&'a dyn GitHost, &'a str>) -> Self {
        Self {
            state_dir,
            host,
            resolve_login: false,
        }
    }

    #[must_use]
    pub fn with_resolve_login(mut self, resolve_login: bool) -> Self {
        self.resolve_login = resolve_login;
        self
    }

    fn account(&self) -> Option<&'a dyn GitHost> {
        self.resolve_login.then(|| self.host.ok()).flatten()
    }

    pub fn press(&self, ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let asked = match self.ask(ctx, request) {
            Ok(asked) => asked,
            Err(answer) => return answer,
        };
        let taken = match Self::take(ctx, &asked) {
            Ok(taken) => taken,
            Err(answer) => return answer,
        };
        match self.land(&asked) {
            Some(refused) => Self::put_back(ctx, &asked, &taken, &refused),
            None => Self::approved(&asked),
        }
    }

    pub fn ask(&self, ctx: &Ctx, request: &Value) -> Result<Asked, (u16, Value)> {
        let (name, head) = (
            request["repo"].as_str().unwrap_or_default(),
            request["head"].as_str().unwrap_or_default(),
        );
        let number = prw_types::PrNumber::new(request["pr"].as_u64().unwrap_or(0));
        let Some(repo) = name
            .parse()
            .ok()
            .and_then(|name| Settings::of(self.state_dir).repo_with_login(&name, self.account()))
            .filter(|_| number.get() > 0)
        else {
            return Err(Self::said(
                400,
                false,
                ApproveRule::invalid_pr_message(name, number.get()),
            ));
        };
        let key = PrKey::new(repo.name.clone(), number).to_string();
        let snap = Self::snap(ctx, &key, head)
            .map_err(|why| Self::said(500, false, ApproveRule::unread_message(&key, &why.line)))?;
        if let Some(refused) = ApproveRule::refusal(&snap) {
            return Err(Self::said(409, false, refused));
        }
        Ok(Asked {
            repo,
            number,
            key,
            head: head.to_string(),
        })
    }

    pub fn land(&self, asked: &Asked) -> Option<String> {
        let refused = match (self.host, asked.head.parse()) {
            (Ok(host), Ok(head)) => match host.approve(&asked.repo, asked.number, &head) {
                Wrote::Done(_) | Wrote::Already => return None,
                Wrote::Unsure(why) => return Some(ApproveRule::unsure_message(&why.0)),
                Wrote::Unreached(why) | Wrote::Refused(why) => why.0,
            },
            (Ok(_), Err(why)) => why.to_string(),
            (Err(missing), _) => missing.to_string(),
        };
        Some(ApproveRule::land_error_message(&refused))
    }

    pub fn take(ctx: &mut Ctx, asked: &Asked) -> Result<Taken, (u16, Value)> {
        let (key, head) = (asked.key.as_str(), asked.head.as_str());
        let spent = Db::write_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| -> Result<_, Failure> {
                let taken = match Self::read_offer(ctx, key, head) {
                    Ok(taken) => taken,
                    Err(answer) => return Ok(Err(answer)),
                };
                Claim::offer(ctx.conn, key, None)?;
                Claim::drop_approval(ctx.conn, key, None)?;
                Ok(Ok(taken))
            },
        );
        spent.unwrap_or_else(|why| {
            Err(Self::said(
                500,
                false,
                ApproveRule::untaken_message(key, &why.line),
            ))
        })
    }

    fn read_offer(ctx: &Ctx, key: &str, head: &str) -> Result<Taken, (u16, Value)> {
        let unread =
            |why: Failure| Self::said(500, false, ApproveRule::unread_message(key, &why.line));
        let snap = Self::snap(ctx, key, head).map_err(unread)?;
        if let Some(refused) = ApproveRule::refusal(&snap) {
            return Err(Self::said(409, false, refused));
        }
        Ok(Taken {
            offered_at: Claim::offered_at(ctx.conn, key).map_err(unread)?,
            offered: snap.offered,
            dropped: snap.dropped,
        })
    }

    pub fn put_back(ctx: &mut Ctx, asked: &Asked, taken: &Taken, refused: &str) -> (u16, Value) {
        let key = asked.key.as_str();
        let back = Db::write_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| -> Result<(), Failure> {
                if let (Some(head), None) =
                    (taken.offered.as_deref(), Claim::offered(ctx.conn, key)?)
                {
                    Claim::offer_again(ctx.conn, key, head, taken.offered_at.as_deref())?;
                }
                if let (Some(head), None) =
                    (taken.dropped.as_deref(), Claim::dropped(ctx.conn, key)?)
                {
                    Claim::drop_approval(ctx.conn, key, Some(head))?;
                }
                Ok(())
            },
        );
        match back {
            Ok(()) => Self::said(502, false, refused),
            Err(why) => Self::said(
                502,
                false,
                format!("{refused}. {}", ApproveRule::unreturned_message(&why.line)),
            ),
        }
    }

    pub fn approved(asked: &Asked) -> (u16, Value) {
        let (key, head) = (&asked.key, &asked.head);
        Self::said(200, true, format!("Approved {key} at {head}"))
    }

    fn said(code: u16, ok: bool, message: impl Into<String>) -> (u16, Value) {
        (code, json!({"ok": ok, "message": message.into()}))
    }

    fn snap(ctx: &Ctx, key: &str, head: &str) -> Result<ApproveRefusalSnap, Failure> {
        Ok(ApproveRefusalSnap {
            key: key.into(),
            head: head.into(),
            running: Lock::get(ctx.conn, key)?.is_some(),
            offered: Claim::offered(ctx.conn, key)?,
            dropped: Claim::dropped(ctx.conn, key)?,
            asks_changes_by_me: ctx.picture(key)?.asks_changes_by_me(),
        })
    }
}

#[cfg(test)]
#[path = "tests/approve.rs"]
mod tests;
