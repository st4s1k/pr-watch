use prw_core::githost::{Facts, GitHost, HostComment, HostReview, ReviewEvent, Thread, Wrote};
use prw_core::HostError;
use prw_store::pass::PassEvent;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::claim::EndAsk;
use crate::endpass::EndPass;
use crate::floor::Floor;
use crate::pass::Ending;
use crate::Error;

pub(crate) struct EndReads {
    pub(crate) facts: Facts,
    pub(crate) threads: Vec<Thread>,
    reviews: Vec<HostReview>,
    notes: Vec<HostComment>,
    pub(crate) floor: Floor,
}

impl EndReads {
    pub(crate) fn of(
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        head: &str,
        ask: &EndAsk,
        ending: &Ending,
    ) -> Result<Self, Error> {
        let number = pr.number();
        let facts = host.facts(repo, number)?;
        let event = (facts.open && facts.head.as_str() == head && !ending.has(PassEvent::Verdict))
            .then(|| EndPass::event(&ask.verdict))
            .flatten();
        if event == Some(ReviewEvent::Approve) && !facts.to_default() {
            return Err(Error::Refused(EndPass::off_default(&pr.to_string())));
        }
        let note = facts.open
            && ask.note.is_some()
            && !ending.has(PassEvent::Note)
            && !ending.carried()
            && event != Some(ReviewEvent::Comment);
        let threads = if note || event == Some(ReviewEvent::Comment) {
            host.threads(repo, number)?
        } else {
            Vec::new()
        };
        let reviews = event.map(|_| host.reviews(repo, number)).transpose()?;
        let notes = note.then(|| host.conversation(repo, number)).transpose()?;
        let floor = ask
            .floor
            .kept(reviews.as_deref(), notes.as_deref(), Self::me(repo));
        Ok(Self {
            facts,
            threads,
            reviews: reviews.unwrap_or_default(),
            notes: notes.unwrap_or_default(),
            floor,
        })
    }

    pub(crate) fn me(repo: &Repo) -> &str {
        repo.me.as_ref().map_or("", prw_types::GitLogin::as_str)
    }

    pub(crate) fn review(
        &self,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        event: ReviewEvent,
        body: &str,
    ) -> Result<String, Error> {
        let (me, head, number) = (Self::me(repo), &self.facts.head, pr.number());
        let find =
            |reviews: &[HostReview]| self.floor.review(reviews, me, head.as_str(), event, body);
        if let Some(id) = find(&self.reviews) {
            return Ok(id);
        }
        let wrote = match event {
            ReviewEvent::Approve => host.approve(repo, number, head),
            ReviewEvent::Comment | ReviewEvent::RequestChanges => {
                host.review(repo, number, event, head, body, &[])
            }
        };
        Self::landed(wrote, || Ok(find(&host.reviews(repo, number)?)))
    }

    pub(crate) fn note(
        &self,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
        body: &str,
    ) -> Result<String, Error> {
        let (me, number) = (Self::me(repo), pr.number());
        let find = |notes: &[HostComment]| self.floor.note(notes, me, body);
        if let Some(id) = find(&self.notes) {
            return Ok(id);
        }
        let wrote = host.note(repo, number, body);
        Self::landed(wrote, || Ok(find(&host.conversation(repo, number)?)))
    }

    fn landed(
        wrote: Wrote,
        found: impl FnOnce() -> Result<Option<String>, Error>,
    ) -> Result<String, Error> {
        let Wrote::Unsure(why) = wrote else {
            return Ok(wrote.landed()?);
        };
        found()?.ok_or_else(|| HostError::from_line(why.0).into())
    }
}
