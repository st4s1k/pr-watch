//! What a page sends: the fields of a form or a query, in the order they came.
use std::ops::Deref;

use serde::Deserialize;

/// The (name, text) pairs a page sent. Read-only through `Deref`; a new one comes from `collect` or `From`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(transparent)]
pub(crate) struct Form(Vec<(String, String)>);

impl Form {
    /// The last text sent under `name`, trimmed; empty when none was.
    pub(crate) fn one(&self, name: &str) -> &str {
        self.iter()
            .rev()
            .find(|(key, _)| key == name)
            .map_or("", |(_, text)| text.trim())
    }

    /// The last text sent for each key: a switch sends its off value first, then its on value when ticked.
    pub(crate) fn last_each(self) -> Form {
        let mut kept: Vec<(String, String)> = Vec::new();
        for (key, text) in self {
            kept.retain(|(name, _)| *name != key);
            kept.push((key, text));
        }
        kept.into()
    }

    /// The first text sent under `name` that is not empty.
    pub(crate) fn first(&self, name: &str) -> Option<&str> {
        self.iter()
            .find(|(key, value)| key == name && !value.is_empty())
            .map(|(_, value)| value.as_str())
    }

    /// Each different text sent under `name`, not empty, in order.
    pub(crate) fn all(&self, name: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for (key, value) in self.iter() {
            if key == name && !value.is_empty() && !found.contains(value) {
                found.push(value.clone());
            }
        }
        found
    }
}

impl Deref for Form {
    type Target = [(String, String)];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<(String, String)>> for Form {
    fn from(pairs: Vec<(String, String)>) -> Self {
        Self(pairs)
    }
}

impl FromIterator<(String, String)> for Form {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(pairs: I) -> Self {
        Self(pairs.into_iter().collect())
    }
}

impl IntoIterator for Form {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<(String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Extend<(String, String)> for Form {
    fn extend<I: IntoIterator<Item = (String, String)>>(&mut self, pairs: I) {
        self.0.extend(pairs);
    }
}
