use crate::EnvironmentError;
use regex::Regex;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub name: String,
    pub repo: String,
    pub file: String,
    pub pattern: String,
}

impl Environment {
    pub fn of(value: &Value) -> Option<Environment> {
        let text = |key: &str| value[key].as_str().map(|text| text.trim().to_string());
        Some(Environment {
            name: text("name")?,
            repo: text("repo")?,
            file: text("file")?,
            pattern: value["pattern"].as_str()?.to_string(),
        })
    }

    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "repo": self.repo,
            "file": self.file,
            "pattern": self.pattern,
        })
    }

    pub fn of_line(line: &str) -> Result<Environment, EnvironmentError> {
        let parts: Vec<&str> = line.splitn(4, '|').map(str::trim).collect();
        let [name, repo, file, pattern] = parts[..] else {
            return Err(EnvironmentError::BadLine);
        };
        let found = Environment {
            name: name.into(),
            repo: repo.into(),
            file: file.into(),
            pattern: pattern.into(),
        };
        match found.problem() {
            Some(problem) => Err(problem),
            None => Ok(found),
        }
    }

    pub fn line(&self) -> String {
        format!(
            "{} | {} | {} | {}",
            self.name, self.repo, self.file, self.pattern
        )
    }

    pub fn problem(&self) -> Option<EnvironmentError> {
        if self.name.is_empty() {
            return Some(EnvironmentError::EmptyName);
        }
        if !self.repo.contains('/') {
            return Some(EnvironmentError::BadRepo);
        }
        if self.file.is_empty() {
            return Some(EnvironmentError::EmptyFile);
        }
        match Regex::new(&self.pattern) {
            Err(error) => Some(EnvironmentError::BadPattern(error.to_string())),
            Ok(pattern) if pattern.captures_len() != 2 => Some(EnvironmentError::WrongCaptures),
            Ok(_) => None,
        }
    }

    pub fn revision(&self, text: &str) -> Option<String> {
        let pattern = Regex::new(&self.pattern).ok()?;
        let found = pattern.captures(text)?.get(1)?.as_str();
        Some(found.to_string()).filter(|found| !found.is_empty())
    }
}

#[cfg(test)]
#[path = "tests/environment.rs"]
mod tests;
