use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

pub struct RebasedFrom;

impl RebasedFrom {
    pub const NOTE: &'static str = "rebased-from";
    const MOST: usize = 20;

    pub fn keys(conn: &Db) -> Result<Vec<String>, Failure> {
        let notes = keep::Keep::on(conn).notes(Self::NOTE)?;
        Ok(notes.into_iter().map(|(key, _)| key).collect())
    }

    pub fn heads(conn: &Db, key: &str) -> Result<Vec<String>, Failure> {
        let note = keep::Keep::on(conn).note_get(Self::NOTE, key)?;
        Ok(note
            .iter()
            .flat_map(|note| note.split_whitespace())
            .map(String::from)
            .collect())
    }

    pub fn with(heads: &[String], old: &str) -> String {
        let before = heads.iter().map(String::as_str).filter(|head| *head != old);
        std::iter::once(old)
            .chain(before)
            .take(Self::MOST)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn add(conn: &Db, key: &str, old: &str) -> Result<(), Failure> {
        let heads = Self::heads(conn, key)?;
        keep::Keep::on(conn).note_put(Self::NOTE, key, &Self::with(&heads, old))
    }

    pub fn stood_on(heads: &[String], holds: impl Fn(&str) -> bool) -> Option<&str> {
        heads.iter().map(String::as_str).find(|head| holds(head))
    }
}

#[cfg(test)]
#[path = "tests/rebasedfrom.rs"]
mod tests;
