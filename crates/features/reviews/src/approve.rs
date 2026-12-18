use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claim::Claim;
use crate::lock::Lock;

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
                format!("{name} #{number} is not a PR of a repo prw watches"),
            ));
        };
        let key = PrKey::new(repo.name.clone(), number).to_string();
        if let Some(refused) = Self::refusal(ctx, &key, head) {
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
        refused.map(|line| {
            Self::said(
                502,
                false,
                format!("GitHub did not take the approval: {line}"),
            )
        })
    }

    pub fn keep(ctx: &mut Ctx, asked: &Asked) -> (u16, Value) {
        let (key, head) = (&asked.key, &asked.head);
        if let Some(refused) = Self::refusal(ctx, key, head) {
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

    fn refusal(ctx: &Ctx, key: &str, head: &str) -> Option<String> {
        let offered = Claim::offered(ctx.conn, key).ok().flatten();
        let dropped = Claim::dropped(ctx.conn, key).ok().flatten();
        match (offered, dropped) {
            (Some(offered), _) if offered == head => {}
            (_, Some(dropped)) if dropped == head => {}
            (Some(offered), _) => {
                return Some(format!(
                    "{key} was offered for approval at {offered}, not {head}: it changed"
                ))
            }
            _ => {
                return Some(format!(
                    "{key} has no approval offered: no pass found it ready"
                ))
            }
        }
        if Lock::get(ctx.conn, key).ok().flatten().is_some() {
            return Some(format!("{key}: a review is running on it: not approved"));
        }
        ctx.picture(key)
            .is_ok_and(|pic| pic.asks_changes_by_me())
            .then(|| {
                format!(
                "{key}: your change request stands on it; an approval would lift it: not approved"
            )
            })
    }
}

#[cfg(test)]
#[path = "tests/approve.rs"]
mod tests;
