use std::collections::BTreeMap;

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
use crate::updates::UpdateStatus;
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
pub struct ProgressStep {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgressDid {
    #[serde(deserialize_with = "NullDefault::read")]
    pub step: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReviewProgress {
    #[serde(deserialize_with = "NullDefault::read")]
    pub step: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub of: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub detail: String,
    pub waiting: Option<String>,
    pub actions: Option<usize>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<ProgressStep>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub did: Vec<ProgressDid>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub changed_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionCardSlice {
    pub lock: Option<ReviewProgress>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionSlice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub running: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cards: BTreeMap<String, SessionCardSlice>,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FixSwitches {
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_fix: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_push: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_merge: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReviewSwitches {
    #[serde(deserialize_with = "NullDefault::read")]
    pub mine_review: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_review: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub auto_rebase: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WatcherSlice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub off: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub paused: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub checking: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StatusSlice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub configured: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub loading: bool,
    pub config_problem: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    pub update: UpdateStatus,
    #[serde(deserialize_with = "NullDefault::read")]
    pub both_providers: bool,
    pub fixes: FixSwitches,
    pub reviews: ReviewSwitches,
    pub watcher: WatcherSlice,
    #[serde(deserialize_with = "NullDefault::read")]
    pub open_prs: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub my_prs_count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub merged_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slices {
    pub status: Option<StatusSlice>,
    pub timeline: Option<Vec<TimelineEntry>>,
    pub my_prs: Option<MyPrs>,
    pub reviews: Option<Reviews>,
    pub queue: Option<QueueAnswer>,
    pub panel: Option<PanelAnswer>,
    pub errors: Option<ErrorsSlice>,
    pub session: Option<SessionSlice>,
    pub ui: Option<Look>,
    pub merged_source: Option<Value>,
    pub mine_keys: Option<Vec<String>>,
    pub update_line: Option<UpdateLine>,
}

impl Slices {
    #[must_use]
    pub fn merged(&self, next: &Slices) -> Slices {
        Slices {
            status: next.status.clone().or_else(|| self.status.clone()),
            timeline: next.timeline.clone().or_else(|| self.timeline.clone()),
            my_prs: next.my_prs.clone().or_else(|| self.my_prs.clone()),
            reviews: next.reviews.clone().or_else(|| self.reviews.clone()),
            queue: next.queue.clone().or_else(|| self.queue.clone()),
            panel: next.panel.clone().or_else(|| self.panel.clone()),
            errors: next.errors.clone().or_else(|| self.errors.clone()),
            session: next.session.clone().or_else(|| self.session.clone()),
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
