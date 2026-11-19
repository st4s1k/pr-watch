//! The `after the rebase:` line of a pass for news: what `git range-diff` says about a teammate's push that moved the PR
//! to a head that does not come after the one the last pass read.
use prw_core::checkouts;
use prw_core::git::{said, Git};
use prw_core::github::Facts;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_push::rangediff::{Compared, Span};

pub(crate) struct RebaseLine;

impl RebaseLine {
    /// The lines for the move from `old` to the head of `facts`; None when the new head comes after the old one (an
    /// ordinary push). A git failure is a plain line, never an error.
    pub fn of(
        state_dir: &StateDir,
        repo: &Repo,
        number: u64,
        facts: &Facts,
        old: &str,
    ) -> Option<String> {
        let git = Git::find().ok()?;
        let clone = match checkouts::Checkouts::new(state_dir)
            .clone_fetch(&git, repo, &[&facts.base])
            .and_then(|_| checkouts::Checkouts::new(state_dir).clone_fetch_pr(&git, repo, number))
        {
            Ok(clone) => clone,
            Err(why) => return Some(Self::not_compared(&why.to_string())),
        };
        let new = facts.head.as_str();
        if git
            .run(&clone, &["cat-file", "-e", &format!("{old}^{{commit}}")])
            .is_err()
        {
            let _ = git.run(&clone, &["fetch", "--quiet", "origin", old]);
        }
        if git
            .run(&clone, &["merge-base", "--is-ancestor", old, new])
            .is_ok()
        {
            return None;
        }
        let main = format!("refs/remotes/origin/{}", facts.base);
        let bases = |head: &str| git.run(&clone, &["merge-base", head, &main]);
        let pairs = match (bases(old), bases(new)) {
            (Ok(old_base), Ok(new_base)) => Compared::pairs(
                &git,
                &clone,
                Span {
                    base: &old_base,
                    head: old,
                },
                Span {
                    base: &new_base,
                    head: new,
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
            out.push_str(&format!("  {line}\n"));
        }
        out
    }

    fn not_compared(why: &str) -> String {
        format!("after the rebase: not compared ({why})\n")
    }
}
