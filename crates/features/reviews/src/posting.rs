use std::time::Duration;

use prw_core::githost::GitHost;
use prw_core::githost::{Inline, ReviewEvent, Wrote};
use prw_types::commitsha::CommitSha;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::endreads::EndReads;
use crate::floor::Floor;
use crate::readback::ReadBack;

pub(crate) struct Posting<'a> {
    pub(crate) host: &'a dyn GitHost,
    pub(crate) pause: &'a dyn Fn(Duration),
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
            .host
            .review(repo, pr.number(), ReviewEvent::Comment, head, body, inline);
        if matches!(wrote, Wrote::Refused(_)) {
            if let Some(moved) = self.moved(repo, pr, head) {
                return Err(refused(moved));
            }
        }
        match ReadBack::of(wrote, || self.found(repo, pr, head, body)) {
            ReadBack::Landed(id) => Ok(id),
            ReadBack::Missing(why) => Err(refused(format!(
                "{pr}: not posted. GitHub did not answer ({why}), and nothing of it is on the PR: \
                 posting again is safe"
            ))),
            ReadBack::Unread(why) => Err(refused(format!(
                "{pr}: GitHub did not answer; check the PR before posting again ({why})"
            ))),
            ReadBack::Failed(why) => Err(refused(why.to_string())),
        }
    }

    fn found(
        &self,
        repo: &Repo,
        pr: &PrKey,
        head: &CommitSha,
        body: &str,
    ) -> Result<Option<String>, crate::Error> {
        let reviews = self.host.reviews(repo, pr.number())?;
        let any = Floor {
            reviews: Some(0),
            ..Floor::default()
        };
        Ok(any.review(
            &reviews,
            EndReads::me(repo),
            head.as_str(),
            ReviewEvent::Comment,
            body,
        ))
    }

    fn moved(&self, repo: &Repo, pr: &PrKey, head: &CommitSha) -> Option<String> {
        let new = self.host.facts(repo, pr.number()).ok()?.head;
        if new.as_str().starts_with(head.as_str()) || !self.dropped(repo, pr, head, &new) {
            return None;
        }
        let (name, number) = (&repo.name, pr.number());
        let (short_old, short_new) = (head.short(), new.short());
        Some(format!(
            "{pr}: nothing posted. Write each comment's text, file and line into the ticket's WORK.md first; the \
             next pass cannot read this folder. The PR moved from {short_old} to {short_new} during this pass, and GitHub takes no \
             comments at {short_old}. End this pass with `pr-watch review end-pass {name} {number} --head {head} \
             --no-mark`. The next pass reviews {short_new}."
        ))
    }

    fn dropped(&self, repo: &Repo, pr: &PrKey, old: &CommitSha, new: &CommitSha) -> bool {
        let status = self.host.compare(repo, pr.number(), old, new);
        matches!(status.as_deref(), Ok("diverged" | "behind"))
    }
}

#[cfg(test)]
#[path = "tests/posting.rs"]
mod tests;
