use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Banner {
    pub title: String,
    pub message: String,
    pub subtitle: String,
    pub card: String,
    pub url: String,
    pub group: String,
}

impl Banner {
    pub fn parse(json: &str) -> Result<Banner, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn target(&self) -> Option<String> {
        if !self.card.is_empty() {
            Some(format!("card:{}", self.card))
        } else if !self.url.is_empty() {
            Some(format!("url:{}", self.url))
        } else {
            None
        }
    }
}
