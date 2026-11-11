//! What the reader gives the board, as small plain types: a colour in the reader's words, and a step of a subtask or
//! of planning with its state. The reader is the source of truth.

/// A colour in the reader's words; the drawing turns it into a theme key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Green,
    Blue,
    Amber,
    Red,
    Dim,
}

impl Tone {
    /// The group a subtask of this tone sits in.
    pub fn group(self) -> &'static str {
        match self {
            Tone::Red => "needs you",
            Tone::Blue => "running",
            Tone::Green => "approved",
            Tone::Amber | Tone::Dim => "waiting",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Tone::Green => "green",
            Tone::Blue => "blue",
            Tone::Amber => "amber",
            Tone::Red => "red",
            Tone::Dim => "dim",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Now,
    Failed,
    Todo,
}

impl StepState {
    pub fn word(self) -> &'static str {
        match self {
            StepState::Done => "done",
            StepState::Now => "now",
            StepState::Failed => "failed",
            StepState::Todo => "todo",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: String,
    pub state: StepState,
    pub fact: String,
}
