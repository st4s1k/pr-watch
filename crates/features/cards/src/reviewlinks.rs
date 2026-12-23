use prw_types::settings::Repo;
#[cfg(test)]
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

    pub(crate) fn url_for(&self, file: Option<&str>, line: Option<u32>) -> Option<String> {
        let file = file.filter(|file| !file.is_empty())?;
        let line = line.filter(|line| *line > 0);
        self.repo
            .as_ref()
            .filter(|_| !self.head.is_empty())
            .map(|repo| repo.blob_url(&self.head, file, line))
    }

    #[cfg(test)]
    pub(crate) fn add(&self, row: &mut Value) {
        let file = row["file"].as_str();
        let line = row["line"]
            .as_u64()
            .and_then(|line| u32::try_from(line).ok());
        row["link"] = match self.url_for(file, line) {
            Some(url) => Value::String(url),
            None => Value::Null,
        };
    }
}

#[cfg(test)]
#[path = "tests/reviewlinks.rs"]
mod tests;
