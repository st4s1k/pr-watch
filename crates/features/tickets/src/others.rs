use crate::read::Read;
use crate::Error;
use crate::Heard;
use prw_core::log::OrLog;
use prw_store::store::Db;
use prw_store::story::{Decision, Story};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::answer::Answer;
use crate::prs::{Pr, TicketPrs};
use crate::question::Question;
use crate::questioncopy::QuestionCopy;
use crate::read;
use crate::reopen::Reopen;
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const BAD_LINK: &str =
    "A link to where it was decided starts with http:// or https:// and has no spaces";

pub struct Others<'a> {
    pub key: &'a str,
}

impl Others<'_> {
    pub(crate) const LONGEST: usize = 20000;

    pub fn card(&self, conn: &Db) -> (Vec<String>, Vec<String>) {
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

    pub fn shown(&self, conn: &Db) -> Vec<Value> {
        let Ok(story) = self.key.parse::<prw_types::TicketKey>() else {
            return Vec::new();
        };
        let mut found = Story::named(story).standing(conn);
        found.reverse();
        found
    }

    fn listed(mut one: Value, key: &str) -> Value {
        one["key"] = json!(key);
        let blocks = Question::blocks_of(&one).to_string();
        one["kind"] = json!(match (one["note"] == true, blocks.is_empty()) {
            (true, _) => "note",
            (false, true) => "built",
            (false, false) => "blocks",
        });
        one["blocks"] = json!(blocks);
        one["title"] = one["parts"]["title"].clone();
        one["role"] = one["for"].clone();
        one["at"] = one["asked"].clone();
        one
    }

    pub fn question_text(conn: &Db, key: &str, id: &str) -> Option<String> {
        let mut one = Question::all(conn, key)
            .into_iter()
            .find(|one| one["id"] == id)?;
        one["key"] = json!(key);
        Some(QuestionCopy::of(&one).text())
    }

    pub fn waits(conn: &Db, key: &str, id: Option<&str>) -> bool {
        match id {
            Some(id) => Question::all(conn, key)
                .iter()
                .any(|one| one["id"] == id && one["answer"].is_null() && one["decided"].is_null()),
            None => Question::asked(conn, key).is_some(),
        }
    }

    pub fn questions(conn: &Db, keys: &[&str]) -> Vec<Value> {
        let mut found: Vec<Value> = keys
            .iter()
            .flat_map(|key| {
                Question::all(conn, key)
                    .into_iter()
                    .filter(|one| one["decided"].is_null())
                    .map(move |one| Self::listed(one, key))
            })
            .collect();
        found.sort_by(|a, b| b["asked"].as_str().cmp(&a["asked"].as_str()));
        found
    }

    pub fn close_done(state_dir: &StateDir, conn: &mut Db, data: &Value) {
        let prs = TicketPrs::read(conn);
        for row in read::all(data) {
            if !read::done(row) {
                continue;
            }
            let Some(key) = row["key"].as_str() else {
                continue;
            };
            let ticket = Ticket::of(conn, key);
            if !ticket.sessions(conn).is_empty() {
                continue;
            }
            if ticket.step().is_some_and(|s| s != Step::Done)
                && Reopen::fixing(conn, key)
                && !(Reopen { state_dir, key }).waits(conn, &prs)
            {
                continue;
            }
            let mut all = Question::all(conn, key);
            let mut changed = false;
            for one in &mut all {
                if one["decided"].is_null() {
                    one["decided"] = json!("Ticket closed in Jira");
                    changed = true;
                }
            }
            if changed {
                Question::keep_all(conn, key, &all).or_log("close done questions");
            }
        }
    }

    pub fn dismiss(conn: &mut Db, key: &str, id: &str) -> Result<String, Error> {
        let mut all = Question::all(conn, key);
        let one = all
            .iter_mut()
            .find(|one| one["id"] == id)
            .ok_or_else(|| Error::NoQuestion {
                key: key.to_string(),
                id: id.to_string(),
            })?;
        if one["decided"].is_null() {
            one["decided"] = json!("Dismissed");
            Question::keep_all(conn, key, &all)?;
        }
        Ok(format!("{key}/{id}: dismissed"))
    }

    fn has_live_session(conn: &Db, key: &str) -> bool {
        if !Ticket::of(conn, key).sessions(conn).is_empty() {
            return true;
        }
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return false;
        };
        let story = Story::of(conn, &ticket).key;
        story.as_str() != key && !Ticket::of(conn, story.as_str()).sessions(conn).is_empty()
    }

    fn has_session(conn: &Db, key: &str) -> bool {
        if Ticket::of(conn, key).last_session(conn).is_some() {
            return true;
        }
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return false;
        };
        let story = Story::of(conn, &ticket).key;
        story.as_str() != key
            && Ticket::of(conn, story.as_str())
                .last_session(conn)
                .is_some()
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
            return Err(Error::Refused(BAD_LINK.into()));
        }
        Ok(link.into())
    }

    fn maybe_linked(text: &str, link: &str) -> Result<(String, String), Error> {
        let link = if link.trim().is_empty() {
            String::new()
        } else {
            Self::link_of(link)?
        };
        Ok((Self::text_of(text)?, link))
    }

    pub fn decision(
        &self,
        conn: &mut Db,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let (text, link) = Self::maybe_linked(text, link)?;
        self.keep(conn, &text, &link, now)
    }

    fn keep(&self, conn: &mut Db, text: &str, link: &str, now: i64) -> Result<String, Error> {
        let key = self.key;
        let ticket: prw_types::TicketKey =
            key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let said = Decision {
            text,
            link,
            question: None,
            settles: None,
        };
        Story::of(conn, &ticket).decide(conn, &said, now)?;
        Ok(format!("{key}: decision kept"))
    }

    pub fn answer(
        &self,
        conn: &mut Db,
        run: &TicketRun<'_>,
        id: &str,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let (text, link) = Self::maybe_linked(text, link)?;
        let mut all = Question::all(conn, key);
        let one = all
            .iter_mut()
            .find(|one| one["id"] == id)
            .ok_or_else(|| Error::NoQuestion {
                key: key.to_string(),
                id: id.to_string(),
            })?;
        let blocks = one["note"] != true && !Question::blocks_of(one).is_empty();
        let done = read::all(&Read::kept(conn))
            .iter()
            .any(|row| row["key"] == key && read::done(row));
        let wake =
            Self::has_live_session(conn, key) || (blocks && !done && Self::has_session(conn, key));
        let settles = one["decision"].as_str().map(String::from);
        one["answer"] = json!({"text": text, "link": link, "at": clock::stamp(now)});
        let reply = if wake {
            let title = one["parts"]["title"].as_str().unwrap_or(id).to_string();
            let said =
                Answer { key, text: &text }.carried(run.state_dir, &format!("answer-{id}.md"))?;
            let place = if link.is_empty() {
                String::new()
            } else {
                format!("\nWhere it was decided: {link}")
            };
            let told = format!(
                "Your user answered question {id} for the {} ({title}): {said}{place}\nRead it, then \
                 say what you read with `ticket-workflow decided {key} {id} \"<what you read>\"`.",
                one["for"].as_str().unwrap_or("others")
            );
            let sent = run
                .tell(conn, key, &told)
                .and_then(Heard::typed)
                .map_err(|why| {
                    Error::Refused(format!("No session of PR Watch's took your answer: {why}"))
                })?;
            format!("Sent to {sent}")
        } else {
            one["decided"] = json!(text);
            format!("{key}/{id}: decided")
        };
        Question::keep_all(conn, key, &all)?;
        let from = format!("{key}/{id}");
        let ticket: prw_types::TicketKey =
            key.parse().map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let said = Decision {
            text: &text,
            link: &link,
            question: Some(&from),
            settles: settles.as_deref(),
        };
        Story::of(conn, &ticket).decide(conn, &said, now)?;
        Ok(reply)
    }
}

#[cfg(test)]
#[path = "tests/others.rs"]
mod tests;
