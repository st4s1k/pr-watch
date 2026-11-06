//! The lock of a review pass as GitHub shows it: a change request of yours whose body starts "**Reviewing** · step 4 of
//! 6" (an older version: "### 🟡 reviewing: step 4 of 6, Find"). The card reads its step from it, whoever holds the pass
//! (the old app's `parse_lock` and `is_lock`, bin/cardread.py and bin/core/reviewbody.py).
use serde::{Deserialize, Serialize};

/// The six steps of a pass, in order.
pub const STEPS: [&str; 6] = ["Lock", "Ticket", "Code", "Find", "Comments", "Verdict"];

/// What the lock's first line says; `step` is 0 before the pass reached one ("reviewing: starting.").
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Lock {
    pub step: u32,
    pub of: u32,
    pub name: String,
}

impl Lock {
    /// "Reviewing · step 4 of 6 · Find", or "Reviewing now" before a step.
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

/// The lock a review body is, by its exact format; none for a person's words that only use the same ones.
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

/// A lock whose pass finished: its heading says "reviewed" (the record of what the pass did).
pub fn finished(body: &str) -> bool {
    let first = body.trim_start().lines().next().unwrap_or("");
    finished_heading(first.trim_start_matches(|c: char| {
        c == '#' || c.is_whitespace() || !c.is_alphanumeric() && c != '*'
    }))
}

/// (step, of) from "step 4 of 6".
fn step_of(line: &str) -> Option<(u32, u32)> {
    let after = line.split_once("step ")?.1;
    let (step, rest) = after.split_once(" of ")?;
    let of: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((step.trim().parse().ok()?, of.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_formats_say_their_step_and_a_persons_words_are_no_lock() {
        let new =
            of("**Reviewing** · step 3 of 6 · reading the code · 4 min\n\nUpdated 10:00 UTC.")
                .unwrap();
        assert_eq!((new.step, new.of, new.name.as_str()), (3, 6, "Code"));
        let old = of("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜").unwrap();
        assert_eq!((old.step, old.name.as_str()), (4, "Find"));
        assert_eq!(old.line(), "Reviewing · step 4 of 6 · Find");
        assert_eq!(of("reviewing: starting.").unwrap().line(), "Reviewing now");
        assert_eq!(of("While reviewing the footer I found a bug."), None);
        assert_eq!(of("**Reviewing** · more tomorrow"), None);
    }
}
