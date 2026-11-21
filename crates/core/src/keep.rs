//! The small facts prw keeps beside the states, in `pr-watch.db`: a PR's latest picture, the dones that wait for
//! their turn, a change asked in a chat, the kind of each item of a PR, and the authors' names. Each is replaced or
//! deleted, never a list of past facts.
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::clock;
use crate::keepreply::POSTED;
pub use crate::keepreply::{Replies, Reply, Standing};
use crate::store::broken;
use crate::wire::Failure;

/// What a done from a job that did not own the state turned into.
pub enum Done {
    /// Never seen.
    New,
    /// Kept, waiting for its turn.
    Waiting,
    /// Already taken: sent twice, it changes nothing.
    Taken,
}

/// Fixes a session staged in `folder`, on a branch whose head its owner read; kept until they are pushed or their
/// lease is lost.
pub struct Staged {
    pub folder: String,
    pub head: String,
    /// The origin head the push's lease is on (a rebased branch's head is not it); the staged head in old rows.
    pub read: String,
}

/// The LIKE pattern (escape `\`) for the keys of a PR's items, `<pr>/<item>`.
pub fn items_like(pr: &str) -> String {
    format!(
        "{}/%",
        pr.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

/// An author's name, kept a week; the ones older go.
pub const NAMES_KEPT: i64 = 7 * clock::DAY;

/// The small notes of a PR's jobs, one value per kind and key: a claim, a read item, a mark, what a session was told,
/// a step that failed on the network. They live in the table `prw serve` keeps its own in, under `note:<kind>:<key>`.
fn note_name(kind: &str, key: &str) -> String {
    format!("note:{kind}:{key}")
}

/// The notes of a repo whose read fails (key: the repo): `READ_FAILING` holds `since|loggedAt|why` in seconds, `READ_TRIED`
/// the second of its last try. The check writes them (`faillog`), the cards read them.
pub const READ_FAILING: &str = "read-failing";
pub const READ_TRIED: &str = "read-tried";

/// The small facts of one connection.
pub struct Keep<'a> {
    conn: &'a Connection,
}

impl<'a> Keep<'a> {
    pub fn on(conn: &'a Connection) -> Self {
        Keep { conn }
    }

    /// A write: a transaction that takes the write lock at once, so two processes never read, then both write.
    fn write(&self) -> Result<Transaction<'a>, Failure> {
        Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate).map_err(broken)
    }

    /// Keep `facts` as the latest picture of `key`, replacing the one before.
    pub fn put_picture(&self, tbl: &str, key: &str, now: i64, facts: &str) -> Result<(), Failure> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO pictures (tbl, key, at, facts) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (tbl, key) DO UPDATE SET at = excluded.at, facts = excluded.facts",
            params![tbl, key, now, facts],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }

    pub fn picture(&self, tbl: &str, key: &str) -> Result<Option<String>, Failure> {
        self.conn
            .query_row(
                "SELECT facts FROM pictures WHERE tbl = ?1 AND key = ?2",
                params![tbl, key],
                |row| row.get(0),
            )
            .optional()
            .map_err(broken)
    }

    /// The keys that have a picture in `tbl`.
    pub fn picture_keys(&self, tbl: &str) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare("SELECT key FROM pictures WHERE tbl = ?1 ORDER BY key")
            .map_err(broken)?;
        let rows = query.query_map([tbl], |row| row.get(0)).map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }

    /// When the latest picture of `key` was kept.
    pub fn picture_at(&self, tbl: &str, key: &str) -> Result<Option<i64>, Failure> {
        self.conn
            .query_row(
                "SELECT at FROM pictures WHERE tbl = ?1 AND key = ?2",
                params![tbl, key],
                |row| row.get(0),
            )
            .optional()
            .map_err(broken)
    }

    pub fn done_state(&self, key: &str, job: &str) -> Result<Done, Failure> {
        let taken: Option<i64> = self
            .conn
            .query_row(
                "SELECT taken FROM dones WHERE key = ?1 AND job = ?2",
                params![key, job],
                |row| row.get(0),
            )
            .optional()
            .map_err(broken)?;
        Ok(match taken {
            None => Done::New,
            Some(0) => Done::Waiting,
            Some(_) => Done::Taken,
        })
    }

    /// Keep a done (its outcome word) for `job`; `taken` says it has been acted on.
    pub fn put_done(
        &self,
        key: &str,
        job: &str,
        outcome: &str,
        taken: bool,
        now: i64,
    ) -> Result<(), Failure> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO dones (key, job, outcome, at, taken) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (key, job) DO UPDATE SET taken = excluded.taken",
            params![key, job, outcome, now, taken],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }

    /// The outcome word kept for `job` while it waits for its turn.
    pub fn waiting_done(&self, key: &str, job: &str) -> Result<Option<String>, Failure> {
        self.conn
            .query_row(
                "SELECT outcome FROM dones WHERE key = ?1 AND job = ?2 AND taken = 0",
                params![key, job],
                |row| row.get(0),
            )
            .optional()
            .map_err(broken)
    }

    /// The change you asked for in a chat, open until its owner's done.
    pub fn put_change(&self, key: &str, why: &str, now: i64) -> Result<(), Failure> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO changes (key, why, at) VALUES (?1, ?2, ?3) ON CONFLICT (key) DO NOTHING",
            params![key, why, now],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }

    pub fn change_open(&self, key: &str) -> Result<bool, Failure> {
        self.conn
            .query_row("SELECT 1 FROM changes WHERE key = ?1", [key], |_| Ok(()))
            .optional()
            .map(|found| found.is_some())
            .map_err(broken)
    }

    pub fn clear_change(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute("DELETE FROM changes WHERE key = ?1", [key])
            .map(|_| ())
            .map_err(broken)
    }

    /// Remember an item of a PR and its kind. Err(owner) when another PR already has an item with that id.
    pub fn put_item(&self, pr: &str, item: &str, kind: &str) -> Result<(), Failure> {
        self.conn
            .execute(
                "INSERT INTO items (pr, item, kind) VALUES (?1, ?2, ?3) ON CONFLICT (pr, item) DO NOTHING",
                params![pr, item, kind],
            )
            .map(|_| ())
            .map_err(broken)
    }

    /// The PRs that have an item with this id.
    pub fn item_owners(&self, item: &str) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare("SELECT pr FROM items WHERE item = ?1 ORDER BY pr")
            .map_err(broken)?;
        let owners = query.query_map([item], |row| row.get(0)).map_err(broken)?;
        owners.collect::<Result<_, _>>().map_err(broken)
    }

    /// The items of a PR with their kind, in the order they were found.
    pub fn items_of(&self, pr: &str) -> Result<Vec<(String, String)>, Failure> {
        let mut query = self
            .conn
            .prepare("SELECT item, kind FROM items WHERE pr = ?1 ORDER BY rowid")
            .map_err(broken)?;
        let rows = query
            .query_map([pr], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }

    /// How many items of the PR are in `state`.
    pub fn items_in(&self, pr: &str, state: &str) -> Result<usize, Failure> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM states WHERE tbl = 'item' AND key LIKE ?1 ESCAPE '\\' AND state = ?2",
                params![items_like(pr), state],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| usize::try_from(count).unwrap_or(0))
            .map_err(broken)
    }

    pub fn put_names(&self, names: &[(String, String)], now: i64) -> Result<usize, Failure> {
        let tx = self.write()?;
        for (login, name) in names {
            tx.execute(
                "INSERT INTO names (login, name, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (login) DO UPDATE SET name = excluded.name, at = excluded.at",
                params![login, name, now],
            )
            .map_err(broken)?;
        }
        tx.execute("DELETE FROM names WHERE at < ?1", [now - NAMES_KEPT])
            .map_err(broken)?;
        let kept = tx
            .query_row("SELECT COUNT(*) FROM names", [], |row| row.get::<_, i64>(0))
            .map_err(broken)?;
        tx.commit().map_err(broken)?;
        Ok(usize::try_from(kept).unwrap_or(0))
    }

    /// The display name GitHub gave for `login` that a check kept (`put_names`); none while it kept none.
    pub fn name_of(&self, login: &str) -> Result<Option<String>, Failure> {
        self.conn
            .query_row("SELECT name FROM names WHERE login = ?1", [login], |row| {
                row.get(0)
            })
            .optional()
            .map_err(broken)
    }

    /// What `prw serve` keeps to start the same next time: its port and token, whether the phone's listener is on and the
    /// network it was turned on in, the look the pages keep (the theme).
    pub fn serve_get(&self, name: &str) -> Result<Option<String>, Failure> {
        self.conn
            .query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .optional()
            .map_err(broken)
    }

    pub fn serve_put(&self, name: &str, value: &str) -> Result<(), Failure> {
        self.serve_put_all(&[(name, value)])
    }

    /// Several of those, kept together in one transaction: all of them, or none.
    pub fn serve_put_all(&self, pairs: &[(&str, &str)]) -> Result<(), Failure> {
        let tx = self.write()?;
        for (name, value) in pairs {
            tx.execute(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)
                 ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                params![name, value],
            )
            .map_err(broken)?;
        }
        tx.commit().map_err(broken)
    }

    pub fn put_staged(&self, key: &str, staged: &Staged, now: i64) -> Result<(), Failure> {
        let Staged { folder, head, read } = staged;
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO staged (key, folder, head, read, at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (key) DO UPDATE SET folder = excluded.folder, head = excluded.head, read = excluded.read,
             at = excluded.at",
            params![key, folder, head, read, now],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }

    pub fn staged(&self, key: &str) -> Result<Option<Staged>, Failure> {
        self.conn
            .query_row(
                "SELECT folder, head, read FROM staged WHERE key = ?1",
                [key],
                |row| {
                    let head: String = row.get(1)?;
                    let read: String = row.get(2)?;
                    Ok(Staged {
                        folder: row.get(0)?,
                        read: if read.is_empty() { head.clone() } else { read },
                        head,
                    })
                },
            )
            .optional()
            .map_err(broken)
    }

    pub fn clear_staged(&self, key: &str) -> Result<(), Failure> {
        self.conn
            .execute("DELETE FROM staged WHERE key = ?1", [key])
            .map(|_| ())
            .map_err(broken)
    }

    /// The PRs with a reply not posted yet or fixes staged.
    pub fn keys_with_unsent(&self) -> Result<Vec<String>, Failure> {
        let mut query = self
            .conn
            .prepare(
                "SELECT key FROM replies WHERE status != ?1 UNION SELECT key FROM staged ORDER BY key",
            )
            .map_err(broken)?;
        let rows = query
            .query_map([POSTED], |row| row.get(0))
            .map_err(broken)?;
        rows.collect::<Result<_, _>>().map_err(broken)
    }

    /// A card's switch: None while its owner never flipped it.
    pub fn switch(&self, key: &str, name: &str) -> Result<Option<bool>, Failure> {
        self.conn
            .query_row(
                "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
                params![key, name],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map(|found| found.map(|value| value != 0))
            .map_err(broken)
    }

    pub fn put_switch(&self, key: &str, name: &str, on: bool) -> Result<(), Failure> {
        let tx = self.write()?;
        tx.execute(
            "INSERT INTO switches (key, name, value) VALUES (?1, ?2, ?3)
             ON CONFLICT (key, name) DO UPDATE SET value = excluded.value",
            params![key, name, on],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)
    }

    pub fn note_put(&self, kind: &str, key: &str, value: &str) -> Result<(), Failure> {
        self.serve_put(&note_name(kind, key), value)
    }

    /// Takes a note for `value` in one write, so two processes never both take it: the note's earlier value (none: it was
    /// not kept) when it was changed, none at all when it held `value` already.
    pub fn note_claim(
        &self,
        kind: &str,
        key: &str,
        value: &str,
    ) -> Result<Option<Option<String>>, Failure> {
        let name = note_name(kind, key);
        let tx = self.write()?;
        let before = self.serve_get(&name)?;
        if before.as_deref() == Some(value) {
            return Ok(None);
        }
        tx.execute(
            "INSERT INTO serve (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            params![name, value],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)?;
        Ok(Some(before))
    }

    pub fn note_get(&self, kind: &str, key: &str) -> Result<Option<String>, Failure> {
        self.serve_get(&note_name(kind, key))
    }

    pub fn note_del(&self, kind: &str, key: &str) -> Result<(), Failure> {
        self.conn
            .execute("DELETE FROM serve WHERE name = ?1", [note_name(kind, key)])
            .map(|_| ())
            .map_err(broken)
    }

    /// The notes of a kind: (key, value), by key.
    pub fn notes(&self, kind: &str) -> Result<Vec<(String, String)>, Failure> {
        self.notes_under(kind, "")
    }

    /// The notes of a kind whose key begins with `under`: (key, value), by key.
    pub fn notes_under(&self, kind: &str, under: &str) -> Result<Vec<(String, String)>, Failure> {
        let (kind_len, prefix) = (note_name(kind, "").len(), note_name(kind, under));
        let mut query = self
            .conn
            .prepare("SELECT name, value FROM serve WHERE substr(name, 1, ?1) = ?2 ORDER BY name")
            .map_err(broken)?;
        let rows = query
            .query_map(
                params![i64::try_from(prefix.len()).unwrap_or(0), prefix],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .map_err(broken)?;
        let found: Vec<(String, String)> = rows.collect::<Result<_, _>>().map_err(broken)?;
        Ok(found
            .into_iter()
            .map(|(name, value)| (name[kind_len..].to_string(), value))
            .collect())
    }

    /// Delete the notes of a kind whose key begins with `under`.
    pub fn note_del_under(&self, kind: &str, under: &str) -> Result<(), Failure> {
        let prefix = note_name(kind, under);
        self.conn
            .execute(
                "DELETE FROM serve WHERE substr(name, 1, ?1) = ?2",
                params![i64::try_from(prefix.len()).unwrap_or(0), prefix],
            )
            .map(|_| ())
            .map_err(broken)
    }
}
