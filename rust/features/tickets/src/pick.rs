//! The repo a ticket is built in. The ticket's own words win: a watched repo's name in its title, its components or
//! its "Deployable:" line. Only when they name none, a parent's merged PRs that changed code do (one repo, not
//! several). Nothing else is guessed: no pick means the plan session names the repo (`prw repo`).

/// The watched repos `text` names, each once, as whole words (`orders` is not in `preorders`).
fn named<'a>(watched: &[&'a str], text: &str) -> Vec<&'a str> {
    let text = text.to_lowercase();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    watched
        .iter()
        .copied()
        .filter(|name| {
            let name = name.to_lowercase();
            text.match_indices(&name).any(|(at, found)| {
                let before = text[..at].chars().next_back();
                let after = text[at + found.len()..].chars().next();
                !before.is_some_and(word) && !after.is_some_and(word)
            })
        })
        .collect()
}

/// The ticket's own text for the pick: title, components and the "Deployable:" line of its description.
pub fn own_text(title: &str, components: &[&str], description: &str) -> String {
    let deployable = description
        .lines()
        .find_map(|line| {
            line.trim()
                .to_lowercase()
                .strip_prefix("deployable:")
                .map(str::to_string)
        })
        .unwrap_or_default();
    format!("{title} {} {deployable}", components.join(" "))
}

/// The repo of the ticket, or none. `parent` holds the repos of the parent's merged PRs that changed code.
pub fn repo<'a>(watched: &[&'a str], own: &str, parent: &[&str]) -> Option<&'a str> {
    if let [one] = named(watched, own)[..] {
        return Some(one);
    }
    let from_parent: Vec<&'a str> = watched
        .iter()
        .copied()
        .filter(|name| parent.contains(name))
        .collect();
    match from_parent[..] {
        [one] if named(watched, own).is_empty() => Some(one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATCHED: [&str; 3] = ["orders", "ops", "billing"];

    #[test]
    fn the_tickets_own_words_win_over_the_parents_prs() {
        // ABC-5121: the parent's merged PR is in ops, the ticket's title names orders
        assert_eq!(
            repo(&WATCHED, "Add the void flag to orders", &["ops"]),
            Some("orders")
        );
    }

    #[test]
    fn a_name_is_a_whole_word_and_without_one_the_parent_decides() {
        assert_eq!(repo(&WATCHED, "Fix preorders", &["ops"]), Some("ops"));
        assert_eq!(repo(&WATCHED, "Fix preorders", &[]), None);
        assert_eq!(
            repo(&WATCHED, "Fix it", &["ops", "orders"]),
            None,
            "two repos is no pick"
        );
        assert_eq!(
            repo(&WATCHED, "Orders and billing", &["ops"]),
            None,
            "its own two names are no pick either"
        );
    }

    #[test]
    fn the_deployable_line_and_the_components_count_as_the_tickets_own() {
        let own = own_text("Fix it", &["Billing"], "Why\nDeployable: orders");
        assert_eq!(named(&WATCHED, &own), ["orders", "billing"]);
        let own = own_text("Fix it", &[], "Deployable: billing");
        assert_eq!(repo(&WATCHED, &own, &["ops"]), Some("billing"));
    }
}
