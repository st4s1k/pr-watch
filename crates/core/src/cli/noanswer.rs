use prw_types::clock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAnswer {
    pub since: i64,
    pub why: String,
}

impl NoAnswer {
    pub fn since_time(&self) -> String {
        clock::local_time(self.since)
    }

    pub fn words(&self) -> String {
        format!("no answer since {}", self.since_time())
    }

    pub fn words_with_why(&self) -> String {
        format!("{}: {}", self.words(), self.why)
    }
}
