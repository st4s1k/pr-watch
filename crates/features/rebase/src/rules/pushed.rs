use prw_pr::engine::REBASED_SAME;
use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};

pub struct PushedSnap {
    pub key: String,
    pub before_same: Option<String>,
    pub new_head: String,
    pub same: Option<bool>,
}

pub struct PushedRule;

impl PushedRule {
    pub fn same_as_before_decision(read: &ReadAt<PushedSnap>) -> Decision<()> {
        let snap = &read.value;
        if snap.same != Some(true) {
            return Decision::default();
        }
        let old = read.head_str();
        let heads = [snap.before_same.as_deref().unwrap_or_default(), old].join(" ");
        Decision {
            changes: vec![Change::NoteText {
                kind: REBASED_SAME,
                key: format!("{}/{}", snap.key, snap.new_head),
                value: heads.trim().into(),
            }],
            actions: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/pushed.rs"]
mod tests;
