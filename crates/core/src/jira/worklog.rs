//! Time worked on a ticket, as Jira's worklog: its request, and the post, which reads the ticket's worklogs first so
//! that a repeat posts nothing.
use serde_json::{json, Value};

use super::{adf, Fail, Jira};
use crate::clock;

/// What a worklog's post came to when it did not fail: sent now, or found there already (a fail is the `Err`).
/// The id is the worklog's.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    Posted(String),
    AlreadyThere(String),
}

/// Time worked: the seconds, when they began, and the words about them (a small markdown, or none).
pub struct Worklog<'a> {
    pub seconds: i64,
    pub began: i64,
    pub comment: &'a str,
}

impl Worklog<'_> {
    /// Jira's time shape for when the work began: `2026-11-04T10:00:00.000+0000`.
    pub fn started(&self) -> String {
        format!(
            "{}.000+0000",
            clock::stamp(self.began).trim_end_matches('Z')
        )
    }

    /// The worklog's request body.
    pub fn body(&self) -> Value {
        let mut body = json!({"timeSpentSeconds": self.seconds, "started": self.started()});
        if !self.comment.is_empty() {
            body["comment"] = adf::to_adf(self.comment);
        }
        body
    }
}

impl Jira {
    /// Posts `work` on `key`, unless a worklog with the same start and words is there: Jira has no key to make a
    /// repeat safe.
    pub fn log_work(&self, key: &str, work: &Worklog) -> Result<Wrote, Fail> {
        self.log_request(key, &work.body())
    }

    /// `log_work` for a request that is already built: a `Worklog::body` whose comment has its mentions filled.
    pub fn log_request(&self, key: &str, request: &Value) -> Result<Wrote, Fail> {
        if let Some(id) = self.logged(key, request)? {
            return Ok(Wrote::AlreadyThere(id));
        }
        let said = self.post(&format!("/rest/api/3/issue/{key}/worklog"), request)?;
        Ok(Wrote::Posted(
            said["id"].as_str().unwrap_or_default().to_string(),
        ))
    }

    /// The id of a worklog on `key` that begins when the request's begins and says the same words: the time is there.
    fn logged(&self, key: &str, request: &Value) -> Result<Option<String>, Fail> {
        let listed = self.get(&format!("/rest/api/3/issue/{key}/worklog"))?;
        let (began, words) = (
            request["started"].as_str().and_then(instant),
            adf::plain(&request["comment"]),
        );
        Ok(listed["worklogs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["started"].as_str().and_then(instant) == began
                    && adf::plain(&one["comment"]).trim() == words.trim()
            })
            .map(|one| one["id"].as_str().unwrap_or_default().to_string()))
    }
}

/// The instant of a Jira time (`2026-11-04T10:00:00.000+0100`), whatever zone Jira shows it in.
fn instant(text: &str) -> Option<i64> {
    let secs = clock::parse(&format!("{}Z", text.get(..19)?))?;
    let zone = text.get(23..)?;
    let (sign, digits) = match zone.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    let (hours, minutes): (i64, i64) = (
        digits.get(..2)?.parse().ok()?,
        digits.get(2..4)?.parse().ok()?,
    );
    Some(secs - sign * (hours * 3600 + minutes * 60))
}
