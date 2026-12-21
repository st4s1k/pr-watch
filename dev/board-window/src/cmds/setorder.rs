use super::files::{say, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::reader::sources::{Orders, Step};
use crate::Error;
use std::path::Path;

pub const USAGE: &str = "usage: set-order <plan|build> add <api|antigravity-claude-subscription|antigravity-gemini-subscription|subscription|antigravity-claude-api|antigravity-gemini-api> | <plan|build> remove|up|down <n> | build mirror on|off | gate-fallback on|off | pin <api|antigravity-claude-subscription|antigravity-gemini-subscription|subscription|antigravity-claude-api|antigravity-gemini-api|auto>";

const MIRROR_ON: &str = "set-order: Mirror Plan is on, so Build follows the Plan order; run set-order build mirror off first";

pub struct SetOrder;

impl SetOrder {
    fn step_of(word: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.word() == word)
    }

    fn read(state: &Path) -> Result<Orders, Error> {
        match Orders::read(state) {
            (_, Some(why)) => Err(Error::Unread(why)),
            (orders, None) => Ok(orders),
        }
    }

    fn index_at(len: usize, n: &str) -> Result<usize, Error> {
        n.parse::<usize>()
            .ok()
            .filter(|n| (1..=len).contains(n))
            .map(|n| n - 1)
            .ok_or_else(|| Error::Usage(USAGE.into()))
    }

    fn change(stage: &str, steps: &mut Vec<Step>, args: &[&str]) -> Result<String, Error> {
        let usage = || Error::Usage(USAGE.into());
        match args {
            ["add", word] => {
                let step = Self::step_of(word).ok_or_else(usage)?;
                if steps.contains(&step) {
                    return Err(Error::Usage(format!(
                        "set-order: the {stage} order already has {}",
                        step.text()
                    )));
                }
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
            _ => Err(usage()),
        }
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let state = DevHome::of(tools).join("state");
        if let ["pin", word] = words.as_slice() {
            let next = if *word == "auto" {
                None
            } else {
                Some(Self::step_of(word).ok_or_else(|| Error::Usage(USAGE.into()))?)
            };
            with_lock(&state.join("sources.json.lock"), || -> Result<(), Error> {
                let mut orders = Self::read(&state)?;
                orders.pinned = next;
                orders.write(&state)?;
                Ok(())
            })??;
            let said = next.map_or("auto", |step| step.word());
            say(
                tools,
                &format!("setting: pinned source: {said}, {}", who(board)),
            );
            return Ok(String::new());
        }
        if let ["gate-fallback", way @ ("on" | "off")] = words.as_slice() {
            with_lock(&state.join("sources.json.lock"), || -> Result<(), Error> {
                let mut orders = Self::read(&state)?;
                orders.gate_fallback = *way == "on";
                orders.write(&state)?;
                Ok(())
            })??;
            say(
                tools,
                &format!("setting: gate fallback: {way}, {}", who(board)),
            );
            return Ok(String::new());
        }
        let [stage @ ("plan" | "build"), rest @ ..] = words.as_slice() else {
            return Err(Error::Usage(USAGE.into()));
        };
        let said = with_lock(
            &state.join("sources.json.lock"),
            || -> Result<String, Error> {
                let mut orders = Self::read(&state)?;
                let said = match (*stage, rest) {
                    ("build", ["mirror", way @ ("on" | "off")]) => {
                        orders.mirror = *way == "on";
                        format!("mirror {way}")
                    }
                    ("build", _) if orders.mirror && rest.first() != Some(&"mirror") => {
                        return Err(Error::Usage(MIRROR_ON.into()));
                    }
                    _ => Self::change(stage, orders.of_mut(stage), rest)?,
                };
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
