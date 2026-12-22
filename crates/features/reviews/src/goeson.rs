const AFTER_NEXT_END: &str = "next-end";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GoesOn {
    First,
    After(String),
    AfterNextEnd,
}

impl GoesOn {
    pub(crate) fn of_note(note: String) -> Self {
        if note.is_empty() {
            Self::First
        } else if note == AFTER_NEXT_END {
            Self::AfterNextEnd
        } else {
            Self::After(note)
        }
    }

    pub(crate) fn note(&self) -> &str {
        match self {
            Self::First => "",
            Self::After(key) => key,
            Self::AfterNextEnd => AFTER_NEXT_END,
        }
    }
}
