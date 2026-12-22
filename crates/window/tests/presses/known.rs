use super::listed::{ListedIndex, Place};
use super::row::TargetPane;
use super::runner::Rule;

pub struct KnownRow {
    rule: Rule,
    place: Place,
    label: &'static str,
}

impl KnownRow {
    pub const ALL: &'static [KnownRow] = &[
        KnownRow {
            rule: Rule::ErrorFreesButton,
            place: Place::Bar,
            label: "Notifications",
        },
        KnownRow {
            rule: Rule::ErrorFreesButton,
            place: Place::Pane(TargetPane::MyPrs),
            label: "Chat about api#0",
        },
        KnownRow {
            rule: Rule::ErrorFreesButton,
            place: Place::Pane(TargetPane::MyPrs),
            label: "Chat about API-0",
        },
        KnownRow {
            rule: Rule::ErrorFreesButton,
            place: Place::Pane(TargetPane::Tickets),
            label: "Chat about API-0",
        },
    ];

    pub fn is(&self, rule: Rule, place: Place, label: &str) -> bool {
        self.rule == rule && self.place == place && self.label == ListedIndex::without_ids(label)
    }
}
