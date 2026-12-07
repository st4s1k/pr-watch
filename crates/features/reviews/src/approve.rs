use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::prwrites::PrWrites;
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::claim::Claim;
use crate::lock::Lock;

pub struct Approve<'a> {
    state_dir: &'a StateDir,
    writes: Result<&'a dyn PrWrites, &'a str>,
    account: Option<&'a dyn Account>,
}

impl<'a> Approve<'a> {
    pub fn of(state_dir: &'a StateDir, writes: Result<&'a dyn PrWrites, &'a str>) -> Self {
        Self {
            state_dir,
            writes,
            account: None,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn Account>) -> Self {
        self.account = account;
        self
    }

    pub fn press(&self, ctx: &mut Ctx, request: &Value) -> (u16, Value) {
        let (name, head) = (
            request["repo"].as_str().unwrap_or_default(),
            request["head"].as_str().unwrap_or_default(),
        );
        let number = prw_types::PrNumber::new(request["pr"].as_u64().unwrap_or(0));
        let said =
            |code: u16, ok: bool, message: String| (code, json!({"ok": ok, "message": message}));
        let Some(repo) = name
            .parse()
            .ok()
            .and_then(|name| Settings::of(self.state_dir).repo_with_login(&name, self.account))
            .filter(|_| number.get() > 0)
        else {
            return said(
                400,
                false,
                format!("{name} #{number} is not a PR of a repo prw watches"),
            );
        };
        let key = PrKey::new(repo.name.clone(), number).to_string();
        if let Some(refused) = Self::refusal(ctx, &key, head) {
            return said(409, false, refused);
        }
        let refused = match (self.writes, head.parse()) {
            (Ok(writes), Ok(head)) => writes
                .approve(&repo, number, &head)
                .landed()
                .err()
                .map(|why| why.to_string()),
            (Ok(_), Err(why)) => Some(why.to_string()),
            (Err(missing), _) => Some(missing.to_string()),
        };
        if let Some(line) = refused {
            return said(
                502,
                false,
                format!("GitHub did not take the approval: {line}"),
            );
        }
        let kept = Claim::offer(ctx.conn, &key, None)
            .and_then(|()| Claim::drop_approval(ctx.conn, &key, None));
        match kept {
            Ok(()) => said(200, true, format!("Approved {key} at {head}")),
            Err(why) => said(500, false, why.line),
        }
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
