use prw_pr::picture::Picture;

pub struct Standing<'a>(pub &'a Picture);

impl Standing<'_> {
    pub fn lines(&self) -> String {
        format!(
            "mergeable: {}\nbase PR: {}\n",
            self.mergeable(),
            self.base()
        )
    }

    fn mergeable(&self) -> String {
        let state = &self.0.merge_state;
        if state.is_empty() || state == "UNKNOWN" {
            "unknown".into()
        } else if state == "DIRTY" {
            "conflicts with its base".into()
        } else {
            state.to_lowercase()
        }
    }

    fn base(&self) -> String {
        let pic = self.0;
        if pic.main.is_empty() {
            "unknown".into()
        } else if pic.base == pic.main {
            format!("none, it is into {}", pic.main)
        } else if pic.base_pr.get() > 0 {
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
