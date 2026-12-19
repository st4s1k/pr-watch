pub struct OwnDoneRow<'a> {
    pub key: &'a str,
    pub mine: bool,
    pub not_yours: bool,
    pub has_open_pr: bool,
    pub is_own_task: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum OwnDoneNote {
    Clear,
    KeepAndLog(String),
    Unchanged,
}

pub struct OwnDonePlan;

impl OwnDonePlan {
    pub fn ended(rows: &[OwnDoneRow<'_>]) -> Vec<String> {
        rows.iter()
            .filter(|row| row.mine && row.not_yours && row.has_open_pr && row.is_own_task)
            .map(|row| row.key.to_string())
            .collect()
    }

    pub fn on_outcome(key: &str, ok: bool, err: &str, prev_refused: Option<&str>) -> OwnDoneNote {
        if ok {
            OwnDoneNote::Clear
        } else if prev_refused != Some(err) {
            OwnDoneNote::KeepAndLog(format!("{key}: stays your own task: {err}"))
        } else {
            OwnDoneNote::Unchanged
        }
    }
}

#[cfg(test)]
#[path = "tests/owndone.rs"]
mod tests;
