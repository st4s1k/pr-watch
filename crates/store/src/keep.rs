use std::collections::{BTreeMap, HashMap, HashSet};

use crate::notename::NoteName;
use crate::sessionreads::SESSION_READS;
use crate::store::{broken, params, AsRx, Db, Rx, Tx};

pub use crate::keepreply::{Replies, Reply, Standing};
pub use crate::readfailing::ReadFailing;
pub use crate::say::{table as say_table, Say, SayEvent, SayMove};
pub use crate::staged::Staged;
use prw_types::clock;
use prw_types::commitsha::CommitSha;
use prw_types::failure::Failure;
use prw_types::loads::{Load, Loads};
use prw_types::sessionid::SessionId;

pub enum Done {
    New,
    Waiting,
    Taken,
}

pub fn items_like(pr: &str) -> String {
    format!(
        "{}/%",
        pr.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

pub const NAMES_KEPT: i64 = 7 * clock::DAY;

pub(crate) const NOTES_UNDER: &str =
    "SELECT name, value FROM serve WHERE name >= ?1 AND name < ?1 || char(1114111) ORDER BY name";
const NOTE_LAST_UNDER: &str =
    "SELECT name FROM serve WHERE name >= ?1 AND name < ?1 || char(1114111) ORDER BY name DESC LIMIT 1";
const NOTE_DEL_UNDER: &str = "DELETE FROM serve WHERE name >= ?1 AND name < ?1 || char(1114111)";

pub(crate) const NOTE: &str = "note:";

const NEVER_SHELVED: [&str; 3] = [REVIEW_RUN, REVIEW_PLAN, SESSION_READS];

pub(crate) fn note_name(kind: &str, key: &str) -> String {
    format!("{NOTE}{kind}:{key}")
}

fn put_serve(tx: &Tx<'_>, name: &str, value: &str) -> Result<(), Failure> {
    tx.exec(
        "INSERT INTO serve (name, value) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value WHERE serve.value != excluded.value",
        params![name, value],
    )
    .map(|_| ())
    .map_err(broken)
}

pub fn put_item(tx: &Tx<'_>, pr: &str, item: &str, kind: &str) -> Result<(), Failure> {
    tx.exec(
        "INSERT INTO items (pr, item, kind) VALUES (?1, ?2, ?3) ON CONFLICT (pr, item) DO NOTHING",
        params![pr, item, kind],
    )
    .map(|_| ())
    .map_err(broken)
}

pub fn put_staged(tx: &Tx<'_>, key: &str, staged: &Staged, now: i64) -> Result<(), Failure> {
    let head = staged.head.as_ref().map_or("", CommitSha::as_str);
    let read = staged.read.as_ref().map_or("", CommitSha::as_str);
    tx.exec(
        "INSERT INTO staged (key, folder, head, read, at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (key) DO UPDATE SET folder = excluded.folder, head = excluded.head, read = excluded.read,
         at = excluded.at",
        params![key, &staged.folder, head, read, now],
    )
    .map(|_| ())
    .map_err(broken)
}

pub fn put_note(tx: &Tx<'_>, kind: &str, key: &str, value: &str) -> Result<(), Failure> {
    put_serve(tx, &note_name(kind, key), value)
}

pub fn clear_note(tx: &Tx<'_>, kind: &str, key: &str) -> Result<(), Failure> {
    tx.exec("DELETE FROM serve WHERE name = ?1", [note_name(kind, key)])
        .map(|_| ())
        .map_err(broken)
}

pub(crate) fn serve_get_rx(rx: &impl AsRx, name: &str) -> Result<Option<String>, Failure> {
    let rx = rx.as_rx();
    let one = || {
        rx.query_opt("SELECT value FROM serve WHERE name = ?1", [name], |row| {
            row.get(0)
        })
        .map_err(broken)
    };
    let shelved = if name.starts_with(NOTE) {
        shelved_notes(&rx, name, |notes| notes.get(name).cloned())
    } else {
        rx.shelved(&format!("serve:{name}"), one, Option::clone)
    };
    shelved.unwrap_or_else(one)
}

fn shelved_notes<T>(
    rx: &Rx<'_>,
    name: &str,
    pick: impl FnOnce(&BTreeMap<String, String>) -> T,
) -> Option<Result<T, Failure>> {
    let NoteName { kind, key } = NoteName::read(name)?;
    if NEVER_SHELVED.contains(&kind) {
        return None;
    }
    let slot = &name[..name.len() - key.len()];
    rx.shelved(
        slot,
        || {
            Ok(note_rows(rx, slot)?
                .into_iter()
                .inspect(|_| Loads::note(Load::ShelvedNote))
                .collect())
        },
        pick,
    )
}

fn note_rows(rx: &Rx<'_>, prefix: &str) -> Result<Vec<(String, String)>, Failure> {
    rx.query_map(NOTES_UNDER, [prefix], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(broken)
}

fn notes_under_rx(rx: &impl AsRx, prefix: &str) -> Result<Vec<(String, String)>, Failure> {
    let rx = rx.as_rx();
    shelved_notes(&rx, prefix, |notes| {
        notes
            .range(prefix.to_string()..)
            .take_while(|(name, _)| name.starts_with(prefix))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    })
    .unwrap_or_else(|| note_rows(&rx, prefix))
}

pub const READ_FAILING: &str = "read-failing";
pub const READ_SLOW: &str = "read-slow";
pub const READ_WELL: &str = "read-well";
pub const AUTO_REVIEW: &str = "auto_review";
pub const READ_TRIED: &str = "read-tried";
pub const SERVER_GONE: &str = "server-gone";
pub const PUSH_NOTE: &str = "push_note";
pub const WAITS_FOR_PR: &str = "after";
pub const MERGES_AFTER_PR: &str = "merge-after";
pub const LOOK_DONE: &str = "short-done";
pub const LOOK_DONE_BEFORE: &str = "short-done-before";
pub const LOOK_COMMENT: &str = "short-comment";
pub(crate) const LOOK_MARKS: [&str; 3] = [LOOK_DONE, LOOK_DONE_BEFORE, LOOK_COMMENT];
pub const OWED_TIME: &str = "owes";
pub const REVIEW_RUN: &str = "review-run";
pub const REVIEW_PLAN: &str = "review-plan";
pub(crate) const SESSION_ENDED_AT: &str = "MAX(event_at, began)";

pub struct Keep<'a, C: AsRx = Db> {
    db: &'a C,
}

impl<'a, C: AsRx> Keep<'a, C> {
    pub fn on(db: &'a C) -> Self {
        Keep { db }
    }

    pub fn picture(&self, tbl: &str, key: &str) -> Result<Option<String>, Failure> {
        self.picture_part(tbl, key, "facts", |(facts, _)| facts.clone())
    }

    fn picture_part<T: rusqlite::types::FromSql>(
        &self,
        tbl: &str,
        key: &str,
        column: &str,
        part: impl FnOnce(&(String, i64)) -> T,
    ) -> Result<Option<T>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            &format!("pictures:{tbl}"),
            || self.pictures(tbl),
            |pictures: &HashMap<String, (String, i64)>| pictures.get(key).map(part),
        )
        .unwrap_or_else(|| {
            rx.query_opt(
                &format!("SELECT {column} FROM pictures WHERE tbl = ?1 AND key = ?2"),
                params![tbl, key],
                |row| row.get(0),
            )
            .map_err(broken)
        })
    }

    fn pictures(&self, tbl: &str) -> Result<HashMap<String, (String, i64)>, Failure> {
        self.db
            .as_rx()
            .query_map(
                "SELECT key, facts, at FROM pictures WHERE tbl = ?1",
                [tbl],
                |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))),
            )
            .map(|rows| rows.into_iter().collect())
            .map_err(broken)
    }

    pub fn picture_keys(&self, tbl: &str) -> Result<Vec<String>, Failure> {
        self.db
            .as_rx()
            .query_map(
                "SELECT key FROM pictures WHERE tbl = ?1 ORDER BY key",
                [tbl],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn picture_at(&self, tbl: &str, key: &str) -> Result<Option<i64>, Failure> {
        self.picture_part(tbl, key, "at", |(_, at)| *at)
    }

    pub fn done_state(&self, key: &str, job: &str) -> Result<Done, Failure> {
        let taken: Option<i64> = self
            .db
            .as_rx()
            .query_opt(
                "SELECT taken FROM dones WHERE key = ?1 AND job = ?2",
                params![key, job],
                |row| row.get(0),
            )
            .map_err(broken)?;
        Ok(match taken {
            None => Done::New,
            Some(0) => Done::Waiting,
            Some(_) => Done::Taken,
        })
    }

    pub fn waiting_done(&self, key: &str, job: &str) -> Result<Option<String>, Failure> {
        self.db
            .as_rx()
            .query_opt(
                "SELECT outcome FROM dones WHERE key = ?1 AND job = ?2 AND taken = 0",
                params![key, job],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn change_open(&self, key: &str) -> Result<bool, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "changes",
            || {
                rx.query_map("SELECT key FROM changes", [], |row| row.get(0))
                    .map(|keys| keys.into_iter().collect())
                    .map_err(broken)
            },
            |open: &HashSet<String>| open.contains(key),
        )
        .unwrap_or_else(|| {
            rx.query_opt("SELECT 1 FROM changes WHERE key = ?1", [key], |_| Ok(()))
                .map(|found| found.is_some())
                .map_err(broken)
        })
    }

    pub fn item_owners(&self, item: &str) -> Result<Vec<String>, Failure> {
        self.db
            .as_rx()
            .query_map(
                "SELECT pr FROM items WHERE item = ?1 ORDER BY pr",
                [item],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn items_of(&self, pr: &str) -> Result<Vec<(String, String)>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "items",
            || self.all_items(),
            |items: &HashMap<String, Vec<(String, String)>>| {
                items.get(pr).cloned().unwrap_or_default()
            },
        )
        .unwrap_or_else(|| {
            rx.query_map(
                "SELECT item, kind FROM items WHERE pr = ?1 ORDER BY rowid",
                [pr],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(broken)
        })
    }

    fn all_items(&self) -> Result<HashMap<String, Vec<(String, String)>>, Failure> {
        let rows: Vec<(String, String, String)> = self
            .db
            .as_rx()
            .query_map(
                "SELECT pr, item, kind FROM items ORDER BY rowid",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(broken)?;
        let mut items: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for (pr, item, kind) in rows {
            items.entry(pr).or_default().push((item, kind));
        }
        Ok(items)
    }

    pub fn items_in(&self, pr: &str, state: &str) -> Result<usize, Failure> {
        let rx = self.db.as_rx();
        let under = format!("{pr}/");
        crate::door::Kept::shelved(&rx, "item", |items| {
            items
                .iter()
                .filter(|(key, kept)| {
                    kept.state == state
                        && key
                            .as_bytes()
                            .get(..under.len())
                            .is_some_and(|head| head.eq_ignore_ascii_case(under.as_bytes()))
                })
                .count()
        })
        .unwrap_or_else(|| {
            rx.query_row(
                "SELECT COUNT(*) FROM states WHERE tbl = 'item' AND key LIKE ?1 ESCAPE '\\' AND state = ?2",
                params![items_like(pr), state],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| usize::try_from(count).unwrap_or(0))
            .map_err(broken)
        })
    }

    pub fn name_of(
        &self,
        login: &prw_types::gitlogin::GitLogin,
    ) -> Result<Option<String>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "names",
            || self.all_names(),
            |names: &HashMap<String, String>| names.get(login.as_str()).cloned(),
        )
        .unwrap_or_else(|| {
            rx.query_opt("SELECT name FROM names WHERE login = ?1", [login], |row| {
                row.get(0)
            })
            .map_err(broken)
        })
    }

    fn all_names(&self) -> Result<HashMap<String, String>, Failure> {
        self.db
            .as_rx()
            .query_map("SELECT login, name FROM names", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map(|rows| rows.into_iter().collect())
            .map_err(broken)
    }

    pub fn serve_get(&self, name: &str) -> Result<Option<String>, Failure> {
        serve_get_rx(self.db, name)
    }

    pub fn staged(&self, key: &str) -> Result<Option<Staged>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "staged",
            || self.all_staged(),
            |staged: &HashMap<String, Staged>| staged.get(key).cloned(),
        )
        .unwrap_or_else(|| {
            rx.query_opt(
                "SELECT folder, head, read FROM staged WHERE key = ?1",
                [key],
                |row| Staged::of_row(row, 0),
            )
            .map_err(broken)
        })
    }

    fn all_staged(&self) -> Result<HashMap<String, Staged>, Failure> {
        self.db
            .as_rx()
            .query_map("SELECT key, folder, head, read FROM staged", [], |row| {
                Ok((row.get(0)?, Staged::of_row(row, 1)?))
            })
            .map(|rows| rows.into_iter().collect())
            .map_err(broken)
    }

    pub fn ended_fixes(&self, pr: &str) -> Result<Vec<(SessionId, i64)>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "ended_fixes",
            || self.all_ended_fixes(),
            |fixes: &HashMap<String, Vec<(SessionId, i64)>>| {
                fixes.get(pr).cloned().unwrap_or_default()
            },
        )
        .unwrap_or_else(|| {
            rx.query_map(
                &format!(
                    "SELECT id, {SESSION_ENDED_AT} FROM sessions
                     WHERE state = 'ended' AND kind = 'fix' AND pr = ?1 ORDER BY began DESC, id"
                ),
                [pr],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(broken)
        })
    }

    fn all_ended_fixes(&self) -> Result<HashMap<String, Vec<(SessionId, i64)>>, Failure> {
        let rows: Vec<(String, SessionId, i64)> = self
            .db
            .as_rx()
            .query_map(
                &format!(
                    "SELECT pr, id, {SESSION_ENDED_AT} FROM sessions
                     WHERE state = 'ended' AND kind = 'fix' ORDER BY began DESC, id"
                ),
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(broken)?;
        let mut fixes: HashMap<String, Vec<(SessionId, i64)>> = HashMap::new();
        for (pr, id, ended_at) in rows {
            fixes.entry(pr).or_default().push((id, ended_at));
        }
        Ok(fixes)
    }

    pub fn session_lives(&self, kind: &str, ticket: &str, pr: &str) -> Result<bool, Failure> {
        self.db
            .as_rx()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sessions WHERE state != 'ended' AND kind = ?1
                 AND CASE WHEN kind = 'build' THEN ?2 != '' AND key = ?2 ELSE pr = ?3 END)",
                params![kind, ticket, pr],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn session_asks(&self, id: &str) -> Result<bool, Failure> {
        let waits: bool = self
            .db
            .as_rx()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1 AND state = 'waits_for_approval')",
                [id],
                |row| row.get(0),
            )
            .map_err(broken)?;
        Ok(waits || self.note_get("asking", id)?.is_some())
    }

    pub fn session_began(
        &self,
        kind: &str,
        ticket: &str,
        pr: &str,
        since: i64,
    ) -> Result<bool, Failure> {
        self.db
            .as_rx()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sessions WHERE kind = ?1
                 AND CASE WHEN kind = 'build' THEN ?2 != '' AND key = ?2 ELSE pr = ?3 END
                 AND began >= ?4)",
                params![kind, ticket, pr, since],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn keys_with_unsent(&self) -> Result<Vec<String>, Failure> {
        self.db
            .as_rx()
            .query_map(
                "SELECT substr(key, 1, instr(key, '/') - 1) FROM states
                     WHERE tbl = 'say' AND state NOT IN ('posted', 'dropped')
                 UNION SELECT key FROM staged ORDER BY 1",
                [],
                |row| row.get(0),
            )
            .map_err(broken)
    }

    pub fn switch(&self, key: &str, name: &str) -> Result<Option<bool>, Failure> {
        let rx = self.db.as_rx();
        rx.shelved(
            "switches",
            || self.all_switches(),
            |switches: &HashMap<String, HashMap<String, bool>>| {
                switches.get(key).and_then(|named| named.get(name)).copied()
            },
        )
        .unwrap_or_else(|| {
            rx.query_opt(
                "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
                params![key, name],
                |row| row.get::<_, i64>(0),
            )
            .map(|found| found.map(|value| value != 0))
            .map_err(broken)
        })
    }

    fn all_switches(&self) -> Result<HashMap<String, HashMap<String, bool>>, Failure> {
        let rows: Vec<(String, String, i64)> = self
            .db
            .as_rx()
            .query_map("SELECT key, name, value FROM switches", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(broken)?;
        let mut found: HashMap<String, HashMap<String, bool>> = HashMap::new();
        for (key, name, value) in rows {
            found.entry(key).or_default().insert(name, value != 0);
        }
        Ok(found)
    }

    pub fn note_get(&self, kind: &str, key: &str) -> Result<Option<String>, Failure> {
        self.serve_get(&note_name(kind, key))
    }

    pub fn notes(&self, kind: &str) -> Result<Vec<(String, String)>, Failure> {
        self.notes_under(kind, "")
    }

    pub fn notes_under(&self, kind: &str, under: &str) -> Result<Vec<(String, String)>, Failure> {
        let kind_len = note_name(kind, "").len();
        Ok(notes_under_rx(self.db, &note_name(kind, under))?
            .into_iter()
            .map(|(name, value)| (name[kind_len..].to_string(), value))
            .collect())
    }
}

