use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::engine::PR;
use crate::mergeafter::MergeAfter;
use crate::met::Met;
use crate::picture::Picture;

const MARK: &str = "wait";
const AFTER: &str = "after";
const MET: &str = "met";
const DEPTH: usize = 8;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mark {
    pub who: String,
    pub what: String,
    pub link: String,
    pub by: String,
    pub at: String,
}

impl Mark {
    pub fn put(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).map_err(|why| usage(why.to_string()))?;
        keep::Keep::on(conn).note_del_under(MET, &format!("{key}/"))?;
        keep::Keep::on(conn).note_put(MARK, key, &text)
    }

    pub fn clear(conn: &mut Db, key: &str) -> Result<bool, Failure> {
        let had = keep::Keep::on(conn).note_get(MARK, key)?.is_some();
        keep::Keep::on(conn).note_del(MARK, key)?;
        keep::Keep::on(conn).note_del_under(MET, &format!("{key}/"))?;
        Ok(had)
    }

    pub fn conditions(&self) -> Vec<Condition> {
        Condition::all_in(&self.what)
    }

    pub fn put_met(conn: &mut Db, place: &str, met: &Met) -> Result<(), Failure> {
        let text = serde_json::to_string(met).map_err(|why| usage(why.to_string()))?;
        keep::Keep::on(conn).note_put(MET, &format!("{place}/{}", met.text), &text)
    }

    pub fn met_of(conn: &Db, place: &str) -> Result<Vec<Met>, Failure> {
        let under = format!("{place}/");
        Ok(keep::Keep::on(conn)
            .notes_under(MET, &under)?
            .into_iter()
            .filter_map(|(key, text)| {
                let mut met = serde_json::from_str::<Met>(&text).ok()?;
                met.text = key.strip_prefix(&under)?.to_string();
                Some(met)
            })
            .collect())
    }

    pub fn put_after(conn: &mut Db, key: &str, other: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(AFTER, key, other)
    }

    pub fn clear_after(conn: &mut Db, key: &str) -> Result<bool, Failure> {
        let had = keep::Keep::on(conn).note_get(AFTER, key)?.is_some();
        keep::Keep::on(conn).note_del(AFTER, key)?;
        Ok(had)
    }

    pub fn is_you(&self, conn: &Db, picture: &Picture) -> bool {
        let who = self.who.trim();
        if who.eq_ignore_ascii_case("you") {
            return true;
        }
        if !picture.mine {
            return false;
        }
        let name = picture
            .author
            .parse()
            .ok()
            .and_then(|login| keep::Keep::on(conn).name_of(&login).ok().flatten())
            .unwrap_or_default();
        let first = name.split_whitespace().next().unwrap_or_default();
        [picture.author.as_str(), name.as_str(), first]
            .iter()
            .any(|yours| !yours.is_empty() && yours.eq_ignore_ascii_case(who))
    }

    fn words(&self, conn: &Db, picture: &Picture) -> String {
        if self.is_you(conn, picture) {
            "held: your go".into()
        } else {
            format!("held: waits for {}", self.who)
        }
    }

    pub fn story_open_prs(
        conn: &Db,
        story: &prw_types::TicketKey,
    ) -> Result<Vec<Picture>, Failure> {
        let in_story = |other: &prw_types::TicketKey| {
            other == story
                || prw_store::claimed::Claims(conn).story_of(other).as_ref() == Some(story)
        };
        Ok(keep::Keep::on(conn)
            .picture_keys(PR)?
            .into_iter()
            .filter_map(|key| Picture::kept(conn, &key))
            .filter(|other| {
                other.mine
                    && !(other.merged || other.closed)
                    && other.ticket.as_ref().is_some_and(in_story)
            })
            .collect())
    }

    pub fn clear_closed(conn: &mut Db, picture: &Picture) -> Result<(), Failure> {
        if !(picture.merged || picture.closed) {
            return Ok(());
        }
        Self::clear(conn, &picture.key)?;
        Self::clear_after(conn, &picture.key)?;
        MergeAfter::clear(conn, &picture.key)?;
        let Some(ref ticket) = picture.ticket else {
            return Ok(());
        };
        let story = prw_store::claimed::Claims(conn)
            .story_of(ticket)
            .unwrap_or_else(|| ticket.clone());
        if Self::story_open_prs(conn, &story)?.is_empty() {
            Self::clear(conn, story.as_str())?;
            Self::clear(conn, ticket.as_str())?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub text: String,
    pub mark: Option<Mark>,
    pub place: String,
    pub after: Option<String>,
    pub yours: bool,
    pub met: Vec<Met>,
}

impl Held {
    pub fn of(conn: &Db, picture: &Picture) -> Result<Option<Held>, Failure> {
        if let Some((place, mark)) = Self::marked(conn, picture)? {
            return Ok(Some(Held {
                text: mark.words(conn, picture),
                yours: mark.is_you(conn, picture),
                met: Mark::met_of(conn, &place)?,
                mark: Some(mark),
                place,
                after: None,
            }));
        }
        let Some(other) = keep::Keep::on(conn).note_get(AFTER, &picture.key)? else {
            return Ok(None);
        };
        let name = PrKey::shown_of(&other);
        let text = match Picture::kept(conn, &other) {
            Some(theirs) if theirs.merged => return Ok(None),
            Some(theirs) if theirs.closed => format!("held: {name} closed unmerged"),
            Some(_) | None => format!("held: waits for {name} to merge"),
        };
        Ok(Some(Held {
            text,
            mark: None,
            place: String::new(),
            after: Some(other),
            yours: false,
            met: Vec::new(),
        }))
    }

    fn marked(conn: &Db, picture: &Picture) -> Result<Option<(String, Mark)>, Failure> {
        let marks = keep::Keep::on(conn).notes(MARK)?;
        if marks.is_empty() {
            return Ok(None);
        }
        let find = |key: &str| {
            marks
                .iter()
                .find(|(kept, _)| kept == key)
                .and_then(|(_, text)| serde_json::from_str::<Mark>(text).ok())
        };
        let mut at = picture.clone();
        let mut keys = vec![picture.key.clone()];
        if let Some(ref ticket) = picture.ticket {
            keys.push(ticket.to_string());
            keys.extend(
                prw_store::claimed::Claims(conn)
                    .story_of(ticket)
                    .map(|story| story.to_string()),
            );
        }
        let same_repo_mark = marks
            .iter()
            .any(|(kept, _)| PrKey::same_repo(&at.key, kept));
        for _ in 0..DEPTH {
            for key in &keys {
                if let Some(mark) = find(key) {
                    return Ok(Some((key.clone(), mark)));
                }
            }
            if !same_repo_mark {
                break;
            }
            let base = keep::Keep::on(conn)
                .picture_keys(PR)?
                .into_iter()
                .filter(|key| PrKey::same_repo(&at.key, key))
                .filter_map(|key| Picture::kept(conn, &key))
                .find(|other| other.is_below(&at));
            match base {
                Some(base) => {
                    keys = vec![base.key.clone()];
                    at = base;
                }
                None => break,
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "tests/waits.rs"]
mod tests;
