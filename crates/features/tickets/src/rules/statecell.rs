use super::dev::Dev;
use super::pull::Pull;
use super::pullstate::PullState;

const WORDS: [&str; 5] = ["Open", "Draft", "Unknown", "Closed", "Merged"];
const IN_DEV: &str = "in dev";
const RUNNING: &str = "dev deploy running";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateCell {
    word: &'static str,
    sha: String,
    dev: bool,
    running: bool,
}

fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

impl StateCell {
    fn read(text: &str) -> Option<StateCell> {
        let mut parts = text.trim().split(", ");
        let first = parts.next()?.trim();
        let mut cell = StateCell::default();
        for rest in parts {
            if rest.eq_ignore_ascii_case(IN_DEV) {
                cell.dev = true;
            } else if rest.eq_ignore_ascii_case(RUNNING) {
                cell.running = true;
            } else {
                return None;
            }
        }
        let (word, after) = WORDS.iter().find_map(|word| {
            let head = first.get(..word.len())?;
            head.eq_ignore_ascii_case(word)
                .then(|| (*word, first[word.len()..].trim()))
        })?;
        cell.word = word;
        if after.is_empty() {
            return Some(cell);
        }
        let inner = after.strip_prefix('(')?.strip_suffix(')')?;
        (word == "Merged").then(|| {
            cell.sha = inner.trim().trim_matches('`').to_string();
            cell
        })
    }

    fn render(&self) -> String {
        let sha = if self.sha.is_empty() {
            String::new()
        } else {
            format!(" (`{}`)", self.sha)
        };
        let after = if self.dev {
            format!(", {IN_DEV}")
        } else if self.running {
            format!(", {RUNNING}")
        } else {
            String::new()
        };
        format!("{}{sha}{after}", self.word)
    }

    pub fn words_of(pull: &Pull) -> String {
        Self::next("", pull).unwrap_or_default()
    }

    pub fn next(existing: &str, pull: &Pull) -> Option<String> {
        let old = if existing.trim().is_empty() {
            StateCell::default()
        } else {
            Self::read(existing)?
        };
        let (word, fact_sha) = match &pull.state {
            PullState::Draft | PullState::Open => ("Open", String::new()),
            PullState::Merged { sha, .. } => ("Merged", sha.clone()),
            PullState::Closed => ("Closed", String::new()),
        };
        if old.word == "Merged" && word == "Open" {
            return None;
        }
        let keeps = old.word == "Merged" && word == "Merged";
        let sha = match (fact_sha.is_empty(), keeps && old.sha.starts_with(&fact_sha)) {
            (true, _) if keeps => old.sha.clone(),
            (true, _) => String::new(),
            (false, true) => old.sha.clone(),
            (false, false) => fact_sha,
        };
        let dev = word == "Merged" && (pull.dev() == Dev::In || old.dev);
        let running = word == "Merged" && old.running && !dev && pull.dev() == Dev::Waits;
        let wanted = StateCell {
            word,
            sha,
            dev,
            running,
        };
        let text = wanted.render();
        (squeezed(&text.replace('`', "")) != squeezed(existing)).then_some(text)
    }
}

#[cfg(test)]
#[path = "tests/statecell.rs"]
mod tests;
