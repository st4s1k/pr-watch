use prw_core::githost::{GitHost, Inline, LineComment, ReviewEvent};
use prw_types::commitsha::CommitSha;
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::floor::Floor;
use crate::Error;

pub(crate) struct SentReview<'a> {
    pub(crate) head: &'a CommitSha,
    pub(crate) body: &'a str,
    pub(crate) inline: &'a [Inline],
}

impl SentReview<'_> {
    pub(crate) fn find(
        &self,
        host: &dyn GitHost,
        repo: &Repo,
        pr: &PrKey,
    ) -> Result<Option<String>, Error> {
        let me = repo.me.as_ref().ok_or("GitHub did not say who you are")?;
        let reviews = host.reviews(repo, pr.number())?;
        let any = Floor {
            reviews: Some(0),
            ..Floor::default()
        };
        let head = self.head.as_str();
        let alike = any.alike(&reviews, me.as_str(), head, ReviewEvent::Comment, self.body);
        if alike.is_empty() {
            return Ok(None);
        }
        let comments = host.line_comments(repo, pr.number())?;
        let sent = self.comments();
        let found: Vec<u64> = alike
            .iter()
            .filter(|one| Self::held(&comments, one.id) == sent)
            .map(|one| one.id)
            .collect();
        match found.as_slice() {
            [] => Ok(None),
            [id] => Ok(Some(id.to_string())),
            _ => Err(Error::Refused(format!(
                "{} reviews of yours at {} hold the same comments",
                found.len(),
                self.head.short()
            ))),
        }
    }

    fn comments(&self) -> Vec<String> {
        let mut bodies: Vec<String> = self
            .inline
            .iter()
            .map(|one| Footer::Inline.add(&one.body).trim().to_string())
            .collect();
        bodies.sort();
        bodies
    }

    fn held(comments: &[LineComment], review: u64) -> Vec<String> {
        let mut bodies: Vec<String> = comments
            .iter()
            .filter(|one| one.review == review)
            .map(|one| one.body.trim().to_string())
            .collect();
        bodies.sort();
        bodies
    }
}
