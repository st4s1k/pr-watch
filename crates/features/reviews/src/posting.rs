use prw_core::github::{Inline, ReviewEvent, Wrote};
use prw_core::prkey::PrKey;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::settings::Repo;
use prw_core::wire::{refused, Failure};

pub(crate) struct Posting<'a> {
    pub(crate) writes: &'a dyn PrWrites,
    pub(crate) reads: &'a dyn PrReads,
}

impl Posting<'_> {
    pub(crate) fn send(
        &self,
        repo: &Repo,
        pr: &PrKey,
        head: &str,
        body: &str,
        inline: &[Inline],
    ) -> Result<String, Failure> {
        let wrote = self
            .writes
            .review(repo, pr.number(), ReviewEvent::Comment, head, body, inline);
        if matches!(wrote, Wrote::Refused(_)) {
            if let Some(moved) = self.moved(repo, pr, head) {
                return Err(refused(moved));
            }
        }
        wrote.landed().map_err(|why| refused(why.to_string()))
    }

    fn moved(&self, repo: &Repo, pr: &PrKey, head: &str) -> Option<String> {
        let new = self.reads.facts(repo, pr.number()).ok()?.head;
        if new.starts_with(head) || !self.dropped(repo, pr, head, &new) {
            return None;
        }
        let (name, number) = (&repo.name, pr.number());
        Some(format!(
            "{pr}: nothing posted. The PR moved from {} to {} during this pass, and GitHub takes no \
             comments at {}. End this pass with `prw review end-pass {name} {number} --head {head} \
             --no-mark`. The next pass reviews {}.",
            Self::short(head),
            Self::short(&new),
            Self::short(head),
            Self::short(&new),
        ))
    }

    fn dropped(&self, repo: &Repo, pr: &PrKey, old: &str, new: &str) -> bool {
        let status = self.reads.compare(repo, pr.number(), old, new);
        matches!(status.as_deref(), Ok("diverged" | "behind"))
    }

    fn short(sha: &str) -> &str {
        sha.get(..7).unwrap_or(sha)
    }
}

#[cfg(test)]
#[path = "tests/posting.rs"]
mod tests;
