use prw_sessions::record::Record;

#[derive(Default)]
pub struct Card {
    pub keys: Vec<String>,
    pub prs: Vec<String>,
    pub ids: Vec<String>,
}

impl Card {
    pub(crate) fn holds(&self, record: &Record) -> bool {
        self.ids.iter().any(|id| id == record.id.as_str())
            || (!record.key.is_empty() && self.keys.contains(&record.key.to_string()))
            || (!record.pr.is_empty() && self.prs.contains(&record.pr))
    }
}
