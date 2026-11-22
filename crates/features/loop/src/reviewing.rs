//! Which repos Automatic review takes, between two looks: a repo that joins the set is one you turned it on for, and
//! its open PRs are queued by the check that follows.
use std::collections::BTreeSet;

/// The set the last look saw; none before the first look.
#[derive(Default)]
pub(crate) struct Reviewing(Option<BTreeSet<String>>);

impl Reviewing {
    /// The repos in `now` that the last look lacked. The first look gives none: it is the loop's start, not a switch.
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
