use serde_json::Value;

#[derive(Debug, PartialEq)]
pub(crate) enum Cause {
    Dirty,
    Ahead { count: u64, release: String },
}

impl Cause {
    pub(crate) fn of(info: &Value) -> Vec<Cause> {
        let mut found = Vec::new();
        if info["dirty"]
            .as_array()
            .is_some_and(|list| !list.is_empty())
        {
            found.push(Cause::Dirty);
        }
        let count = info["ahead"].as_u64().unwrap_or(0);
        if count > 0 {
            found.push(Cause::Ahead {
                count,
                release: info["newVersion"].as_str().unwrap_or("the release").into(),
            });
        }
        found
    }

    pub(crate) fn words(&self) -> String {
        match self {
            Cause::Dirty => "Uncommitted changes: commit or stash them first.".into(),
            Cause::Ahead { count: 1, release } => {
                format!("1 local commit is not in {release}: rebase or reset it first.")
            }
            Cause::Ahead { count, release } => {
                format!("{count} local commits are not in {release}: rebase or reset them first.")
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/cause.rs"]
mod tests;
