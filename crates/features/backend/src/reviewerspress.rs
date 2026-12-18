use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_pr::engine::{Asked, Ctx};
use prw_pr::picture::Picture;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

pub(crate) struct ReviewersPress<'a> {
    pub settings: &'a Settings,
    pub account: Option<&'a dyn GitHost>,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn GitHost,
}

pub(crate) struct Planned {
    repo: Repo,
    key: String,
    asked: Reviewers,
    group: Option<String>,
}

pub(crate) struct Applied {
    said: Vec<String>,
    outcome: Result<(), Failure>,
}

impl ReviewersPress<'_> {
    pub(crate) fn run(
        &self,
        ctx: &mut Ctx,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> (bool, String) {
        let planned = match self.plan(ctx, pr, add, remove) {
            Ok(planned) => planned,
            Err(said) => return said,
        };
        let applied = self.apply(pr, &planned);
        Self::keep(ctx, &planned, applied)
    }

    pub(crate) fn plan(
        &self,
        ctx: &Ctx,
        pr: &PrKey,
        add: &[&str],
        remove: &[&str],
    ) -> Result<Planned, (bool, String)> {
        let Some(repo) = pr
            .repo_name()
            .and_then(|name| self.settings.repo_with_login(&name, self.account))
        else {
            return Err((false, format!("{pr}: its repo is not watched")));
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
            group = Some((*name).to_string());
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
        Ok(Planned {
            repo,
            key,
            asked,
            group,
        })
    }

    pub(crate) fn apply(&self, pr: &PrKey, planned: &Planned) -> Applied {
        let change = PrChange {
            repo: &planned.repo,
            pr,
            reads: self.reads,
            writes: self.writes,
        };
        let (made, outcome) = change.apply(None, &planned.asked);
        for change in &made {
            log::action(&change.text);
        }
        Applied {
            said: made.into_iter().map(|change| change.text).collect(),
            outcome,
        }
    }

    pub(crate) fn keep(ctx: &mut Ctx, planned: &Planned, applied: Applied) -> (bool, String) {
        let Planned {
            key, asked, group, ..
        } = planned;
        let kept = applied
            .outcome
            .and_then(|()| Self::kept(ctx, key, asked, group.as_deref()));
        if let Err(why) = kept {
            return (false, why.line);
        }
        if applied.said.is_empty() {
            return (true, "Nothing to change".to_string());
        }
        (true, applied.said.join(", "))
    }

    fn kept(
        ctx: &mut Ctx,
        key: &str,
        asked: &Reviewers,
        group: Option<&str>,
    ) -> Result<(), Failure> {
        Picture::reviewers_changed(ctx, key, &asked.add, &asked.remove)?;
        match group {
            Some(group) => Asked::set(ctx.conn, key, group),
            None if Asked::get(ctx.conn, key)?.is_none() => Asked::set(ctx.conn, key, "seen"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/reviewerspress.rs"]
mod tests;
