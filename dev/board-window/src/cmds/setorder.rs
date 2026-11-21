// `set-order`: the Sources card's Plan order or Build order changed in state/sources.json (the devboard's presses run it), under
// the file's lock. Forms: `<plan|build> add <api|antigravity|subscription>`, `<plan|build> remove|up|down <n>`,
// `<plan|build> source <n> <source>`, `<plan|build> model <n> <claude|agy model value>`; n counts from 1. A new Antigravity
// step is the row's own Claude, and a non-subscription step is added before any subscription so it runs. A file that is not right starts from today's orders. One line in queue.log says what changed
// (the maintainer, 2026-11-06: "I want to be able to configure in settings what I want for plan and for build").
use super::files::{say, who, with_lock};
use crate::reader::sources::{Orders, Step};
use crate::Error;
use std::path::Path;

pub const USAGE: &str = "usage: set-order <plan|build> add <api|antigravity|subscription> | <plan|build> remove|up|down <n> | <plan|build> source <n> <api|antigravity|subscription> | <plan|build> model <n> <claude|agy model>";

/// `prw-dev run set-order`: edits state/sources.json under its lock
pub struct SetOrder;

impl SetOrder {
    /// A new step of that source word; Antigravity starts on the row's Claude
    fn step_of(word: &str) -> Option<Step> {
        match word {
            "api" => Some(Step::Api),
            "subscription" => Some(Step::Subscription),
            "antigravity" => Some(Step::claude()),
            _ => None,
        }
    }

    /// The index of step `n` (counted from 1) in `steps`
    fn at(steps: &[Step], n: &str) -> Result<usize, Error> {
        n.parse::<usize>().ok().filter(|n| (1..=steps.len()).contains(n)).map(|n| n - 1).ok_or_else(|| Error::Usage(USAGE.into()))
    }

    /// The order of `stage` changed as `args` say; returns the words of what changed
    fn change(steps: &mut Vec<Step>, args: &[&str]) -> Result<String, Error> {
        let usage = || Error::Usage(USAGE.into());
        match args {
            ["add", word] => {
                let step = Self::step_of(word).ok_or_else(usage)?;
                let at = if step == Step::Subscription {
                    steps.len()
                } else {
                    steps.iter().position(|s| *s == Step::Subscription).unwrap_or(steps.len()) // before Subscription so the new step runs
                };
                steps.insert(at, step.clone());
                Ok(format!("added {}", step.text()))
            }
            ["remove", n] => {
                let at = Self::at(steps, n)?;
                Ok(format!("removed {}", steps.remove(at).text()))
            }
            ["up", n] => {
                let at = Self::at(steps, n)?;
                if at == 0 {
                    return Err(Error::Usage("set-order: step 1 is already the first".into()));
                }
                let to = at - 1;
                steps.swap(at, to);
                Ok(format!("moved {} up", steps[to].text()))
            }
            ["down", n] => {
                let at = Self::at(steps, n)?;
                if at + 1 == steps.len() {
                    return Err(Error::Usage("set-order: the step is already the last".into()));
                }
                let to = at + 1;
                steps.swap(at, to);
                Ok(format!("moved {} down", steps[to].text()))
            }
            ["source", n, word] => {
                let at = Self::at(steps, n)?;
                let step = Self::step_of(word).ok_or_else(usage)?;
                if steps[at].source() == *word {
                    return Ok(format!("step {} stays {}", at + 1, steps[at].text())); // same source: keep the step
                }
                let was = std::mem::replace(&mut steps[at], step.clone());
                Ok(format!("step {} {} → {}", at + 1, was.text(), step.text()))
            }
            ["model", n, value] => {
                let at = Self::at(steps, n)?;
                if value.is_empty() || value.chars().any(char::is_whitespace) {
                    return Err(usage());
                }
                let Step::Agy(old) = &steps[at] else {
                    return Err(Error::Usage(format!("set-order: step {} is not an Antigravity step", at + 1)));
                };
                let was = old.clone();
                steps[at] = Step::Agy((*value).to_string());
                Ok(format!("step {} model {was} → {value}", at + 1))
            }
            _ => Err(usage()),
        }
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let [stage @ ("plan" | "build"), rest @ ..] = words.as_slice() else { return Err(Error::Usage(USAGE.into())) };
        let state = tools.join("state");
        let said = with_lock(&state.join("sources.json.lock"), || -> Result<String, Error> {
            let (mut orders, _) = Orders::read(&state); // a missing or bad file starts from the defaults
            let said = Self::change(orders.of_mut(stage), rest)?;
            orders.write(&state)?;
            Ok(said)
        })??;
        say(tools, &format!("setting: {stage} order: {said}, {}", who(board)));
        Ok(String::new())
    }
}
