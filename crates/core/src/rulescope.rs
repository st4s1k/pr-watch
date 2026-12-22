use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuleScope {
    pub repo: String,
    pub author: String,
    pub group: String,
}

impl RuleScope {
    pub fn of(rule: &Value) -> Option<RuleScope> {
        let text = |key: &str| rule[key].as_str().unwrap_or_default().trim().to_string();
        let scope = RuleScope {
            repo: text("repo"),
            author: text("author"),
            group: text("group"),
        };
        let given = [&scope.repo, &scope.author, &scope.group];
        given.iter().any(|name| !name.is_empty()).then_some(scope)
    }

    pub fn who(&self) -> &str {
        if self.group.is_empty() {
            &self.author
        } else {
            &self.group
        }
    }

    pub fn words(&self, repo_name: &str) -> String {
        let repo = if self.repo.is_empty() { "" } else { repo_name };
        [repo, self.who()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