impl Keep<'_, Db> {
    fn write<T>(&self, work: impl FnOnce(&Tx<'_>) -> Result<T, Failure>) -> Result<T, Failure> {
        self.db.write(work)
    }

    fn write_for_key<T>(
        &self,
        key: &str,
        work: impl FnOnce(&Tx<'_>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        self.db.write_tracked(Some(key), work)
    }

    fn write_note<T>(
        &self,
        kind: &str,
        key: &str,
        work: impl FnOnce(&Tx<'_>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        match (NoteName { kind, key }).only_pr_changed() {
            Some(pr_key) => self.write_for_key(pr_key, work),
            None => self.write(work),
        }
    }

    pub fn put_picture(&self, tbl: &str, key: &str, now: i64, facts: &str) -> Result<(), Failure> {
        self.write(|tx| {
            tx.exec(
                "INSERT INTO pictures (tbl, key, at, facts) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (tbl, key) DO UPDATE SET at = excluded.at, facts = excluded.facts",
                params![tbl, key, now, facts],
            )
            .map_err(broken)?;
            Ok(())
        })
    }

    pub fn put_done(
        &self,
        key: &str,
        job: &str,
        outcome: &str,
        taken: bool,
        now: i64,
    ) -> Result<(), Failure> {
        self.write(|tx| {
            tx.exec(
                "INSERT INTO dones (key, job, outcome, at, taken) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (key, job) DO UPDATE SET outcome = excluded.outcome, at = MAX(dones.at, excluded.at), taken = excluded.taken",
                params![key, job, outcome, now, taken],
            )
            .map_err(broken)?;
            Ok(())
        })
    }

    pub fn put_change(&self, key: &str, why: &str, now: i64) -> Result<(), Failure> {
        self.write_for_key(key, |tx| {
            tx.exec(
                "INSERT INTO changes (key, why, at) VALUES (?1, ?2, ?3) ON CONFLICT (key) DO NOTHING",
                params![key, why, now],
            )
            .map_err(broken)?;
            Ok(())
        })
    }

    pub fn clear_change(&self, key: &str) -> Result<(), Failure> {
        self.write_for_key(key, |tx| {
            tx.exec("DELETE FROM changes WHERE key = ?1", [key])
                .map(|_| ())
                .map_err(broken)
        })
    }

    pub fn put_item(&self, pr: &str, item: &str, kind: &str) -> Result<(), Failure> {
        self.write_for_key(pr, |tx| put_item(tx, pr, item, kind))
    }

    pub fn put_names(
        &self,
        names: &[(prw_types::gitlogin::GitLogin, String)],
        now: i64,
    ) -> Result<usize, Failure> {
        self.write(|tx| {
            for (login, name) in names {
                tx.exec(
                    "INSERT INTO names (login, name, at) VALUES (?1, ?2, ?3)
                     ON CONFLICT (login) DO UPDATE SET name = excluded.name, at = excluded.at",
                    params![login, name, now],
                )
                .map_err(broken)?;
            }
            tx.exec("DELETE FROM names WHERE at < ?1", [now - NAMES_KEPT])
                .map_err(broken)?;
            let kept = tx
                .query_row("SELECT COUNT(*) FROM names", [], |row| row.get::<_, i64>(0))
                .map_err(broken)?;
            Ok(usize::try_from(kept).unwrap_or(0))
        })
    }

    pub fn serve_put(&self, name: &str, value: &str) -> Result<(), Failure> {
        self.serve_put_all(&[(name, value)])
    }

    pub fn serve_put_all(&self, pairs: &[(&str, &str)]) -> Result<(), Failure> {
        self.write(|tx| {
            for (name, value) in pairs {
                put_serve(tx, name, value)?;
            }
            Ok(())
        })
    }

    pub fn put_staged(&self, key: &str, staged: &Staged, now: i64) -> Result<(), Failure> {
        self.write_for_key(key, |tx| put_staged(tx, key, staged, now))
    }

    pub fn clear_staged(&self, key: &str) -> Result<(), Failure> {
        self.write_for_key(key, |tx| {
            tx.exec("DELETE FROM staged WHERE key = ?1", [key])
                .map(|_| ())
                .map_err(broken)
        })
    }

    pub fn put_switch(&self, key: &str, name: &str, on: bool) -> Result<(), Failure> {
        self.write_for_key(key, |tx| {
            tx.exec(
                "INSERT INTO switches (key, name, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key, name) DO UPDATE SET value = excluded.value WHERE switches.value != excluded.value",
                params![key, name, on],
            )
            .map_err(broken)?;
            Ok(())
        })
    }

    pub fn read_failing(&self, repo: &str) -> Result<Option<ReadFailing>, Failure> {
        Ok(self
            .note_get(READ_FAILING, repo)?
            .and_then(|text| ReadFailing::parse(&text, prw_core::reach::says_network)))
    }

    pub fn put_read_failing(&self, repo: &str, failing: &ReadFailing) -> Result<(), Failure> {
        self.note_put(READ_FAILING, repo, &failing.encode())
    }

    pub fn note_put(&self, kind: &str, key: &str, value: &str) -> Result<(), Failure> {
        let name = note_name(kind, key);
        self.write_note(kind, key, |tx| put_serve(tx, &name, value))
    }

    pub fn note_append(&self, kind: &str, prefix: &str, value: &str) -> Result<(), Failure> {
        let base = note_name(kind, prefix);
        self.write(|tx| {
            let last: Option<String> = tx
                .query_opt(NOTE_LAST_UNDER, [&base], |row| row.get(0))
                .map_err(broken)?;
            let next = last
                .as_deref()
                .and_then(|name| name.strip_prefix(&base))
                .and_then(|tail| tail.parse::<u64>().ok())
                .map_or(0, |n| n + 1);
            put_serve(tx, &format!("{base}{next:09}"), value)
        })
    }

    pub fn note_claim(
        &self,
        kind: &str,
        key: &str,
        value: &str,
    ) -> Result<Option<Option<String>>, Failure> {
        let name = note_name(kind, key);
        self.write_note(kind, key, |tx| {
            let before = serve_get_rx(tx, &name)?;
            if before.as_deref() == Some(value) {
                return Ok(None);
            }
            put_serve(tx, &name, value)?;
            Ok(Some(before))
        })
    }

    pub fn note_lease(&self, kind: &str, key: &str, now: i64, lasts: i64) -> Result<bool, Failure> {
        let name = note_name(kind, key);
        self.write_note(kind, key, |tx| {
            let held = serve_get_rx(tx, &name)?
                .and_then(|since| since.parse::<i64>().ok())
                .is_some_and(|since| (now - since).abs() < lasts);
            if held {
                return Ok(false);
            }
            put_serve(tx, &name, &now.to_string())?;
            Ok(true)
        })
    }

    pub fn note_update<T>(
        &self,
        kind: &str,
        key: &str,
        update: impl FnOnce(Option<String>) -> Result<(String, T), Failure>,
    ) -> Result<T, Failure> {
        let name = note_name(kind, key);
        self.write_note(kind, key, |tx| {
            let before = serve_get_rx(tx, &name)?;
            let (after, out) = update(before)?;
            put_serve(tx, &name, &after)?;
            Ok(out)
        })
    }

    pub fn note_del(&self, kind: &str, key: &str) -> Result<(), Failure> {
        self.write_note(kind, key, |tx| {
            tx.exec("DELETE FROM serve WHERE name = ?1", [note_name(kind, key)])
                .map(|_| ())
                .map_err(broken)
        })
    }

    pub fn note_del_under(&self, kind: &str, under: &str) -> Result<(), Failure> {
        self.write(|tx| {
            tx.exec(NOTE_DEL_UNDER, [note_name(kind, under)])
                .map(|_| ())
                .map_err(broken)
        })
    }
}

#[cfg(test)]
#[path = "tests/keep.rs"]
mod tests;
