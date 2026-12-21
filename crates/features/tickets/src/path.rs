use std::collections::HashMap;

use prw_core::jira::metadata::Transition;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::TicketKey;

const AVOID: [&str; 4] = ["won't do", "blocked", "closed", "reopened"];
const DEPTH: usize = 4;

pub fn plain(name: &str) -> String {
    name.replace('’', "'").trim().to_lowercase()
}

fn allowed(to_name: &str, to_category: &str, target: &str) -> bool {
    let name = plain(to_name);
    name == plain(target) || (to_category != "done" && !AVOID.contains(&name.as_str()))
}

pub struct Transitions<'a> {
    pub board: &'a dyn TicketBoard,
    pub project: &'a str,
    pub kind: &'a str,
}

impl Transitions<'_> {
    pub fn shortest(
        &self,
        start: &str,
        offered: &[Transition],
        target: &str,
    ) -> Result<Option<Vec<String>>, Fail> {
        let mut parent: HashMap<String, Option<String>> = HashMap::from([(plain(start), None)]);
        let mut names: HashMap<String, String> = HashMap::from([(plain(start), start.to_string())]);
        let mut edges: HashMap<String, Vec<Transition>> =
            HashMap::from([(plain(start), offered.to_vec())]);
        let mut level = vec![plain(start)];
        for depth in 0..DEPTH {
            let mut next = Vec::new();
            for status in &level {
                for one in edges.get(status).cloned().unwrap_or_default() {
                    let name = &one.to_name;
                    if parent.contains_key(&plain(name)) || !allowed(name, &one.to_category, target)
                    {
                        continue;
                    }
                    parent.insert(plain(name), Some(status.clone()));
                    names.insert(plain(name), name.clone());
                    if plain(name) == plain(target) {
                        return Ok(Some(route(&parent, &names, &plain(name))));
                    }
                    next.push(plain(name));
                }
            }
            if depth == DEPTH - 1 || next.is_empty() {
                return Ok(None);
            }
            let wanted: Vec<&str> = next.iter().map(|one| names[one].as_str()).collect();
            edges.extend(self.offered_by(&wanted)?);
            level = next;
        }
        Ok(None)
    }

    fn offered_by(&self, statuses: &[&str]) -> Result<HashMap<String, Vec<Transition>>, Fail> {
        let Self {
            board,
            project,
            kind,
        } = *self;
        let status_list: Vec<String> = statuses.iter().map(ToString::to_string).collect();
        let tickets = board.status_samples(project, kind, &status_list)?;
        let wanted: Vec<String> = statuses.iter().map(|name| plain(name)).collect();
        let mut samples: HashMap<String, TicketKey> = HashMap::new();
        collect_samples(&wanted, tickets, &mut samples);
        for name in statuses {
            let alone = [name.to_string()];
            if !samples.contains_key(&plain(name)) {
                let of_kind = board.status_samples(project, kind, &alone)?;
                collect_samples(&wanted, of_kind, &mut samples);
            }
            if !kind.is_empty() && !samples.contains_key(&plain(name)) {
                let any_type = board.status_samples(project, "", &alone)?;
                collect_samples(&wanted, any_type, &mut samples);
            }
        }
        let mut out = HashMap::new();
        for (status, sample) in samples {
            out.insert(status, board.transitions(&sample)?);
        }
        Ok(out)
    }
}

fn collect_samples(
    wanted: &[String],
    tickets: Vec<prw_core::jira::ticket::Ticket>,
    samples: &mut HashMap<String, TicketKey>,
) {
    for found in tickets {
        let status = plain(&found.status.name);
        if wanted.contains(&status) {
            samples.entry(status).or_insert(found.key);
        }
    }
}

fn route(
    parent: &HashMap<String, Option<String>>,
    names: &HashMap<String, String>,
    last: &str,
) -> Vec<String> {
    let (mut way, mut at) = (Vec::new(), last.to_string());
    while let Some(Some(before)) = parent.get(&at) {
        way.push(names[&at].clone());
        at = before.clone();
    }
    way.reverse();
    way
}

#[cfg(test)]
#[path = "tests/path.rs"]
mod tests;
