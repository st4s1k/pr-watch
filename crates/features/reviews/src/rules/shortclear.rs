use prw_store::decision::{Change, Decision};

pub const HIDE_REFUSED_SEEN: &str = "hide-refused-seen";

pub struct KeptComment<'a> {
    pub id: &'a str,
    pub marker: &'a str,
}

pub struct ShortClearRule;

impl ShortClearRule {
    pub fn should_clear(merged: bool, closed: bool, gone: bool) -> bool {
        merged || closed || gone
    }

    pub fn collect_ids(
        kept_id: Option<&str>,
        kept_comments: &[KeptComment<'_>],
        marker: &str,
    ) -> Vec<String> {
        let mut ids: Vec<String> = kept_id.into_iter().map(String::from).collect();
        for comment in kept_comments {
            if comment.marker == marker && !ids.iter().any(|id| id == comment.id) {
                ids.push(comment.id.to_string());
            }
        }
        ids
    }

    pub fn decide_clear_note(
        comment_kind: &'static str,
        at: &str,
        kept_some: bool,
        all_down: bool,
    ) -> Decision<()> {
        if all_down && kept_some {
            Decision {
                changes: vec![Change::Clear {
                    kind: comment_kind,
                    key: at.into(),
                }],
                actions: Vec::new(),
            }
        } else {
            Decision::default()
        }
    }

    pub fn decide_hide_refused_report(
        pr: &str,
        first_why: Option<&str>,
        picture_at: i64,
        seen_at: Option<&str>,
    ) -> Option<(Decision<()>, String)> {
        let why = first_why?;
        let at = picture_at.to_string();
        if seen_at == Some(at.as_str()) {
            return None;
        }
        Some((
            Decision {
                changes: vec![Change::NoteText {
                    kind: HIDE_REFUSED_SEEN,
                    key: pr.into(),
                    value: at,
                }],
                actions: Vec::new(),
            },
            why.into(),
        ))
    }
}

#[cfg(test)]
#[path = "tests/shortclear.rs"]
mod tests;
