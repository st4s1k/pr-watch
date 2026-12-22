use prw_answers::handsteps::{HandStep, HandSteps as Shown};
use prw_pr::picture::Picture;

const NONE: [&str; 5] = ["none", "n/a", "nothing", "no", "-"];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HandSteps {
    steps: Vec<String>,
}

#[derive(Default)]
struct Reading {
    steps: Vec<String>,
    in_section: bool,
    after_marker: bool,
    last: Option<usize>,
}

impl Reading {
    fn push(&mut self, text: &str) {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || NONE.contains(&text.to_lowercase().as_str()) {
            self.last = None;
        } else if let Some(at) = self.steps.iter().position(|step| *step == text) {
            self.last = Some(at);
        } else {
            self.steps.push(text);
            self.last = Some(self.steps.len() - 1);
        }
    }

    fn join(&mut self, text: &str) {
        if let Some(at) = self.last {
            self.steps[at] = format!("{} {}", self.steps[at], text.trim());
        }
    }

    fn heading(&mut self, line: &str) {
        self.in_section = line.to_lowercase().contains("by hand");
        self.after_marker = false;
        self.last = None;
    }

    fn marker(&mut self, rest: &str) {
        self.in_section = false;
        self.after_marker = true;
        self.push(rest.trim().trim_matches('*').trim());
    }

    fn item(&mut self, text: &str) {
        let lower = text.to_lowercase();
        let by_hand = lower.contains("checked by hand") || lower.contains("check by hand");
        if self.in_section || self.after_marker || by_hand {
            self.push(text);
        } else {
            self.last = None;
        }
    }

    fn other(&mut self, line: &str) {
        if line.starts_with(char::is_whitespace) && self.last.is_some() {
            self.join(line);
        } else {
            self.after_marker = false;
            self.last = None;
        }
    }

    fn line(&mut self, raw: &str) {
        let line = raw.trim();
        if line.is_empty() {
            self.after_marker = false;
            self.last = None;
        } else if line.starts_with('#') {
            self.heading(line);
        } else if let Some(rest) = HandSteps::marker_rest(line) {
            self.marker(rest);
        } else if let Some(text) = HandSteps::item_text(line) {
            self.item(text);
        } else {
            self.other(raw);
        }
    }
}

impl HandSteps {
    fn marker_rest(line: &str) -> Option<&str> {
        let bare = line.trim_start_matches('*');
        let head = bare.get(..8)?;
        head.eq_ignore_ascii_case("by hand:")
            .then(|| bare[8..].trim_start_matches('*'))
    }

    fn item_text(line: &str) -> Option<&str> {
        let rest = match line.split_once(char::is_whitespace) {
            Some((mark, rest)) if Self::is_mark(mark) => rest.trim_start(),
            _ => return None,
        };
        Some(
            ["[ ]", "[x]", "[X]"]
                .iter()
                .find_map(|box_| rest.strip_prefix(box_))
                .unwrap_or(rest)
                .trim(),
        )
    }

    fn is_mark(mark: &str) -> bool {
        matches!(mark, "-" | "*" | "+")
            || mark.strip_suffix(['.', ')']).is_some_and(|digits| {
                !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
            })
    }

    pub fn read(body: &str) -> Self {
        let mut reading = Reading::default();
        body.lines().for_each(|line| reading.line(line));
        Self {
            steps: reading.steps,
        }
    }

    pub fn without(&mut self, done: &[String]) {
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
        self.steps
            .retain(|step| !done.iter().any(|part| same(step, part)));
    }

    pub fn shown(&self, ticked: &[String], merged: bool) -> Option<Shown> {
        if self.steps.is_empty() {
            return None;
        }
        let steps: Vec<HandStep> = self
            .steps
            .iter()
            .map(|text| HandStep {
                text: text.clone(),
                ticked: merged && ticked.contains(text),
            })
            .collect();
        let left = steps.iter().filter(|step| !step.ticked).count();
        let count = |count: usize| format!("{count} step{}", if count == 1 { "" } else { "s" });
        let word = match (merged, left) {
            (false, _) => format!("After the merge \u{b7} {}", count(steps.len())),
            (true, 0) => "Checked by hand".to_string(),
            (true, left) => format!("Left for you \u{b7} {}", count(left)),
        };
        Some(Shown {
            word,
            done: merged && left == 0,
            tickable: merged,
            steps,
        })
    }

    pub fn of(pic: &Picture, done: &[String], ticked: &[String]) -> Option<Shown> {
        if !pic.mine {
            return None;
        }
        let mut steps = Self::read(&pic.description);
        steps.without(done);
        steps.shown(ticked, pic.merged)
    }
}

#[cfg(test)]
#[path = "tests/handsteps.rs"]
mod tests;
