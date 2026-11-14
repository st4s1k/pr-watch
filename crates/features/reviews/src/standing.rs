//! Two lines `start-pass` and `self-start` print of the PR's picture, read at the last check (no GitHub call): whether
//! GitHub can merge it, and what became of its base PR.
use prw_pr::picture::Picture;

/// A PR's standing as its picture shows it.
pub struct Standing<'a>(pub &'a Picture);

impl Standing<'_> {
    /// `mergeable: ...` and `base PR: ...`, each ending in a newline.
    pub fn lines(&self) -> String {
        format!(
            "mergeable: {}\nbase PR: {}\n",
            self.mergeable(),
            self.base()
        )
    }

    fn mergeable(&self) -> String {
        let pic = self.0;
        if pic.conflicts {
            "conflicts with its base".into()
        } else if pic.merge_state.is_empty() {
            "unknown".into()
        } else {
            pic.merge_state.to_lowercase()
        }
    }

    fn base(&self) -> String {
        let pic = self.0;
        if pic.main.is_empty() {
            "unknown".into()
        } else if pic.base == pic.main {
            format!("none, it is into {}", pic.main)
        } else if pic.base_pr > 0 {
            format!("#{} is still open", pic.base_pr)
        } else if pic.mine {
            format!("no open PR has branch {}: it merged or closed", pic.base)
        } else {
            format!("unknown, the base is {}", pic.base)
        }
    }
}

#[cfg(test)]
#[path = "tests/standing.rs"]
mod tests;
