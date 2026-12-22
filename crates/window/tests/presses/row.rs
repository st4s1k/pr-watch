use super::late::Turn;
use proptest::prelude::*;
use prw_window::pane::Pane;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetPane {
    MyPrs,
    Reviews,
    Tickets,
    Recent,
    Settings,
    Chat,
}

impl TargetPane {
    pub const ALL: [TargetPane; 6] = [
        TargetPane::MyPrs,
        TargetPane::Reviews,
        TargetPane::Tickets,
        TargetPane::Recent,
        TargetPane::Settings,
        TargetPane::Chat,
    ];

    pub fn pane(self) -> Pane {
        match self {
            TargetPane::MyPrs => Pane::List,
            TargetPane::Reviews => Pane::Reviews,
            TargetPane::Tickets => Pane::Tickets,
            TargetPane::Recent => Pane::Recent,
            TargetPane::Settings => Pane::Settings,
            TargetPane::Chat => Pane::Chat,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            TargetPane::MyPrs => "My PRs",
            TargetPane::Reviews => "PR reviews",
            TargetPane::Tickets => "My tickets",
            TargetPane::Recent => "Recent",
            TargetPane::Settings => "Settings",
            TargetPane::Chat => "Chat",
        }
    }

    pub fn has_button_that_reads(self, route: &str) -> bool {
        self == TargetPane::Recent && route == "recent"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Good,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub turn: Turn,
    pub outcome: Outcome,
}

impl Answer {
    pub const NEXT: Answer = Answer {
        turn: Turn::Oldest,
        outcome: Outcome::Good,
    };
    pub const NEWEST_FAILS: Answer = Answer {
        turn: Turn::Newest,
        outcome: Outcome::Error,
    };

    pub fn words(self) -> &'static str {
        match (self.turn, self.outcome) {
            (Turn::Oldest, Outcome::Good) => "ok",
            (Turn::Newest, Outcome::Good) => "newest first, ok",
            (Turn::Oldest, Outcome::Error) => "error",
            (Turn::Newest, Outcome::Error) => "newest first, error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Tab(TargetPane),
    Fold(usize),
    Press(usize),
    DoublePress(usize),
    Dialog(usize),
    Answer(Answer),
}

pub fn row_strategy() -> BoxedStrategy<Vec<Step>> {
    let pane = prop::sample::select(TargetPane::ALL.to_vec());
    let answer = (
        prop::sample::select(vec![Turn::Oldest, Turn::Newest]),
        prop::sample::select(vec![Outcome::Good, Outcome::Error]),
    )
        .prop_map(|(turn, outcome)| Answer { turn, outcome });
    let step = prop_oneof![
        2 => pane.prop_map(Step::Tab),
        2 => (0usize..16).prop_map(Step::Fold),
        4 => (0usize..24).prop_map(Step::Press),
        2 => (0usize..24).prop_map(Step::DoublePress),
        1 => (0usize..12).prop_map(Step::Dialog),
        3 => answer.prop_map(Step::Answer),
    ];
    prop::collection::vec(step, 1..=15).boxed()
}
