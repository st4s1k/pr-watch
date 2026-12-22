use prw_core::config::Settings;
use prw_core::rulescope::RuleScope;
use prw_types::reponame::RepoName;
use std::collections::BTreeSet;

struct Switches {
    reviewed: BTreeSet<RepoName>,
    rules: BTreeSet<RuleScope>,
    private_review: bool,
    auto_rebase: bool,
}

impl Switches {
    fn of(settings: &Settings) -> Switches {
        Switches {
            reviewed: settings.auto_reviewed(),
            rules: settings.rules_that_start(),
            private_review: settings.auto_review() && settings.private_review(),
            auto_rebase: settings.auto_rebase(),
        }
    }

    fn turned_on_since(&self, before: &Switches) -> Vec<String> {
        let repos = self.reviewed.difference(&before.reviewed);
        let rules = self.rules.difference(&before.rules);
        let joined: Vec<String> = repos
            .map(RepoName::to_string)
            .chain(rules.map(|scope| scope.words(&scope.repo)))
            .collect();
        let mut said = Vec::new();
        if !joined.is_empty() {
            said.push(format!("Automatic review on for {}", joined.join(", ")));
        } else if self.private_review && !before.private_review {
            said.push("Private review on".into());
        }
        if self.auto_rebase && !before.auto_rebase {
            said.push("Auto-rebase on".into());
        }
        said
    }
}

#[derive(Default)]
pub(crate) struct LastSwitches(Option<Switches>);

impl LastSwitches {
    pub(crate) fn look(&mut self, settings: &Settings) -> Vec<String> {
        let now = Switches::of(settings);
        let said = self
            .0
            .as_ref()
            .map_or_else(Vec::new, |before| now.turned_on_since(before));
        self.0 = Some(now);
        said
    }
}

#[cfg(test)]
#[path = "tests/reviewing.rs"]
mod tests;
