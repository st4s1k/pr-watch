use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::errors::Summary;
use crate::look::Look;
use crate::myprs::MyPrs;
use crate::panel::PanelAnswer;
use crate::queue::QueueAnswer;
use crate::recent::Doer;
use crate::reviews::Reviews;
use crate::updateline::UpdateLine;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorNotice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    pub notice: Option<String>,
    pub at: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub severity: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ErrorsSlice {
    pub errors: Summary,
    #[serde(deserialize_with = "NullDefault::read")]
    pub notices: Vec<ErrorNotice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimelineEntry {
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<Doer>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slices {
    pub timeline: Option<Vec<TimelineEntry>>,
    pub my_prs: Option<MyPrs>,
    pub reviews: Option<Reviews>,
    pub queue: Option<QueueAnswer>,
    pub panel: Option<PanelAnswer>,
    pub errors: Option<ErrorsSlice>,
    pub ui: Option<Look>,
    pub merged_source: Option<Value>,
    pub mine_keys: Option<Vec<String>>,
    pub update_line: Option<UpdateLine>,
}

impl Slices {
    #[must_use]
    pub fn merged(&self, next: &Slices) -> Slices {
        Slices {
            timeline: next.timeline.clone().or_else(|| self.timeline.clone()),
            my_prs: next.my_prs.clone().or_else(|| self.my_prs.clone()),
            reviews: next.reviews.clone().or_else(|| self.reviews.clone()),
            queue: next.queue.clone().or_else(|| self.queue.clone()),
            panel: next.panel.clone().or_else(|| self.panel.clone()),
            errors: next.errors.clone().or_else(|| self.errors.clone()),
            ui: next.ui.clone().or_else(|| self.ui.clone()),
            merged_source: next
                .merged_source
                .clone()
                .or_else(|| self.merged_source.clone()),
            mine_keys: next.mine_keys.clone().or_else(|| self.mine_keys.clone()),
            update_line: next
                .update_line
                .clone()
                .or_else(|| self.update_line.clone()),
        }
    }
}
