use super::*;

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["step", "question"]);
    for table in registry.tables() {
        table.check().unwrap();
    }
}
