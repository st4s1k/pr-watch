use prw_answers::merged::MergedSource;
use prw_answers::slices::TimelineEntry;
use prw_types::clock;
use serde_json::{json, Value};

use crate::mergedjson::MergedJson;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::status::Shown;
use crate::teammate::RepoState;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageState {
    pub header: PageHeader,
    pub repos: Vec<RepoState>,
    pub my_prs: Vec<OwnCard>,
    pub title: String,
    pub now: i64,
    pub auto_fix: bool,
    pub auto_push: bool,
    pub mine_review: bool,
    pub merged: MergedSource,
    pub timeline: Vec<TimelineEntry>,
    pub update: Option<Value>,
}

impl PageState {
    pub fn json(&self) -> Value {
        let title = if self.title.is_empty() {
            "PR Watch"
        } else {
            &self.title
        };
        let mut whole = json!({
            "title": title,
            "now": clock::stamp(self.now),
            "myPrs": self.my_prs.iter().map(Shown::own_json).collect::<Vec<_>>(),
            "limits": {
                "lockSlow": clock::LOCK_SLOW,
                "lockStuck": clock::LOCK_STUCK,
                "ageOld": clock::AGE_OLD,
            },
            "autoFix": {"on": self.auto_fix},
            "autoPush": {"on": self.auto_push},
            "mineReview": {"on": self.mine_review},
        });
        if let Some(update) = &self.update {
            whole["update"] = update.clone();
        }
        self.header.write_into(&mut whole);
        whole["repos"] = json!(self.repos.iter().map(RepoState::json).collect::<Vec<_>>());
        whole["merged"] = MergedJson(&self.merged).json();
        whole["timeline"] = serde_json::to_value(&self.timeline).unwrap_or_else(|_| json!([]));
        whole
    }
}

#[cfg(test)]
#[path = "tests/pagestate.rs"]
mod tests;
