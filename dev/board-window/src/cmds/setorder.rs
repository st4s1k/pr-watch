use super::files::{say, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::reader::sources::{Orders, Step};
use crate::Error;
use std::path::Path;

pub const USAGE: &str = "usage: set-order <plan|build> add <api|antigravity-claude-subscription|antigravity-gemini-subscription|subscription|antigravity-claude-api|antigravity-gemini-api> | <plan|build> remove|up|down <n> | <plan|build> source <n> <the same six words>";

pub struct SetOrder;

impl SetOrder {
    fn step_of(word: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.word() == word)
    }

    fn index_at(len: usize, n: &str) -> Result<usize, Error> {
        n.parse::<usize>()
            .ok()
            .filter(|n| (1..=len).contains(n))
            .map(|n| n - 1)
            .ok_or_else(|| Error::Usage(USAGE.into()))
    }

    fn change(steps: &mut Vec<Step>, args: &[&str]) -> Result<String, Error> {
        let usage = || Error::Usage(USAGE.into());
        match args {
            ["add", word] => {
                let step = Self::step_of(word).ok_or_else(usage)?;
                steps.push(step);
                Ok(format!("added {}", step.text()))
            }
            ["remove", n] => {
                let at = Self::index_at(steps.len(), n)?;
                Ok(format!("removed {}", steps.remove(at).text()))
            }
            ["up", n] => {
                let at = Self::index_at(steps.len(), n)?;
                if at == 0 {
                    return Err(Error::Usage(
                        "set-order: step 1 is already the first".into(),
                    ));
                }
                let to = at - 1;
                steps.swap(at, to);
                Ok(format!("moved {} up", steps[to].text()))
            }
            ["down", n] => {
                let at = Self::index_at(steps.len(), n)?;
                if at + 1 == steps.len() {
                    return Err(Error::Usage(
                        "set-order: the step is already the last".into(),
                    ));
                }
                let to = at + 1;
                steps.swap(at, to);
                Ok(format!("moved {} down", steps[to].text()))
            }
            ["source", n, word] => {
                let at = Self::index_at(steps.len(), n)?;
                let step = Self::step_of(word).ok_or_else(usage)?;
                if steps[at] == step {
                    return Ok(format!("step {} stays {}", at + 1, step.text()));
                }
                let was = std::mem::replace(&mut steps[at], step);
                Ok(format!("step {} {} → {}", at + 1, was.text(), step.text()))
            }
            _ => Err(usage()),
        }
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let state = DevHome::of(tools).join("state");
        let [stage @ ("plan" | "build"), rest @ ..] = words.as_slice() else {
            return Err(Error::Usage(USAGE.into()));
        };
        let said = with_lock(
            &state.join("sources.json.lock"),
            || -> Result<String, Error> {
                let (mut orders, _) = Orders::read(&state);
                let said = Self::change(orders.of_mut(stage), rest)?;
                orders.write(&state)?;
                Ok(said)
            },
        )??;
        say(
            tools,
            &format!("setting: {stage} order: {said}, {}", who(board)),
        );
        Ok(String::new())
    }
}
