use prw_core::githost::CheckRun;

use super::fields::Fields;

pub(super) struct RunList;

impl RunList {
    pub(super) fn read(text: &str) -> Result<Vec<CheckRun>, serde_json::Error> {
        Ok(Fields::list(text)?
            .iter()
            .map(|one| Self::run(&Fields(one)))
            .collect())
    }

    fn run(one: &Fields<'_>) -> CheckRun {
        CheckRun {
            name: one.some_text("name"),
            url: one.some_text("url"),
            status: one.text("status"),
            conclusion: one.text("conclusion"),
            sha: one.text("sha"),
            started: one.text("started"),
            completed: one.text("completed"),
        }
    }
}

#[cfg(test)]
#[path = "tests/runlist.rs"]
mod tests;
