use prw_core::githost::Compared;
use prw_types::CommitSha;
use serde::{Deserialize, Serialize};

use crate::picture::Picture;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct KeptCompare {
    pub tip: CommitSha,
    pub head: CommitSha,
    #[serde(default)]
    pub into: String,
    pub behind: u32,
    pub base: CommitSha,
}

impl KeptCompare {
    pub fn read(tip: &CommitSha, head: &CommitSha, into: &str, found: &Compared) -> KeptCompare {
        KeptCompare {
            tip: tip.clone(),
            head: head.clone(),
            into: into.to_string(),
            behind: found.behind,
            base: found.base.clone(),
        }
    }

    pub fn answers(&self, tip: &CommitSha, head: Option<&CommitSha>) -> bool {
        self.tip.is_full() && self.head.is_full() && self.tip == *tip && Some(&self.head) == head
    }

    pub fn is_about(&self, picture: &Picture) -> bool {
        Some(&self.head) == picture.head.as_ref() && self.into == picture.base
    }

    pub fn is_level_with(&self, tip: Option<&CommitSha>) -> bool {
        self.behind == 0 && tip.is_some_and(|tip| tip.short() == self.tip.short())
    }

    pub fn put_on(&self, picture: &mut Picture) {
        picture.behind_by = self.behind;
        picture.forked = Some(self.base.short());
        picture.compared = Some(KeptCompare {
            into: picture.base.clone(),
            ..self.clone()
        });
    }
}
