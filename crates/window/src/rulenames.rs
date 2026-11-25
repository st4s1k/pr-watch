use crate::repostool::RuleRow;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleNames {
    pub key: String,
    pub repo: String,
    pub who_key: String,
    pub who: String,
    pub pick: String,
    pub level: String,
    pub remove: String,
    pub switches: Vec<[String; 2]>,
}

impl RuleNames {
    pub fn of(row: &RuleRow) -> Self {
        let n = row.n;
        RuleNames {
            key: format!("rule {n}"),
            repo: format!("Repo of rule {n}"),
            who_key: format!("rule {n} who"),
            who: format!("Author of rule {n}: a login or a group; empty for anyone"),
            pick: format!("Pick the author of rule {n}"),
            level: format!("How PRs of rule {n} are reviewed"),
            remove: format!("Remove rule {n}"),
            switches: row
                .switches
                .iter()
                .map(|switch| {
                    let label = &switch.label;
                    [format!("· {label}"), format!("{label} of rule {n}")]
                })
                .collect(),
        }
    }
}
