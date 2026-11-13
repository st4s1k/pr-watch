use super::*;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert_eq!(prw_core::state::sound::<Pr>(), Ok(()));
}

#[test]
fn the_tables_are_whole() {
    let mut registry = Registry::default();
    register(&mut registry);
    assert_eq!(registry.names(), ["pr", "item"]);
    for table in registry.tables() {
        table.check().unwrap();
    }
}
