#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Green,
    Blue,
    Amber,
    Red,
    Dim,
}

impl Tone {
    pub fn group(self) -> Group {
        match self {
            Tone::Red => Group::NeedsYou,
            Tone::Blue => Group::Running,
            Tone::Green => Group::Approved,
            Tone::Amber | Tone::Dim => Group::Waiting,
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
pub enum Group {
    NeedsYou,
    Running,
    Waiting,
    Blocked,
    Approved,
    Merged,
    ToDo,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::NeedsYou,
        Group::Running,
        Group::Waiting,
        Group::Blocked,
        Group::Approved,
        Group::Merged,
        Group::ToDo,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Group::NeedsYou => "needs you",
            Group::Running => "running",
            Group::Waiting => "waiting",
            Group::Blocked => "blocked",
            Group::Approved => "approved",
            Group::Merged => "merged",
            Group::ToDo => "to do",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Group::NeedsYou => Tone::Red,
            Group::Running => Tone::Blue,
            Group::Waiting | Group::Blocked => Tone::Amber,
            Group::Approved | Group::Merged => Tone::Green,
            Group::ToDo => Tone::Dim,
        }
    }
}

impl PartialEq<&str> for Group {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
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
