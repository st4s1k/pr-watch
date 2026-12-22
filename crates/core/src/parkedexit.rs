use crate::table::{Owner, TableDef, Who};

const STOP: &str = "stop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParkedExit {
    Stop,
    ByHand,
    Yours,
    NextMove,
}

impl ParkedExit {
    pub fn of(table: &TableDef, state: &str) -> ParkedExit {
        if Self::stops(table, state) {
            return ParkedExit::Stop;
        }
        match table.state(state).map(|def| def.owner) {
            Some(Owner::Session(_)) => ParkedExit::ByHand,
            Some(Owner::You) => ParkedExit::Yours,
            Some(Owner::App | Owner::Github | Owner::Teammates | Owner::Itself | Owner::Nobody)
            | None => ParkedExit::NextMove,
        }
    }

    pub fn stops(table: &TableDef, state: &str) -> bool {
        table.row(Some(state), STOP, Who::You).is_some()
    }
}

#[cfg(test)]
#[path = "tests/parkedexit.rs"]
mod tests;
