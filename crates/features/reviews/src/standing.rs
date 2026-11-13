//! Two lines `start-pass` and `self-start` print of the PR's picture, read at the last check (no GitHub call): whether
//! GitHub can merge it, and what became of its base PR.
use prw_pr::picture::Picture;

/// `mergeable: ...` and `base PR: ...`, each ending in a newline.
pub fn lines(pic: &Picture) -> String {
    format!("mergeable: {}\nbase PR: {}\n", mergeable(pic), base(pic))
}

fn mergeable(pic: &Picture) -> String {
    if pic.conflicts {
        "conflicts with its base".into()
    } else if pic.merge_state.is_empty() {
        "unknown".into()
    } else {
        pic.merge_state.to_lowercase()
    }
}

fn base(pic: &Picture) -> String {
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

#[cfg(test)]
#[path = "tests/standing.rs"]
mod tests;
