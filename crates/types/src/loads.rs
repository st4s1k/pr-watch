#[cfg(any(test, feature = "mocks"))]
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Sessions,
    Config,
    Changelog,
    OpenKeys,
    Live,
    PassStates,
    State,
    Statements,
    Models,
    SessionSheet,
    Errors,
    Look,
    ShelvedNote,
    MoveRows,
    CommentThreads,
    TicketText,
}

impl Load {
    pub const ALL: [Load; 16] = [
        Load::Sessions,
        Load::Config,
        Load::Changelog,
        Load::OpenKeys,
        Load::Live,
        Load::PassStates,
        Load::State,
        Load::Statements,
        Load::Models,
        Load::SessionSheet,
        Load::Errors,
        Load::Look,
        Load::ShelvedNote,
        Load::MoveRows,
        Load::CommentThreads,
        Load::TicketText,
    ];
}

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static COUNTS: [Cell<usize>; Load::ALL.len()] = const { [const { Cell::new(0) }; Load::ALL.len()] };
}

pub struct Loads;

impl Loads {
    #[cfg(any(test, feature = "mocks"))]
    pub fn note(load: Load) {
        COUNTS.with(|counts| counts[load as usize].set(counts[load as usize].get() + 1));
    }

    #[cfg(not(any(test, feature = "mocks")))]
    pub fn note(_load: Load) {}

    #[cfg(any(test, feature = "mocks"))]
    pub fn reset() {
        COUNTS.with(|counts| counts.iter().for_each(|count| count.set(0)));
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn count(load: Load) -> usize {
        COUNTS.with(|counts| counts[load as usize].get())
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn counts() -> [usize; Load::ALL.len()] {
        Load::ALL.map(Self::count)
    }
}
