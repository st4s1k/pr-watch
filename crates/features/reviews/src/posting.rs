use prw_core::githost::GitHost;
use prw_core::githost::{Inline, ReviewEvent, Wrote};
use prw_core::prwrites::PrWrites;
use prw_types::commitsha::CommitSha;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

pub(crate) struct Posting<'a> {
    pub(crate) writes: &'a dyn PrWrites,
    pub(crate) reads: &'a dyn GitHost,
}

impl Posting<'_> {
    pub(crate) fn send(
        &self,
        repo: &Repo,
        pr: &PrKey,
        head: &CommitSha,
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

    fn moved(&self, repo: &Repo, pr: &PrKey, head: &CommitSha) -> Option<String> {
        let new = self.reads.facts(repo, pr.number()).ok()?.head;
        if new.as_str().starts_with(head.as_str()) || !self.dropped(repo, pr, head, &new) {
            return None;
        }
        let (name, number) = (&repo.name, pr.number());
        let (short_old, short_new) = (head.short(), new.short());
        Some(format!(
            "{pr}: nothing posted. Write each comment's text, file and line into the ticket's WORK.md first; the \
             next pass cannot read this folder. The PR moved from {short_old} to {short_new} during this pass, and GitHub takes no \
             comments at {short_old}. End this pass with `prw review end-pass {name} {number} --head {head} \
             --no-mark`. The next pass reviews {short_new}."
        ))
    }

    fn dropped(&self, repo: &Repo, pr: &PrKey, old: &CommitSha, new: &CommitSha) -> bool {
        let status = self.reads.compare(repo, pr.number(), old, new);
        matches!(status.as_deref(), Ok("diverged" | "behind"))
    }
}

#[cfg(test)]
#[path = "tests/posting.rs"]
mod tests;
