use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Reviewing(Option<BTreeSet<String>>);

impl Reviewing {
    pub(crate) fn look(&mut self, now: BTreeSet<String>) -> Vec<String> {
        let joined = self
            .0
            .as_ref()
            .map_or_else(Vec::new, |before| now.difference(before).cloned().collect());
        self.0 = Some(now);
        joined
    }
}

#[cfg(test)]
#[path = "tests/reviewing.rs"]
mod tests;
