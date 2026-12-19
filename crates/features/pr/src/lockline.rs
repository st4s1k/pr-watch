use serde::{Deserialize, Serialize};

pub const STEPS: [&str; 6] = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Heading {
    #[default]
    Running,
    Finished,
    Stopped,
}

impl Heading {
    const RUNNING: &'static str = "**Reviewing**";
    const FINISHED: &'static str = "**Reviewed**";
    const STOPPED: &'static str = "**Stopped at step ";
    const OLD_RUNNING: &'static str = "reviewing:";
    const OLD_FINISHED: &'static str = "reviewed:";

    pub fn running() -> String {
        Self::RUNNING.into()
    }

    pub fn finished(head: &str) -> String {
        if head.is_empty() {
            Self::FINISHED.into()
        } else {
            format!("{} {head}", Self::FINISHED)
        }
    }

    pub fn stopped(step: usize) -> String {
        format!("{}{step}**", Self::STOPPED)
    }

    fn of(body: &str) -> Option<(Self, &str)> {
        let body = body.trim_start();
        let first = body.lines().next().unwrap_or("");
        let heading = first.trim_start_matches(|c: char| {
            c == '#' || c.is_whitespace() || !c.is_alphanumeric() && c != '*'
        });
        let words = heading.to_lowercase();
        let kind = if words.starts_with(Self::OLD_RUNNING)
            || (heading.starts_with(Self::RUNNING)
                && (step_of(first).is_some() || body.contains("\nUpdated ")))
        {
            Self::Running
        } else if words.starts_with(Self::OLD_FINISHED) || heading.starts_with(Self::FINISHED) {
            Self::Finished
        } else if heading.starts_with(Self::STOPPED) {
            Self::Stopped
        } else {
            return None;
        };
        Some((kind, first))
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Lock {
    pub step: u32,
    pub of: u32,
    pub name: String,
    pub heading: Heading,
}

pub fn of(body: &str) -> Option<Lock> {
    let (heading, first) = Heading::of(body)?;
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
    Some(Lock {
        step,
        of,
        name,
        heading,
    })
}

pub fn finished(body: &str) -> bool {
    Heading::of(body).is_some_and(|(heading, _)| heading == Heading::Finished)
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
