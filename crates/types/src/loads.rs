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
}

impl Load {
    pub const ALL: [Load; 7] = [
        Load::Sessions,
        Load::Config,
        Load::Changelog,
        Load::OpenKeys,
        Load::Live,
        Load::PassStates,
        Load::State,
    ];
}

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static COUNTS: [Cell<usize>; 7] = const {
        [
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
            Cell::new(0),
        ]
    };
}

pub struct Loads;

impl Loads {
    pub fn note(load: Load) {
        #[cfg(any(test, feature = "mocks"))]
        COUNTS.with(|counts| counts[load as usize].set(counts[load as usize].get() + 1));
        #[cfg(not(any(test, feature = "mocks")))]
        let _ = load;
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn reset() {
        COUNTS.with(|counts| counts.iter().for_each(|count| count.set(0)));
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn count(load: Load) -> usize {
        COUNTS.with(|counts| counts[load as usize].get())
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn counts() -> [usize; 7] {
        Load::ALL.map(Self::count)
    }
}
