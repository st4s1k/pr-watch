use prw_types::settings::Repo;
use serde_json::Value;

pub(crate) struct ReviewLinks {
    repo: Option<Repo>,
    head: String,
}

impl ReviewLinks {
    pub(crate) fn of(host: &str, repo: &str, head: &str) -> Self {
        Self {
            repo: repo.parse().ok().map(|slug| Repo::at(host, slug)),
            head: head.to_string(),
        }
    }

    pub(crate) fn add(&self, row: &mut Value) {
        let file = row["file"].as_str().unwrap_or("");
        let line = row["line"]
            .as_u64()
            .and_then(|line| u32::try_from(line).ok())
            .filter(|line| *line > 0);
        row["link"] = match &self.repo {
            Some(repo) if !file.is_empty() && !self.head.is_empty() => {
                Value::String(repo.blob_url(&self.head, file, line))
            }
            _ => Value::Null,
        };
    }
}

#[cfg(test)]
#[path = "tests/reviewlinks.rs"]
mod tests;
