use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_pr::engine::Ctx;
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
        match self.land(&asked) {
            Some(answer) => answer,
            None => Self::keep(ctx, &asked),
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

    pub fn land(&self, asked: &Asked) -> Option<(u16, Value)> {
        let refused = match (self.host, asked.head.parse()) {
            (Ok(host), Ok(head)) => host
                .approve(&asked.repo, asked.number, &head)
                .landed()
                .err()
                .map(|why| why.to_string()),
            (Ok(_), Err(why)) => Some(why.to_string()),
            (Err(missing), _) => Some(missing.to_string()),
        };
        refused.map(|line| Self::said(502, false, ApproveRule::land_error_message(&line)))
    }

    pub fn keep(ctx: &mut Ctx, asked: &Asked) -> (u16, Value) {
        let (key, head) = (&asked.key, &asked.head);
        let snap = match Self::snap(ctx, key, head) {
            Ok(snap) => snap,
            Err(why) => {
                return Self::said(
                    500,
                    false,
                    ApproveRule::unkept_message(key, head, &why.line),
                )
            }
        };
        if let Some(refused) = ApproveRule::refusal_once_taken(&snap) {
            return Self::said(409, false, refused);
        }
        let kept = Claim::offer(ctx.conn, key, None)
            .and_then(|()| Claim::drop_approval(ctx.conn, key, None));
        match kept {
            Ok(()) => Self::said(200, true, format!("Approved {key} at {head}")),
            Err(why) => Self::said(500, false, why.line),
        }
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
