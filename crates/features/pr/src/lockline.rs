use serde::{Deserialize, Serialize};

pub const STEPS: [&str; 6] = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Lock {
    pub step: u32,
    pub of: u32,
    pub name: String,
}

impl Lock {
    pub fn line(&self) -> String {
        if self.step == 0 {
            "Reviewing now".into()
        } else {
            format!(
                "Reviewing · step {} of {} · {}",
                self.step, self.of, self.name
            )
        }
    }
}

pub fn of(body: &str) -> Option<Lock> {
    let body = body.trim_start();
    let first = body.lines().next().unwrap_or("");
    let heading = first.trim_start_matches(|c: char| {
        c == '#' || c.is_whitespace() || !c.is_alphanumeric() && c != '*'
    });
    let words = heading.to_lowercase();
    let running = words.starts_with("reviewing:")
        || (heading.starts_with("**Reviewing**")
            && (step_of(first).is_some() || body.contains("\nUpdated ")));
    if !running && !finished_heading(heading) {
        return None;
    }
    let (step, of) = step_of(first).unwrap_or((0, 6));
    let name = first
        .split_once(&format!("step {step} of {of},"))
        .map(|(_, name)| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            usize::try_from(step)
                .ok()
                .and_then(|n| STEPS.get(n.wrapping_sub(1)))
                .map(|name| (*name).to_string())
        })
        .unwrap_or_default();
    Some(Lock { step, of, name })
}

fn finished_heading(heading: &str) -> bool {
    heading.to_lowercase().starts_with("reviewed:") || heading.starts_with("**Reviewed**")
}

pub fn finished(body: &str) -> bool {
    let first = body.trim_start().lines().next().unwrap_or("");
    finished_heading(first.trim_start_matches(|c: char| {
        c == '#' || c.is_whitespace() || !c.is_alphanumeric() && c != '*'
    }))
}

fn step_of(line: &str) -> Option<(u32, u32)> {
    let after = line.split_once("step ")?.1;
    let (step, rest) = after.split_once(" of ")?;
    let of: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((step.trim().parse().ok()?, of.parse().ok()?))
}

#[cfg(test)]
#[path = "tests/lockline.rs"]
mod tests;
