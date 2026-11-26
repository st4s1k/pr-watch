use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Reviewing(Option<BTreeSet<String>>);

impl Reviewing {
    pub(crate) fn look(&mut self, now: BTreeSet<String>) -> Vec<String> {
        let before = self.0.replace(now.clone());
        before.map_or_else(Vec::new, |before| {
            now.difference(&before).cloned().collect()
        })
    }
}

#[cfg(test)]
#[path = "tests/reviewing.rs"]
mod tests;
