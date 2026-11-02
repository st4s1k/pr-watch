//! Reading Settings' pages: the names a section lists, and whether its Advanced fold is open.
#![allow(dead_code)]

/// The names a section shows before its Advanced fold, and those inside it (a line that waits for Jira is not one).
pub fn names(html: &str) -> (Vec<String>, Vec<String>) {
    let items = |part: &str| -> Vec<String> {
        part.split("<div class=\"field")
            .skip(1)
            .filter(|field| !field.starts_with(" jira-line"))
            .filter_map(|field| field.split("data-name=\"").nth(1))
            .map(|name| name.split('"').next().unwrap().to_string())
            .collect()
    };
    match html.split_once("<details class=\"advanced\"") {
        Some((first, fold)) => (items(first), items(fold)),
        None => (items(html), vec![]),
    }
}

pub fn is_open(html: &str) -> bool {
    html.split_once("<details class=\"advanced\"")
        .is_some_and(|(_, fold)| fold.split('>').next().unwrap().contains(" open"))
}
