use super::*;
use crate::store::{open, STEPS};
use std::collections::{BTreeMap, BTreeSet};

fn schema_tables() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for step in STEPS {
        let mut rest = step;
        while let Some((_, after)) = rest.split_once("CREATE TABLE ") {
            let name = after
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("");
            if !name.is_empty() {
                found.insert(name.to_string());
            }
            rest = after;
        }
    }
    found
}

#[test]
fn table_classes_cover_every_schema_table_exactly_once() {
    let schema = schema_tables();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, _) in TABLE_CLASSES {
        *seen.entry(*name).or_insert(0) += 1;
    }
    let dupes: Vec<&&str> = seen
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(name, _)| name)
        .collect();
    assert!(dupes.is_empty(), "duplicate table classes: {dupes:?}");
    let classified: BTreeSet<String> = seen.keys().map(|name| (*name).to_string()).collect();
    let missing: Vec<&String> = schema.difference(&classified).collect();
    let extra: Vec<&String> = classified.difference(&schema).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing: {missing:?}, extra: {extra:?}"
    );
}

#[test]
fn authorizer_enforces_table_classes_and_blocks_ddl_by_role() {
    const TEST_CLASSES: &[(&str, TableClass)] = &[
        ("rev", TableClass::Reviews),
        ("staged", TableClass::Delivery),
    ];
    let mut prw = open(std::path::Path::new(":memory:")).unwrap();
    Authorizer::install(prw.raw_mut(), Role::PrWatch);
    let delivery_write = prw.write(|tx| {
        tx.exec(
            "INSERT INTO staged (key, folder, head, at) VALUES ('k', 'f', 'h', 1)",
            [],
        )
    });
    assert!(
        delivery_write.is_err(),
        "pr-watch cannot write delivery table: {delivery_write:?}"
    );
    prw.write(|tx| tx.exec("INSERT INTO serve (name, value) VALUES ('k', 'v')", []))
        .unwrap();
    let ddl = prw.raw().execute_batch("DROP TABLE memory;");
    assert!(ddl.is_err(), "DDL must be denied after open: {ddl:?}");

    let mut dlvr_raw = rusqlite::Connection::open_in_memory().unwrap();
    dlvr_raw
        .execute_batch(
            "CREATE TABLE rev (k TEXT NOT NULL);
             CREATE TABLE staged (key TEXT NOT NULL, folder TEXT NOT NULL, head TEXT NOT NULL, at INTEGER NOT NULL);",
        )
        .unwrap();
    Authorizer::install_with(&mut dlvr_raw, Role::TicketWorkflow, TEST_CLASSES);
    assert!(dlvr_raw
        .execute("INSERT INTO rev (k) VALUES ('x')", [])
        .is_err());
    dlvr_raw
        .execute(
            "INSERT INTO staged (key, folder, head, at) VALUES ('k', 'f', 'h', 1)",
            [],
        )
        .unwrap();
}
