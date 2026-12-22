pub struct ApproveRefusalSnap {
    pub key: String,
    pub head: String,
    pub running: bool,
    pub offered: Option<String>,
    pub dropped: Option<String>,
    pub asks_changes_by_me: bool,
}

pub struct ApproveRule;

impl ApproveRule {
    pub fn refusal(snap: &ApproveRefusalSnap) -> Option<String> {
        let key = &snap.key;
        if snap.running {
            return Some(format!("{key}: a review is running on it: not approved"));
        }
        let head = &snap.head;
        match (snap.offered.as_deref(), snap.dropped.as_deref()) {
            (Some(offered), _) if offered == head => {}
            (_, Some(dropped)) if dropped == head => {}
            (Some(offered), _) => {
                return Some(format!(
                    "{key} was offered for approval at {offered}, not {head}: it changed"
                ));
            }
            _ => {
                return Some(format!(
                    "{key} has no approval offered: no pass found it ready"
                ));
            }
        }
        snap.asks_changes_by_me.then(|| {
            format!(
                "{key}: your change request stands on it; an approval would lift it: not approved"
            )
        })
    }

    pub fn invalid_pr_message(name: &str, number: u64) -> String {
        format!("{name} #{number} is not a PR of a repo prw watches")
    }

    pub fn land_error_message(why: &str) -> String {
        format!("GitHub did not take the approval: {why}")
    }

    pub fn unsure_message(why: &str) -> String {
        format!(
            "GitHub gave no clear answer, so the approval may be there: {why}. \
             Press Approve again: it looks first and sends no second one"
        )
    }

    pub fn unread_message(key: &str, why: &str) -> String {
        format!("{key}: not approved: PR Watch could not read its review state: {why}")
    }

    pub fn untaken_message(key: &str, why: &str) -> String {
        format!("{key}: not approved: PR Watch could not take its offer to approve: {why}")
    }

    pub fn unreturned_message(why: &str) -> String {
        format!("PR Watch could not put Approve back on its card: {why}")
    }
}

#[cfg(test)]
#[path = "tests/approve.rs"]
mod tests;
