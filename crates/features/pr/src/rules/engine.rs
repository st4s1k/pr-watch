use crate::picture::{Picture, Thread};
use crate::pr::Pr;

pub struct MergedCandidate {
    pub key: String,
    pub state: Option<Pr>,
    pub since: Option<i64>,
    pub has_merged_gone: bool,
    pub has_branch_deleted: bool,
}

pub struct EngineRule;

impl EngineRule {
    pub fn on_merged_list(candidate: &MergedCandidate, now: i64, keep: i64) -> bool {
        candidate.state == Some(Pr::Merged)
            && now - candidate.since.unwrap_or(0) <= keep
            && !candidate.has_merged_gone
            && !candidate.has_branch_deleted
    }

    pub fn needs_branch_read(picture: &Picture) -> bool {
        picture.branch_state.branch_there && !picture.branch_state.fork
    }

    pub fn mute_settled(
        pictures: &mut [Picture],
        mut said_for: impl FnMut(&str, &str) -> Option<String>,
    ) {
        for picture in pictures {
            let key = picture.key.clone();
            let mut settled = |id: &str| {
                said_for(&key, id).is_some_and(|word| word.starts_with(Thread::UNCHANGED))
            };
            let (muted, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut picture.threads)
                .into_iter()
                .partition(|thread| thread.flags.approved && settled(&thread.id));
            picture.threads = kept;
            let counted =
                u32::try_from(muted.iter().filter(|thread| !thread.answered).count()).unwrap_or(0);
            picture.teammate_comments = picture.teammate_comments.saturating_sub(counted);
        }
    }
}

#[cfg(test)]
#[path = "tests/engine.rs"]
mod tests;
