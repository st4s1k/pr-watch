use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::prwrites::PrWrites;
use prw_pr::engine::{Ctx, ASKED};
use prw_pr::picture::Picture;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

pub(crate) struct ReviewersPress<'a> {
    pub settings: &'a Settings,
    pub account: Option<&'a dyn Account>,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn PrWrites,
}

impl ReviewersPress<'_> {
    pub(crate) fn run(
        &self,
        ctx: &mut Ctx,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        let Some(repo) = pr
            .repo_name()
            .and_then(|name| self.settings.repo_with_login(&name, self.account))
        else {
            return (false, format!("{pr}: its repo is not watched"));
        };
        let key = pr.to_string();
        let picture = Picture::kept(ctx.conn, &key).unwrap_or_default();
        let me = repo.me.as_ref().map_or("", prw_types::GitLogin::as_str);
        let groups = self.settings.reviewer_groups();
        let mut logins: Vec<String> = Vec::new();
        let mut group = None;
        for name in add {
            let Some(members) = groups.get(*name) else {
                logins.push((*name).to_string());
                continue;
            };
            group = Some(*name);
            logins.extend(
                members
                    .iter()
                    .filter(|login| {
                        !login.eq_ignore_ascii_case(me)
                            && !login.eq_ignore_ascii_case(&picture.author)
                            && !picture.approved_by(login)
                    })
                    .cloned(),
            );
        }
        let asked = Reviewers {
            add: logins,
            remove: remove.iter().map(ToString::to_string).collect(),
        };
        let change = PrChange {
            repo: &repo,
            pr,
            reads: self.reads,
            writes: self.writes,
        };
        let (made, outcome) = change.apply(None, &asked);
        for change in &made {
            log::action(&change.text);
        }
        if let Err(why) = outcome.and_then(|()| Self::keep(ctx, &key, &asked, group)) {
            return (false, why.line);
        }
        let said: Vec<&str> = made.iter().map(|change| change.text.as_str()).collect();
        if said.is_empty() {
            return (true, "Nothing to change".to_string());
        }
        (true, said.join(", "))
    }

    fn keep(
        ctx: &mut Ctx,
        key: &str,
        asked: &Reviewers,
        group: Option<&str>,
    ) -> Result<(), Failure> {
        Picture::reviewers_changed(ctx, key, &asked.add, &asked.remove)?;
        let notes = keep::Keep::on(ctx.conn);
        match group {
            Some(group) => notes.note_put(ASKED, key, group),
            None if notes.note_get(ASKED, key)?.is_none() => notes.note_put(ASKED, key, "seen"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/reviewerspress.rs"]
mod tests;
