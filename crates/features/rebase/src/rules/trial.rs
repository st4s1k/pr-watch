use prw_pr::engine::REBASED_SAME;
use prw_pr::missing::Missing;
use prw_pr::picture::Picture;
use prw_pr::rangediff::Span;
use prw_store::decision::{Change, Decision};
use prw_types::CommitSha;

pub const REBASED_CHANGED: &str = "rebased-changed";

pub struct TrialLookVerdict {
    pub behind: bool,
    pub conflicts: bool,
    pub tip: Option<CommitSha>,
    pub behind_by: u32,
    pub forked: Option<CommitSha>,
}

pub struct ApprovedCompareSnap {
    pub head_str: String,
    pub same_heads: String,
    pub changed_heads: String,
    pub candidate_heads: Vec<String>,
}

pub struct CloneChecks {
    pub clone_exists: bool,
    pub has_main_sha: bool,
    pub all_missing_empty: bool,
}

pub struct TrialRule;

impl TrialRule {
    pub fn clone_has_all(checks: &CloneChecks, heads_known: bool) -> bool {
        checks.clone_exists && checks.has_main_sha && heads_known && checks.all_missing_empty
    }

    pub fn fill_picture(
        picture: &mut Picture,
        looked: &Result<Option<TrialLookVerdict>, String>,
        stopped_at_rest: bool,
    ) {
        let level = picture
            .compared
            .as_ref()
            .is_some_and(|compared| compared.is_level_with(picture.tip.as_ref()));
        picture.merge_facts.not_compared = looked.is_err() && !level;
        if let Ok(Some(verdict)) = looked {
            picture.main_diff.behind_main = verdict.behind;
            picture.main_diff.conflicts = verdict.conflicts;
            if picture.tip.is_none() {
                if let (Some(tip), Some(forked)) = (&verdict.tip, &verdict.forked) {
                    picture.tip = Some(tip.clone());
                    picture.behind_by = verdict.behind_by;
                    picture.forked = Some(forked.clone());
                }
            }
        }
        if stopped_at_rest {
            picture.main_diff.conflicts = true;
        }
    }

    pub fn has_leftovers_block(stopped: bool, has_session: bool, has_leftovers: bool) -> bool {
        !stopped && !has_session && has_leftovers
    }

    pub fn stopped_at(exists: bool, rebasing_from: Option<&str>, head: &str) -> bool {
        exists && rebasing_from == Some(head)
    }
}

pub struct SpanPair<'a> {
    pub before: Span<'a>,
    pub now: Span<'a>,
}

pub struct ApprovedRule;

impl ApprovedRule {
    pub fn should_compare(picture: &Picture) -> bool {
        picture.mine
            && !(picture.merged || picture.closed)
            && picture.into_main()
            && picture.merge_facts.review_decision == "APPROVED"
    }

    pub fn approval_heads(picture: &Picture) -> Vec<String> {
        Missing::approvals(picture)
            .into_iter()
            .filter_map(|review| review.head.as_ref().map(ToString::to_string))
            .collect()
    }

    pub fn has_head(list: &str, head: &str) -> bool {
        list.split_whitespace().any(|one| one == head)
    }

    pub fn next_unchecked(snap: &ApprovedCompareSnap) -> Vec<&str> {
        if snap
            .candidate_heads
            .iter()
            .any(|head| head == &snap.head_str || Self::has_head(&snap.same_heads, head))
        {
            return Vec::new();
        }
        snap.candidate_heads
            .iter()
            .filter(|head| !Self::has_head(&snap.changed_heads, head))
            .map(String::as_str)
            .collect()
    }

    pub fn decide_approved_note(
        key: &str,
        head: &str,
        same_heads: &str,
        changed_heads: &str,
        results: &[(String, Option<bool>)],
    ) -> Decision<()> {
        let place = format!("{key}/{head}");
        let mut kept = changed_heads.to_string();
        for (old, outcome) in results {
            match outcome {
                Some(true) => {
                    if Self::has_head(same_heads, old) {
                        return Decision::default();
                    }
                    return Decision {
                        changes: vec![Change::NoteText {
                            kind: REBASED_SAME,
                            key: place,
                            value: format!("{same_heads} {old}").trim().to_string(),
                        }],
                        actions: Vec::new(),
                    };
                }
                Some(false) if !Self::has_head(&kept, old) => {
                    kept = format!("{kept} {old}").trim().to_string();
                }
                Some(false) | None => {}
            }
        }
        if kept == changed_heads {
            return Decision::default();
        }
        Decision {
            changes: vec![Change::NoteText {
                kind: REBASED_CHANGED,
                key: place,
                value: kept,
            }],
            actions: Vec::new(),
        }
    }

    pub fn span_pair<'a>(
        old_base: &'a str,
        old_head: &'a str,
        new_base: &'a str,
        new_head: &'a str,
    ) -> SpanPair<'a> {
        SpanPair {
            before: Span {
                base: old_base,
                head: old_head,
            },
            now: Span {
                base: new_base,
                head: new_head,
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/trial.rs"]
mod tests;
