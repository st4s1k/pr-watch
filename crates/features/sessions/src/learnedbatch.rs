use crate::learned::{LearnedOp, LearnedRule, LearnedRules, PendingPromote, REPO_PREFIX};

pub(crate) struct LearnedBatch<'a> {
    pub(crate) repo: &'a str,
    pub(crate) pr_text: &'a str,
    pub(crate) stamp: &'a str,
    pub(crate) after_repo: Vec<LearnedRule>,
    pub(crate) after_all: Vec<LearnedRule>,
    pub(crate) repeat: bool,
    pub(crate) pending_promote: Option<PendingPromote>,
    pub(crate) actions: Vec<String>,
    pub(crate) details: Vec<String>,
}

impl LearnedBatch<'_> {
    pub(crate) fn apply(&mut self, op: &LearnedOp) {
        match op {
            LearnedOp::Add { text } => self.add(text),
            LearnedOp::Merge { ids, text } => self.merge(ids, text),
            LearnedOp::Refine { id, text } => self.refine(id, text),
            LearnedOp::Delete { id, reason } => self.delete(id, reason),
            LearnedOp::Promote { id, text } => self.promote(id, text),
            LearnedOp::Repeat { id, note } => self.repeat(id, note),
        }
    }

    fn add(&mut self, text: &str) {
        let clean = text.trim();
        if clean.is_empty()
            || self
                .after_repo
                .iter()
                .any(|r| r.text.eq_ignore_ascii_case(clean))
        {
            return;
        }
        let id = LearnedRules::next_id(&self.after_repo, REPO_PREFIX);
        self.after_repo.push(LearnedRule {
            id,
            text: clean.to_string(),
            hits: 1,
            added_at: self.stamp.to_string(),
            updated_at: self.stamp.to_string(),
            source_pr: self.pr_text.to_string(),
        });
        self.actions.push(format!("added \"{clean}\""));
        self.details.push(format!("add: {clean}"));
    }

    fn merge(&mut self, ids: &[String], text: &str) {
        let clean = text.trim();
        if ids.is_empty() || clean.is_empty() {
            return;
        }
        let matched: Vec<LearnedRule> = self
            .after_repo
            .iter()
            .filter(|r| ids.iter().any(|id| id == &r.id))
            .cloned()
            .collect();
        if matched.is_empty() {
            return;
        }
        self.after_repo
            .retain(|r| !ids.iter().any(|id| id == &r.id));
        let hits = matched.iter().map(|r| r.hits).sum::<u32>().max(1);
        let added_at = matched
            .iter()
            .map(|r| r.added_at.as_str())
            .min()
            .unwrap_or(self.stamp)
            .to_string();
        let id = LearnedRules::next_id(&self.after_repo, REPO_PREFIX);
        self.after_repo.push(LearnedRule {
            id,
            text: clean.to_string(),
            hits,
            added_at,
            updated_at: self.stamp.to_string(),
            source_pr: self.pr_text.to_string(),
        });
        self.actions.push(format!("merged {} rules", matched.len()));
        self.details
            .push(format!("merge ({}): {clean}", ids.join(", ")));
    }

    fn refine(&mut self, id: &str, text: &str) {
        let clean = text.trim();
        if let Some(rule) = self.after_repo.iter_mut().find(|r| r.id == id) {
            if !clean.is_empty() && rule.text != clean {
                rule.text = clean.to_string();
                rule.updated_at = self.stamp.to_string();
                self.actions.push(format!("updated {id}"));
                self.details.push(format!("refine {id}: {clean}"));
            }
        }
    }

    fn delete(&mut self, id: &str, reason: &str) {
        let before_len = self.after_repo.len();
        self.after_repo.retain(|r| r.id != id);
        if self.after_repo.len() < before_len {
            self.actions.push(format!("removed {id}"));
            self.details.push(format!("delete {id}: {reason}"));
        }
    }

    fn promote(&mut self, id: &str, text: &str) {
        let clean = text.trim();
        if self.pending_promote.is_none()
            && self.after_repo.iter().any(|r| r.id == id)
            && !clean.is_empty()
        {
            self.pending_promote = Some(PendingPromote {
                rule_id: id.to_string(),
                repo: self.repo.to_string(),
                text: clean.to_string(),
                resolved: false,
                accepted: false,
            });
            self.actions
                .push("asked to move a rule to Every repo".to_string());
            self.details.push(format!("promote {id}: {clean}"));
        }
    }

    fn repeat(&mut self, id: &str, note: &str) {
        let target = self
            .after_repo
            .iter_mut()
            .find(|r| r.id == id)
            .or_else(|| self.after_all.iter_mut().find(|r| r.id == id));
        if let Some(rule) = target {
            rule.hits = rule.hits.saturating_add(1);
            rule.updated_at = self.stamp.to_string();
            self.repeat = true;
            self.actions.push(format!("repeat comment on {id}"));
            self.details.push(format!("repeat {id}: {note}"));
        }
    }
}
