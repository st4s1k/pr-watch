use std::collections::BTreeSet;

use prw_store::store::Store;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use rusqlite::Connection;

use crate::Checker;

const RELEASE_SQL: &str = include_str!("release.sql");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct StateWord {
    table: String,
    word: String,
}

#[allow(clippy::disallowed_methods)]
fn opened_words() -> BTreeSet<StateWord> {
    let dir = fresh_dir("prw-release-states");
    let state_dir = StateDir::new(&dir);
    {
        let conn = Connection::open(state_dir.db()).unwrap();
        conn.execute_batch(RELEASE_SQL).unwrap();
    }
    {
        let _db = Store::open_app(&state_dir).unwrap();
    }
    let conn = Connection::open(state_dir.db()).unwrap();
    let mut words = BTreeSet::new();
    let mut stmt = conn.prepare("SELECT tbl, state FROM states").unwrap();
    let rows = stmt
        .query_map([], |row| {
            Ok(StateWord {
                table: row.get(0)?,
                word: row.get(1)?,
            })
        })
        .unwrap();
    for row in rows {
        words.insert(row.unwrap());
    }
    let mut stmt = conn.prepare("SELECT state FROM sessions").unwrap();
    let rows = stmt
        .query_map([], |row| {
            Ok(StateWord {
                table: "session".to_string(),
                word: row.get(0)?,
            })
        })
        .unwrap();
    for row in rows {
        words.insert(row.unwrap());
    }
    words
}

fn registry_words() -> BTreeSet<StateWord> {
    let registry = Checker::default_registry();
    let mut words = BTreeSet::new();
    for table in registry.tables() {
        for state in &table.states {
            words.insert(StateWord {
                table: table.name.to_string(),
                word: state.id.to_string(),
            });
        }
    }
    words
}

#[test]
fn every_state_word_a_release_wrote_is_still_known() {
    let known = registry_words();
    let misses: Vec<String> = opened_words()
        .into_iter()
        .filter(|entry| !known.contains(entry))
        .map(|entry| {
            format!(
                "{} {}: rows of an installed release hold this word, add a schema step that renames it",
                entry.table, entry.word
            )
        })
        .collect();
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn every_state_has_a_row_in_the_old_database() {
    let opened = opened_words();
    let misses: Vec<String> = registry_words()
        .into_iter()
        .filter(|entry| !opened.contains(entry))
        .map(|entry| {
            format!(
                "{} {} is new: add a row for it to release.sql",
                entry.table, entry.word
            )
        })
        .collect();
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
