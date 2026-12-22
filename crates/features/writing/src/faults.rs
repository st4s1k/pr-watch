use crate::check::LIMIT;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Faults {
    pub text: bool,
    pub shape: bool,
}

impl Faults {
    pub fn any(self) -> bool {
        self.text || self.shape
    }

    pub(crate) fn and(self, other: Self) -> Self {
        Self {
            text: self.text || other.text,
            shape: self.shape || other.shape,
        }
    }

    pub(crate) fn closing_line(self) -> Option<String> {
        let text =
            format!("a sentence is over {LIMIT} words or a line has an AI tell or a pronoun");
        let shape = "a skill file breaks a shape rule";
        let broken = match (self.text, self.shape) {
            (false, false) => return None,
            (true, false) => text,
            (false, true) => shape.into(),
            (true, true) => format!("{text}, and {shape}"),
        };
        Some(format!("{broken}: fix the lines listed"))
    }
}
