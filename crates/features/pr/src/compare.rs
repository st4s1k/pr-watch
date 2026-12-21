use prw_core::githost::Compared;
use prw_types::CommitSha;
use serde::{Deserialize, Serialize};

use crate::picture::Picture;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct KeptCompare {
    pub tip: CommitSha,
    pub head: CommitSha,
    pub behind: u32,
    pub base: CommitSha,
}

impl KeptCompare {
    pub fn read(tip: &CommitSha, head: &CommitSha, found: &Compared) -> KeptCompare {
        KeptCompare {
            tip: tip.clone(),
            head: head.clone(),
            behind: found.behind,
            base: found.base.clone(),
        }
    }

    pub fn answers(&self, tip: &CommitSha, head: Option<&CommitSha>) -> bool {
        self.tip.is_full() && self.head.is_full() && self.tip == *tip && self.of_head(head)
    }

    pub fn of_head(&self, head: Option<&CommitSha>) -> bool {
        Some(&self.head) == head
    }

    pub fn put_on(&self, picture: &mut Picture) {
        picture.behind_by = self.behind;
        picture.forked = Some(self.base.short());
        picture.compared = Some(self.clone());
    }
}
