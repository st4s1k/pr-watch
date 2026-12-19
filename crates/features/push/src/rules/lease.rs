use prw_types::CommitSha;

use crate::lease::{Leased, Sent};
use crate::Error;

pub struct LeaseFailure {
    pub words: String,
    pub unanswered: bool,
}

pub struct LeaseRule;

impl LeaseRule {
    pub fn classify_push(
        push_err: Option<&LeaseFailure>,
        remote_head: Option<&CommitSha>,
        local_head: Option<&CommitSha>,
        read_head: &CommitSha,
    ) -> Result<Sent, Error> {
        let Some(failed) = push_err else {
            return Ok(Sent::Pushed);
        };
        if remote_head != Some(read_head) {
            if let (Some(remote), Some(local)) = (remote_head, local_head) {
                if remote == local {
                    return Ok(Sent::Pushed);
                }
            }
            return Ok(Sent::Lost);
        }
        if failed.unanswered {
            Err(Error::Git(failed.words.clone()))
        } else {
            Ok(Sent::Refused(failed.words.clone()))
        }
    }

    pub fn to_leased(sent: Sent) -> Result<Leased, Error> {
        match sent {
            Sent::Pushed => Ok(Leased::Pushed),
            Sent::Lost => Ok(Leased::Lost),
            Sent::Refused(words) => Err(Error::Refused(words)),
        }
    }
}

#[cfg(test)]
#[path = "tests/lease.rs"]
mod tests;
