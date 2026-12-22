use prw_types::failure::{refused, Failure};

use crate::learned::{LearnedRule, LearnedRules};

const REWRITTEN_OR_REMOVED_SINCE: &str =
    "A later change rewrote or removed this rule. Undo that change first.";

pub(crate) struct LearnedChange<'a> {
    pub before: &'a [LearnedRule],
    pub after: &'a [LearnedRule],
    pub prefix: char,
}

impl LearnedChange<'_> {
    pub(crate) fn taken_back(&self, current: &[LearnedRule]) -> Result<Vec<LearnedRule>, Failure> {
        if current == self.after {
            return Ok(self.before.to_vec());
        }
        if self.lost_a_rewritten_rule(current) {
            return Err(refused(REWRITTEN_OR_REMOVED_SINCE));
        }
        let mut rules = self.undo_added_and_changed(current)?;
        self.put_back_removed(&mut rules);
        Ok(rules)
    }

    fn lost_a_rewritten_rule(&self, current: &[LearnedRule]) -> bool {
        self.after.iter().any(|after| {
            Self::same_rule(self.before, after).is_some_and(|before| before.text != after.text)
                && Self::same_rule(current, after).is_none()
        })
    }

    fn undo_added_and_changed(&self, current: &[LearnedRule]) -> Result<Vec<LearnedRule>, Failure> {
        let mut kept = Vec::with_capacity(current.len());
        for rule in current {
            let before = Self::same_rule(self.before, rule);
            let after = Self::same_rule(self.after, rule).filter(|after| before != Some(*after));
            let Some(after) = after else {
                kept.push(rule.clone());
                continue;
            };
            if rule.text != after.text {
                return Err(refused(REWRITTEN_OR_REMOVED_SINCE));
            }
            if let Some(before) = before {
                let added_hits = after.hits.saturating_sub(before.hits);
                kept.push(LearnedRule {
                    hits: rule.hits.saturating_sub(added_hits).max(1),
                    updated_at: rule.updated_at.clone(),
                    ..before.clone()
                });
            }
        }
        Ok(kept)
    }

    fn put_back_removed(&self, rules: &mut Vec<LearnedRule>) {
        for (place, removed) in self.before.iter().enumerate() {
            let stayed = Self::same_rule(self.after, removed).is_some();
            let came_back = rules
                .iter()
                .any(|rule| rule.text.eq_ignore_ascii_case(&removed.text));
            if stayed || came_back {
                continue;
            }
            let mut rule = removed.clone();
            if rules.iter().any(|other| other.id == rule.id) {
                rule.id = LearnedRules::next_id(rules, self.prefix);
            }
            rules.insert(place.min(rules.len()), rule);
        }
    }

    fn same_rule<'r>(rules: &'r [LearnedRule], wanted: &LearnedRule) -> Option<&'r LearnedRule> {
        rules
            .iter()
            .find(|rule| rule.id == wanted.id && rule.added_at == wanted.added_at)
    }
}
