use crate::read::Read;
use crate::Error;
use crate::Heard;
use prw_core::log::{self, OrLog};
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::record::Record;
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
        let live = match Record::live(conn) {
            Ok(live) => live,
            Err(why) => {
                log::action(&format!(
                    "tickets: the sessions could not be read, no question closed: {why}"
                ));
                return;
            }
        };
        Self::close_done_on(
            state_dir,
            conn,
            data,
            &prw_pr::pictureshelf::PictureShelf::new(),
            &live,
        );
    }

    pub fn close_done_on(
        state_dir: &StateDir,
        conn: &mut Db,
        data: &Value,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        live: &[Record],
    ) {
        let prs = TicketPrs::read_on(conn, shelf);
        for row in read::all(data) {
            if !read::done(row) {
                continue;
            }
            let Some(key) = row["key"].as_str() else {
                continue;
            };
            let ticket = Ticket::of(conn, key);
            if !Ticket::sessions_in(live, key).is_empty() {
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
        let live = Record::live(conn).unwrap_or_default();
        if !Ticket::sessions_in(&live, key).is_empty() {
            return true;
        }
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return false;
        };
        let story = Story::of(conn, &ticket).key;
        story.as_str() != key && !Ticket::sessions_in(&live, story.as_str()).is_empty()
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
        self.answer_in(&Direct::on(conn), run, id, text, link, now)
    }

    fn answering(conn: &Db, key: &str, id: &str) -> Result<Answering, Error> {
        let all = Question::all(conn, key);
        let one = all
            .iter()
            .find(|one| one["id"] == id)
            .ok_or_else(|| Error::NoQuestion {
                key: key.to_string(),
                id: id.to_string(),
            })?;
        let blocks = one["note"] != true && !Question::blocks_of(one).is_empty();
        let done = read::all(&Read::kept(conn))
            .iter()
            .any(|row| row["key"] == key && read::done(row));
        Ok(Answering {
            wake: Self::has_live_session(conn, key)
                || (blocks && !done && Self::has_session(conn, key)),
            settles: one["decision"].as_str().map(String::from),
            title: one["parts"]["title"].as_str().unwrap_or(id).to_string(),
            role: one["for"].as_str().unwrap_or("others").to_string(),
        })
    }

    pub fn answer_in(
        &self,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        id: &str,
        text: &str,
        link: &str,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key;
        let (text, link) = Self::maybe_linked(text, link)?;
        let Answering {
            wake,
            settles,
            title,
            role,
        } = lane.read(|conn| Self::answering(conn, key, id))??;
        let reply = if wake {
            let said =
                Answer { key, text: &text }.carried(run.state_dir, &format!("answer-{id}.md"))?;
            let place = if link.is_empty() {
                String::new()
            } else {
                format!("\nWhere it was decided: {link}")
            };
            let told = format!(
                "Your user answered question {id} for the {role} ({title}): {said}{place}\nRead it, then \
                 say what you read with `ticket-workflow decided {key} {id} \"<what you read>\"`."
            );
            let sent = lane
                .read(|conn| run.tell(conn, key, &told))?
                .and_then(Heard::typed)
                .map_err(|why| {
                    Error::Refused(format!("No session of PR Watch's took your answer: {why}"))
                })?;
            format!("Sent to {sent}")
        } else {
            format!("{key}/{id}: decided")
        };
        let given = Given {
            key: key.to_string(),
            id: id.to_string(),
            text,
            link,
            settles,
            wake,
        };
        lane.write(move |conn| Self::keep_answer(conn, &given, now))??;
        Ok(reply)
    }

    fn keep_answer(conn: &mut Db, given: &Given, now: i64) -> Result<(), Error> {
        let Given {
            key,
            id,
            text,
            link,
            settles,
            wake,
        } = given;
        let mut all = Question::all(conn, key);
        let one = all
            .iter_mut()
            .find(|one| one["id"] == id.as_str())
            .ok_or_else(|| Error::NoQuestion {
                key: key.clone(),
                id: id.clone(),
            })?;
        one["answer"] = json!({"text": text, "link": link, "at": clock::stamp(now)});
        if !wake {
            one["decided"] = json!(text);
        }
        Question::keep_all(conn, key, &all)?;
        let from = format!("{key}/{id}");
        let ticket: prw_types::TicketKey =
            key.parse().map_err(|_| Error::NoJiraKey(key.clone()))?;
        let said = Decision {
            text,
            link,
            question: Some(&from),
            settles: settles.as_deref(),
        };
        Story::of(conn, &ticket).decide(conn, &said, now)?;
        Ok(())
    }
}

struct Answering {
    wake: bool,
    settles: Option<String>,
    title: String,
    role: String,
}

struct Given {
    key: String,
    id: String,
    text: String,
    link: String,
    settles: Option<String>,
    wake: bool,
}

#[cfg(test)]
#[path = "tests/others.rs"]
mod tests;
