use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::store::{open, Db, SqlError, Store, MIGRATIONS, SCHEMA};
use prw_types::statedir::StateDir;

const MEMORY: &str = ":memory:";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("prw-template-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

#[derive(Debug, PartialEq)]
struct MasterRow {
    name: String,
    sql: Option<String>,
}

#[derive(Debug, PartialEq)]
struct Shape {
    user_version: i64,
    master: Vec<MasterRow>,
    synchronous: i64,
    foreign_keys: i64,
    trusted_schema: i64,
    cell_size_check: i64,
}

impl Shape {
    fn of(db: &Db) -> Shape {
        let rx = db.rx();
        let pragma = |name: &str| -> i64 {
            rx.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
                .unwrap()
        };
        Shape {
            user_version: pragma("user_version"),
            master: rx
                .query_map(
                    "SELECT name, sql FROM sqlite_master ORDER BY name, sql",
                    [],
                    |row| {
                        Ok(MasterRow {
                            name: row.get(0)?,
                            sql: row.get(1)?,
                        })
                    },
                )
                .unwrap(),
            synchronous: pragma("synchronous"),
            foreign_keys: pragma("foreign_keys"),
            trusted_schema: pragma("trusted_schema"),
            cell_size_check: pragma("cell_size_check"),
        }
    }
}

fn write(db: &Db, sql: &str) -> Result<usize, SqlError> {
    db.write(|tx| tx.exec(sql, []))
}

fn memories(db: &Db, key: &str) -> i64 {
    db.rx()
        .query_row("SELECT COUNT(*) FROM memory WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn two_in_memory_opens_run_the_schema_steps_once() {
    let before = MIGRATIONS.with(Cell::get);
    drop(open(Path::new(MEMORY)).unwrap());
    let after_first = MIGRATIONS.with(Cell::get);
    drop(open(Path::new(MEMORY)).unwrap());
    let after_second = MIGRATIONS.with(Cell::get);

    assert!(
        after_first - before <= 1,
        "the first in-memory open ran the schema steps {} times",
        after_first - before
    );
    assert_eq!(
        after_second - before,
        after_first - before,
        "the second in-memory open ran the schema steps again"
    );
}

#[test]
fn a_copied_database_equals_a_migrated_one() {
    let folder = Folder::new("migrated");
    let migrated = Store::open_app(&StateDir::new(&folder.0)).unwrap();
    drop(open(Path::new(MEMORY)).unwrap());
    let copied = open(Path::new(MEMORY)).unwrap();

    let copied_shape = Shape::of(&copied);
    assert_eq!(copied_shape.user_version, i64::try_from(SCHEMA).unwrap());
    assert_eq!(copied_shape.synchronous, 1);
    assert_eq!(copied_shape.foreign_keys, 1);
    assert_eq!(copied_shape.trusted_schema, 0);
    assert_eq!(copied_shape.cell_size_check, 1);
    assert_eq!(copied_shape, Shape::of(&migrated));

    for refused in ["CREATE TABLE intruder (a)", "PRAGMA user_version = 99"] {
        assert!(
            write(&migrated, refused).is_err(),
            "the migrated database let through: {refused}"
        );
        assert!(
            write(&copied, refused).is_err(),
            "the copied database let through: {refused}"
        );
    }
    let allowed = "INSERT INTO memory (key, value, at) VALUES ('allowed', 'yes', 1)";
    assert_eq!(write(&migrated, allowed).unwrap(), 1);
    assert_eq!(write(&copied, allowed).unwrap(), 1);
}

#[test]
fn two_copies_are_apart() {
    let first = open(Path::new(MEMORY)).unwrap();
    let second = open(Path::new(MEMORY)).unwrap();
    write(
        &first,
        "INSERT INTO memory (key, value, at) VALUES ('only-first', 'here', 1)",
    )
    .unwrap();
    let third = open(Path::new(MEMORY)).unwrap();

    assert_eq!(memories(&first, "only-first"), 1);
    assert_eq!(memories(&second, "only-first"), 0);
    assert_eq!(memories(&third, "only-first"), 0);
}
