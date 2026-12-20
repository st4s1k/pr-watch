use std::collections::HashMap;

use prw_core::log::OrLog;
use prw_errors::{Record, Report};
use prw_jira::Words;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{uncounted, TicketKey};
use serde_json::{json, Value};

use crate::claims::Claims;
use crate::followed::Followed;
use crate::keptlines::{KeptLines, KIND};
use crate::rules::keptowed::KeptOwed;
use crate::rules::owed::{Owed, Owes, Story};
use crate::rules::storyfacts::StoryFacts;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

const OWED: &str = " owed";
const SOURCE: &str = "story-words";
const WHAT: &str = "For QA";

pub(crate) struct WordsWait<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
    pub limit: i64,
}

impl WordsWait<'_> {
    fn source(story: &str) -> String {
        format!("{SOURCE}:{story}")
    }

    fn read(conn: &Db, story: &str) -> Option<KeptOwed> {
        let text = Keep::on(conn)
            .note_get(KIND, &format!("{story}{OWED}"))
            .ok()
            .flatten()?;
        serde_json::from_str(&text).ok()
    }

    fn keep(conn: &Db, story: &str, owed: &KeptOwed) {
        if let Ok(text) = serde_json::to_string(owed) {
            Keep::on(conn)
                .note_put(KIND, &format!("{story}{OWED}"), &text)
                .or_log("owed words note");
        }
    }

    fn all(conn: &Db) -> Vec<(String, KeptOwed)> {
        Keep::on(conn)
            .notes(KIND)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, text)| {
                let story = key.strip_suffix(OWED)?.to_string();
                Some((story, serde_json::from_str(&text).ok()?))
            })
            .collect()
    }

    pub(crate) fn held(conn: &Db) -> Vec<String> {
        Self::all(conn)
            .into_iter()
            .filter(|(_, owed)| owed.resumed && !owed.late)
            .map(|(_, owed)| owed.ticket)
            .collect()
    }

    pub(crate) fn still_open(conn: &Db, story: &str) -> bool {
        KeptLines::read(conn, story).is_some_and(|kept| !kept.facts.all_over())
    }

    fn live(conn: &Db, keys: &[&str]) -> bool {
        keys.iter()
            .any(|key| !Ticket::of(conn, key).sessions(conn).is_empty())
    }

    fn settled(conn: &Db, story: &str) -> bool {
        story
            .parse::<TicketKey>()
            .is_ok_and(|key| Words::qa_settled(conn, &key))
    }

    fn built(facts: &StoryFacts, key: &str) -> bool {
        facts
            .pulls
            .iter()
            .any(|pull| pull.mine && pull.ticket == key)
    }

    fn ticket(conn: &Db, story: &str, facts: &StoryFacts) -> String {
        let coded = facts.parts.iter().any(|part| Self::built(facts, &part.key));
        let own = || {
            let mine = facts.parts.iter().filter(|part| part.mine);
            mine.filter(|part| !coded || Self::built(facts, &part.key))
        };
        own()
            .filter_map(|part| {
                let last = Ticket::of(conn, &part.key).any_last_session(conn)?;
                Some((last.began, part.key.clone()))
            })
            .max()
            .map(|(_, key)| key)
            .or_else(|| own().next_back().map(|part| part.key.clone()))
            .unwrap_or_else(|| story.to_string())
    }

    fn decide(&self, conn: &Db, story: &str, finishes: bool, ended: bool) -> (Owes, KeptOwed) {
        let kept = Self::read(conn, story);
        let lines = KeptLines::read(conn, story).unwrap_or_default();
        let ticket = kept.as_ref().map_or_else(
            || Self::ticket(conn, story, &lines.facts),
            |one| one.ticket.clone(),
        );
        let given = story
            .parse::<TicketKey>()
            .is_ok_and(|key| Words::kept(conn, &key).for_qa());
        let mut keys: Vec<&str> = lines
            .facts
            .parts
            .iter()
            .filter(|part| part.mine)
            .map(|part| part.key.as_str())
            .collect();
        keys.push(story);
        let owes = Owed {
            finishes,
            story: Story {
                just_ended: ended,
                all_over: lines.facts.all_over(),
                qa_empty: lines.qa_empty && !given && !Self::settled(conn, story),
            },
            live: Self::live(conn, &keys),
            resumable: Self::built(&lines.facts, &ticket) && Claims::held(conn, &ticket).is_none(),
            kept: kept.as_ref(),
            waited: kept
                .as_ref()
                .map_or(0, |one| uncounted::awake(one.since, self.now)),
            limit: self.limit,
        }
        .decide();
        let owed = kept.unwrap_or_else(|| KeptOwed {
            what: WHAT.into(),
            ticket,
            since: self.now,
            ..KeptOwed::default()
        });
        (owes, owed)
    }

    fn report(&self, story: &str) -> String {
        let what = format!("{story}: {WHAT} is not written, and no session is left to write it");
        let mut error = Report::new(&Self::source(story), "error", &what);
        error.fix_hint = Some("Write it in the ticket's chat.".into());
        error.send(self.state_dir);
        what
    }

    pub(crate) fn follow(
        &self,
        conn: &Db,
        stories: &[String],
        ended: &[String],
        finishes: bool,
        followed: &mut Followed,
    ) {
        let waiting = Self::all(conn).into_iter().map(|(story, _)| story);
        let mut looked: Vec<String> = waiting.chain(ended.iter().cloned()).collect();
        looked.sort();
        looked.dedup();
        for story in looked {
            let open = finishes && stories.contains(&story);
            let (owes, mut owed) = self.decide(conn, &story, open, ended.contains(&story));
            match owes {
                Owes::Nothing => {
                    Keep::on(conn)
                        .note_del(KIND, &format!("{story}{OWED}"))
                        .or_log("owed words note");
                    continue;
                }
                Owes::Session => {}
                Owes::You { late: false } => owed.resumed = true,
                Owes::Resume => followed.resume.push(story.clone()),
                Owes::You { late: true } => {
                    if !owed.late {
                        followed.lines.push(self.report(&story));
                    }
                    owed.late = true;
                }
            }
            Self::keep(conn, &story, &owed);
        }
        self.forget(conn);
    }

    fn forget(&self, conn: &Db) {
        for record in Record::list(conn, false).unwrap_or_default() {
            let paid = record
                .source
                .strip_prefix(SOURCE)
                .and_then(|rest| rest.strip_prefix(':'))
                .is_some_and(|story| Self::read(conn, story).is_none());
            if paid {
                Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    pub(crate) fn resume(
        run: &TicketRun<'_>,
        conn: &mut Db,
        story: &str,
        now: i64,
    ) -> Option<String> {
        let owed = Self::read(conn, story)?;
        let said = run.tell_to_finish(conn, &owed.ticket);
        let told = KeptOwed {
            since: now,
            resumed: true,
            ..owed
        };
        Self::keep(conn, story, &told);
        said
    }

    fn say(conn: &Db, owed: &KeptOwed) -> (String, bool) {
        let live = !Ticket::of(conn, &owed.ticket).sessions(conn).is_empty();
        let yours = owed.late || (owed.resumed && !live);
        let who = if yours {
            "write it in the ticket's chat."
        } else {
            "its session writes it."
        };
        (format!("{WHAT} is not written: {who}"), yours)
    }

    pub(crate) fn on_card(conn: &Db, key: &str) -> Option<(String, bool)> {
        let (_, owed) = Self::all(conn).into_iter().find(|(story, owed)| {
            (story == key || owed.ticket == key) && !Self::settled(conn, story)
        })?;
        Some(Self::say(conn, &owed))
    }

    pub(crate) fn lines(conn: &Db) -> HashMap<String, Value> {
        let mut out = HashMap::new();
        for (story, owed) in Self::all(conn) {
            if Self::settled(conn, &story) {
                continue;
            }
            let (text, yours) = Self::say(conn, &owed);
            let (label, tone) = if yours {
                ("You:", "you")
            } else {
                ("Nothing for you now:", "run")
            };
            let line = json!({"kind": "words", "tone": tone, "label": label, "text": text});
            out.insert(story, line.clone());
            out.entry(owed.ticket).or_insert(line);
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/wordswait.rs"]
mod tests;
