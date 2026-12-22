pub(crate) struct FirstWords {
    pub(crate) text: String,
    pub(crate) gives: Vec<i64>,
}

impl FirstWords {
    pub(crate) fn giving_nothing(text: String) -> Self {
        Self {
            text,
            gives: Vec::new(),
        }
    }
}
