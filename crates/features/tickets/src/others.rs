//! Questions for others and decisions. A session leaves a question for someone else with `prw question`; the tab lists
//! it, and your answer (a text and the link to where it was decided) goes to the session, is kept with the question and
//! becomes a decision of the story, as an agreement you add yourself with its link does. The newest decision wins.

use crate::read::Read;
use crate::Error;
use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::{Decision, Story};
use serde_json::{json, Value};

use crate::answer::Answer;
use crate::prs::Pr;
use crate::question::Question;
use crate::read;
use crate::ticket::Ticket;

const NO_LINK: &str = "Add the link to where it was decided: a decision is cited by its link";

/// The questions for others and the decisions of the story or ticket `key`.
pub struct Others<'a> {
    pub key: &'a str,
}

impl Others<'_> {
    /// The longest answer or agreement, in characters: a pasted thread fits.
    pub(crate) const LONGEST: usize = 20000;

    /// The card of a story: its own key and its subtasks', and the PRs of those tickets as `<repo>#<number>`.
    pub fn card(&self, conn: &Connection) -> (Vec<String>, Vec<String>) {
        let story = self.key;
        let data = Read::kept(conn);
        let mut keys = vec![story.to_string()];
        keys.extend(
            read::all(&data)
                .iter()
                .filter(|row| row["parent"]["key"] == story)
                .filter_map(|row| row["key"].as_str().map(String::from)),
        );
        let by_ticket = Pr::by_ticket(conn);
        let prs = keys
            .iter()
            .flat_map(|key| by_ticket.get(key).into_iter().flatten().map(Pr::key))
            .collect();
        (keys, prs)
    }

    /// The standing decisions of `story`, newest first: the side column's list.
    pub fn shown(&self, conn: &Connection) -> Vec<Value> {
        let story = self.key;
        let mut found = Story::named(story).standing(conn);
        found.reverse();
        found
    }

    /// One question as the list draws it: its ticket, its kind ("blocks" while it stops the ticket, else "built"), the title,
    /// who decides, when it was asked, what it blocks ("" for nothing) and the two copy texts. `site` is Jira's address.
    fn listed(mut one: Value, key: &str, site: &str) -> Value {
        one["key"] = json!(key);
        let blocks = Question::blocks_of(&one).to_string();
        one["kind"] = json!(if blocks.is_empty() { "built" } else { "blocks" });
        one["blocks"] = json!(blocks);
        one["title"] = one["parts"]["title"].clone();
        one["role"] = one["for"].clone();
        one["at"] = one["asked"].clone();
        one["copies"] = crate::questioncopy::copies(&one, site);
        one
    }

    /// The tab's questions for others of the tickets in `keys`, newest first, each with its ticket. One whose answer its
    /// session has read leaves the list (it stays kept, whole). `site` is Jira's address.
    pub fn questions(conn: &Connection, keys: &[&str], site: &str) -> Vec<Value> {
        let mut found: Vec<Value> = keys
            .iter()
            .flat_map(|key| {
                Question::all(conn, key)
                    .into_iter()
                    .filter(|one| one["decided"].is_null())
                    .map(move |one| Self::listed(one, key, site))
            })
            .collect();
        found.sort_by(|a, b| b["asked"].as_str().cmp(&a["asked"].as_str()));
        found
    }

    fn text_of(text: &str) -> Result<String, Error> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > Self::LONGEST {
            return Err(Error::AnswerLength);
        }
        Ok(text.into())
    }

    fn link_of(link: &str) -> Result<String, Error> {
        let link = link.trim();
        let linked = (link.starts_with("http://") || link.starts_with("https://"))
            && !link.contains(char::is_whitespace);
        if !linked {
            return Err(Error::Refused(NO_LINK.into()));
        }
        Ok(link.into())
    }

    fn checked(text: &str, link: &str) -> Result<(String, String), Error> {
        Ok((Self::text_of(text)?, Self::link_of(link)?))
    }

    /// Keep a decision a session of yours was told; the link is optional.
    pub fn noted(
        &self,
        conn: &mut Connection,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let text = Self::text_of(text)?;
        let link = if link.is_empty() {
            String::new()
        } else {
            Self::link_of(link)?
        };
        self.keep(conn, &text, &link, now)
    }

    /// Add a decision: an agreement you reached, with its link.
    pub fn decision(
        &self,
        conn: &mut Connection,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let (text, link) = Self::checked(text, link)?;
        self.keep(conn, &text, &link, now)
    }

    fn keep(
        &self,
        conn: &mut Connection,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let said = Decision {
            text,
            link,
            question: None,
            settles: None,
        };
        Story::of(conn, key).decide(conn, &said, now)?;
        Ok(format!("{key}: decision kept"))
    }

    /// Your answer to question `id` of `key`: told to its session, kept with the question, and a decision of the story.
    pub fn answer(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        id: &str,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let (text, link) = Self::checked(text, link)?;
        let mut all = Question::all(conn, key);
        let one = all
            .iter_mut()
            .find(|one| one["id"] == id)
            .ok_or_else(|| Error::NoQuestion {
                key: key.to_string(),
                id: id.to_string(),
            })?;
        let title = one["parts"]["title"].as_str().unwrap_or(id).to_string();
        let said = Answer { key, text: &text }.carried(state_dir, &format!("answer-{id}.md"))?;
        let told = format!(
            "Your user answered question {id} for the {} ({title}): {said}\nWhere it was decided: {link}\nRead it, then \
             say what you read with `prw decided {key} {id} \"<what you read>\"`.",
            one["for"].as_str().unwrap_or("others")
        );
        // an architect's answer to a review's "against" settles the decision the review found the architecture against
        let settles = one["decision"].as_str().map(String::from);
        one["answer"] = json!({"text": text, "link": link, "at": clock::stamp(now)});
        let sent = Ticket::of(conn, key)
            .tell(state_dir, conn, &told)
            .map_err(|why| {
                Error::Refused(format!("No session of PR Watch's took your answer: {why}"))
            })?;
        Question::keep_all(conn, key, &all)?;
        let from = format!("{key}/{id}");
        let said = Decision {
            text: &text,
            link: &link,
            question: Some(&from),
            settles: settles.as_deref(),
        };
        Story::of(conn, key).decide(conn, &said, now)?;
        Ok(format!("Sent to {sent}"))
    }
}
