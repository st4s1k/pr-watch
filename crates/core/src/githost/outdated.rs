use super::Note;

const KINDS: [&str; 3] = ["rebase", "progress", "lock"];

pub struct Outdated;

impl Outdated {
    pub fn ids(notes: &[Note<'_>], me: &str, merged: bool) -> Vec<String> {
        let mine: Vec<(&Note<'_>, &str)> = notes
            .iter()
            .filter(|one| one.by.eq_ignore_ascii_case(me))
            .filter_map(|one| Some((one, Self::kind(one.body)?)))
            .collect();
        let newest = |of: &str| mine.iter().rev().find(|(_, kind)| *kind == of).map(|n| n.0);
        mine.iter()
            .filter(|(one, of)| merged || !newest(of).is_some_and(|last| std::ptr::eq(last, *one)))
            .filter(|(one, _)| !one.hidden)
            .filter(|(one, _)| !one.id.is_empty())
            .map(|(one, _)| one.id.to_string())
            .collect()
    }

    fn kind(body: &str) -> Option<&'static str> {
        if let Some(found) = KINDS.iter().find(|kind| {
            let marker = format!("<!-- pr-watch:{kind} -->");
            body.lines().any(|line| line.trim() == marker)
        }) {
            return Some(found);
        }
        let merged = body
            .strip_prefix('#')
            .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
            .is_some_and(|rest| rest.starts_with(" merged; rebased on "));
        (body.starts_with("Rebased on ") || body.starts_with("Rebased onto ") || merged)
            .then_some("rebase")
    }
}
