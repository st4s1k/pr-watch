//! The state tables of a ticket's step and of the question a session asks you on a ticket.
#![deny(clippy::wildcard_enum_match_arm)]
mod question;
mod step;

use prw_core::table::Registry;

pub fn register(registry: &mut Registry) {
    registry.add(step::table());
    registry.add(question::table());
}

#[cfg(test)]
mod tests {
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
}
