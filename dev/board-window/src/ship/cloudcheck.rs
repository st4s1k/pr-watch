#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudTip {
    pub parents: String,
    pub message: String,
}

pub struct CloudCheck;

impl CloudCheck {
    pub const CHECKED: &'static str = "CHECKED";

    pub fn trusts(tips: &[CloudTip], sha: &str, tree: &str) -> bool {
        let checked = format!("{} {tree}", Self::CHECKED);
        tips.iter().any(|tip| {
            let mut lines = tip
                .message
                .lines()
                .rev()
                .filter(|line| !line.trim().is_empty());
            tip.parents.split_whitespace().next() == Some(sha)
                && lines.next().is_some_and(|line| line.trim() == "READY")
                && lines.any(|line| line == checked)
        })
    }
}
