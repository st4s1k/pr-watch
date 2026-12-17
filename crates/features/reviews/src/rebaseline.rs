use prw_core::git::{said, Git};
use prw_core::githost::Facts;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_pr::rangediff::{Compared, Span};
use prw_store::checkouts;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::fmt::Write as _;

pub(crate) struct RebaseLine<'a> {
    state_dir: &'a StateDir,
    git: &'a dyn Git,
    branches: &'a dyn GitHost,
}

impl<'a> RebaseLine<'a> {
    pub fn of(state_dir: &'a StateDir, git: &'a dyn Git, branches: &'a dyn GitHost) -> Self {
        Self {
            state_dir,
            git,
            branches,
        }
    }

    pub fn line(
        &self,
        repo: &Repo,
        number: prw_types::PrNumber,
        facts: &Facts,
        old: &str,
    ) -> Option<String> {
        let git = self.git;
        let checkouts = checkouts::Checkouts::new(self.state_dir, git, self.branches);
        let clone = match checkouts
            .clone_fetch(repo, &[&facts.base])
            .and_then(|_| checkouts.clone_fetch_pr(repo, number))
        {
            Ok(clone) => clone,
            Err(why) => return Some(Self::not_compared(&why.to_string())),
        };
        let new = &facts.head;
        if !old.parse().is_ok_and(|sha| git.has_commit(&clone, &sha)) {
            git.fetch(&clone, &[old.to_string()])
                .or_log("fetch rebaseline commit");
        }
        if !git.has_commit(&clone, new) {
            git.fetch(&clone, &[new.to_string()])
                .or_log("fetch rebaseline commit");
        }
        let before = |one: &str, other: &str| git.is_ancestor(&clone, one, other);
        let pr_ref = format!("refs/remotes/pr/{number}");
        if let Some(now) = git.resolve(&clone, &pr_ref) {
            if &now != new && !before(now.as_str(), new.as_str()) {
                return Some(Self::moved(repo, number, new.as_str(), now.as_str()));
            }
        }
        if before(old, new.as_str()) {
            return None;
        }
        let main = format!("refs/remotes/origin/{}", facts.base);
        let bases = |head: &str| git.merge_base(&clone, head, &main);
        let pairs = match (bases(old), bases(new.as_str())) {
            (Ok(old_base), Ok(new_base)) => Compared::pairs(
                git,
                &clone,
                Span {
                    base: old_base.as_str(),
                    head: old,
                },
                Span {
                    base: new_base.as_str(),
                    head: new.as_str(),
                },
            ),
            (Err(why), _) | (_, Err(why)) => Err(why),
        };
        Some(match pairs {
            Err(why) => Self::not_compared(&said(why)),
            Ok(pairs) if pairs.is_empty() => Self::not_compared("no commits to compare"),
            Ok(pairs) if pairs.iter().all(|(mark, _)| *mark == '=') => {
                Self::lines("after the rebase: no patch changed", &pairs, |_| true)
            }
            Ok(pairs) => Self::lines("after the rebase: these patches changed", &pairs, |mark| {
                mark != '='
            }),
        })
    }

    fn lines(head: &str, pairs: &[(char, String)], show: impl Fn(char) -> bool) -> String {
        let mut out = format!("{head}\n");
        for (_, line) in pairs.iter().filter(|(mark, _)| show(*mark)) {
            let _ = writeln!(out, "  {line}");
        }
        out
    }

    fn moved(repo: &Repo, number: prw_types::PrNumber, locked: &str, now: &str) -> String {
        format!(
            "the head moved to {now}: stop reading and end this pass now with `pr-watch review end-pass {} {number} \
             --head {locked} --no-mark`; the next pass reads the new head\n",
            repo.name
        )
    }

    fn not_compared(why: &str) -> String {
        format!("after the rebase: not compared ({why})\n")
    }
}

#[cfg(test)]
#[path = "tests/rebaseline.rs"]
mod tests;
