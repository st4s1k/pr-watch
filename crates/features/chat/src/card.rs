use prw_sessions::SessionKey;

#[derive(Default)]
pub struct Card {
    pub keys: Vec<String>,
    pub prs: Vec<String>,
    pub ids: Vec<String>,
}

impl Card {
    pub(crate) fn holds(&self, id: &str, key: Option<&SessionKey>, pr: &str) -> bool {
        self.ids.iter().any(|own| own == id)
            || key.is_some_and(|key| !key.is_empty() && self.keys.contains(&key.to_string()))
            || (!pr.is_empty() && self.prs.iter().any(|own| own == pr))
    }
}
