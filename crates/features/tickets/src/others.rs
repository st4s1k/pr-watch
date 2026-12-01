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

pub struct Others<'a> {
    pub key: &'a str,
}

impl Others<'_> {
    pub(crate) const LONGEST: usize = 20000;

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

    pub fn shown(&self, conn: &Connection) -> Vec<Value> {
        let story = self.key;
        let mut found = Story::named(story).standing(conn);
        found.reverse();
        found
    }

    fn listed(mut one: Value, key: &str, site: &str) -> Value {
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
        one["copies"] = crate::questioncopy::copies(&one, site);
        one
    }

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
