use prw_tickets::LostPress;
use prw_types::TicketKey;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::draft::Draft;
use crate::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Made {
    pub key: TicketKey,
    pub yours: bool,
    pub outdated_title: Option<String>,
    press: Option<LostPress>,
}

impl Made {
    pub fn by(press: LostPress, key: TicketKey, yours: bool, draft: &Value) -> Self {
        Self {
            key,
            yours,
            outdated_title: None,
            press: Some(press),
        }
        .compared_with(draft)
    }

    pub fn noted(draft: &Value) -> Result<Option<Self>, Error> {
        let noted: Option<Self> = Option::deserialize(&draft["created"]).map_err(Error::Created)?;
        Ok(noted.map(|made| made.compared_with(draft)))
    }

    pub fn compared_with(mut self, draft: &Value) -> Self {
        let now = LostPress::of(draft, None);
        let outdated = self.press.as_ref().filter(|one| !one.sent_the_same(&now));
        self.outdated_title = self
            .outdated_title
            .or_else(|| outdated.map(|press| press.text("summary").to_string()));
        self
    }

    pub fn said(&self) -> String {
        let key = &self.key;
        match &self.outdated_title {
            Some(title) => format!(
                "{key} was made by your earlier press, as \"{}\". Your changes since are not in it.",
                Draft::short(title)
            ),
            None => format!("{key} created."),
        }
    }

    pub fn line(&self, link: &str, unlinked: &[String]) -> String {
        let what = match self.outdated_title {
            Some(_) => self.said(),
            None => format!("{} created", self.key),
        };
        let more = if unlinked.is_empty() {
            String::new()
        } else {
            format!(" · not linked: {}", unlinked.join("; "))
        };
        format!("{what} · {link}{more}")
    }

    pub fn told(&self, link: &str) -> String {
        let key = &self.key;
        let created = format!("PR Watch: {key} is created in Jira, {link}. Go on: push and open the PR if that is next. Do not ask for Create again.");
        match &self.outdated_title {
            Some(title) => format!(
                "{created} An earlier press made it, as \"{}\": the changes to the draft since are not in Jira. Make them a change to {key} with `edit {key}`, show the draft, and ask for Update.",
                Draft::short(title)
            ),
            None => created,
        }
    }
}
