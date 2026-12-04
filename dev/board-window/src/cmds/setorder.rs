use super::files::{say, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::reader::sources::{Orders, Step, SOURCE_KEYS};
use crate::Error;
use std::path::Path;

pub const USAGE: &str = "usage: set-order <plan|build> add <api|antigravity-claude-subscription|antigravity-gemini-subscription|subscription|antigravity-claude-api|antigravity-gemini-api> | <plan|build> remove|up|down <n> | <plan|build> source <n> <the same six words> | exclude <api|antigravity|subscription> add|remove <model>";

pub struct SetOrder;

impl SetOrder {
    fn valid_word(word: &str) -> bool {
        !word.is_empty() && !word.chars().any(char::is_whitespace)
    }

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

    fn change_exclude(
        orders: &mut Orders,
        source: &str,
        action: &str,
        model: &str,
    ) -> Result<Option<String>, Error> {
        if !SOURCE_KEYS.contains(&source) || !Self::valid_word(model) {
            return Err(Error::Usage(USAGE.into()));
        }
        match action {
            "add" => {
                let list = orders.excluded.entry(source.to_string()).or_default();
                if list.iter().any(|m| m == model) {
                    return Ok(None);
                }
                list.push(model.to_string());
                Ok(Some(format!("added {model}")))
            }
            "remove" => {
                let Some(list) = orders.excluded.get_mut(source) else {
                    return Ok(None);
                };
                let Some(at) = list.iter().position(|m| m == model) else {
                    return Ok(None);
                };
                list.remove(at);
                if list.is_empty() {
                    orders.excluded.remove(source);
                }
                Ok(Some(format!("removed {model}")))
            }
            _ => Err(Error::Usage(USAGE.into())),
        }
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let state = DevHome::of(tools).join("state");
        if let ["exclude", rest @ ..] = words.as_slice() {
            let [source, action, model] = rest else {
                return Err(Error::Usage(USAGE.into()));
            };
            let said = with_lock(
                &state.join("sources.json.lock"),
                || -> Result<Option<String>, Error> {
                    let (mut orders, _) = Orders::read(&state);
                    let Some(said) = Self::change_exclude(&mut orders, source, action, model)?
                    else {
                        return Ok(None);
                    };
                    orders.write(&state)?;
                    Ok(Some(said))
                },
            )??;
            if let Some(said) = said {
                say(
                    tools,
                    &format!("setting: excluded {source}: {said}, {}", who(board)),
                );
            }
            return Ok(String::new());
        }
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
