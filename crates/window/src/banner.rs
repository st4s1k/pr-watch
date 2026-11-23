// One notification as `prw` sends it to the app (`PR Watch window notify <json>`): what it says, and what a click on it opens. The
// click's target is kept in the notification itself as one text, `card:api/209` or `url:https://…`, which the running app reads back
// as `Heard`. The system's own part (asking, posting, hearing the click) is `notifier.rs`.
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Banner {
    pub title: String,
    pub message: String,
    pub subtitle: String,
    /// The PR's card a click opens (`api/209`).
    pub card: String,
    /// A link a click opens, when there is no card.
    pub url: String,
    /// A notification of the same group replaces the older one.
    pub group: String,
}

impl Banner {
    pub fn parse(json: &str) -> Result<Banner, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// What a click on it opens: the card, else the link, else nothing in particular.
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
