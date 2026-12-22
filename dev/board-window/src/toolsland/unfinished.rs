#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unfinished {
    Stopped,
    CutOff,
    WrongPlan,
}

impl Unfinished {
    pub fn wrote(self) -> &'static str {
        match self {
            Unfinished::Stopped => "what the build wrote before it was stopped",
            Unfinished::CutOff => "what the build wrote before it was cut off",
            Unfinished::WrongPlan => "what the first try of a wrong plan wrote",
        }
    }
}
