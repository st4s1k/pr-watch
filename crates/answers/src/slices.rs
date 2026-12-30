use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::errors::Summary;
use crate::look::Look;
use crate::merged::MergedSource;
use crate::myprs::MyPrs;
use crate::panel::PanelAnswer;
use crate::queue::QueueAnswer;
use crate::recent::Doer;
use crate::reviews::Reviews;
use crate::slack::MentionsAnswer;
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
    pub merged_source: Option<Arc<MergedSource>>,
    pub mine_keys: Option<Vec<String>>,
    pub update_line: Option<UpdateLine>,
    pub mentions: Option<MentionsAnswer>,
}

impl Slices {
    #[must_use]
    pub fn over(self, before: &Slices) -> Slices {
        Slices {
            timeline: self.timeline.or_else(|| before.timeline.clone()),
            my_prs: self.my_prs.or_else(|| before.my_prs.clone()),
            reviews: self.reviews.or_else(|| before.reviews.clone()),
            queue: self.queue.or_else(|| before.queue.clone()),
            panel: self.panel.or_else(|| before.panel.clone()),
            errors: self.errors.or_else(|| before.errors.clone()),
            ui: self.ui.or_else(|| before.ui.clone()),
            merged_source: self.merged_source.or_else(|| before.merged_source.clone()),
            mine_keys: self.mine_keys.or_else(|| before.mine_keys.clone()),
            update_line: self.update_line.or_else(|| before.update_line.clone()),
            mentions: self.mentions.or_else(|| before.mentions.clone()),
        }
    }
}
