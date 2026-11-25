// `set-order`: the Sources card's Plan order, Build order, excluded models, or equal levels changed in state/sources.json
// (the devboard's presses run it), under the file's lock. Forms: `<plan|build> add <api|antigravity|subscription>`,
// `<plan|build> remove|up|down <n>`, `<plan|build> source <n> <source>`, `<plan|build> model <n> <agy model value>`,
// `exclude <api|antigravity|subscription> add|remove <model>`,
// `equal add <from_model> <from_effort> <to_model> <to_effort>`,
// `equal set <n> <from-model|from-effort|to-model|to-effort> <value>`, `equal remove <n>`; n counts from 1. A new
// Antigravity step is Neon, and every new step is added last: the subscription may have steps after it. A file
// that is not right starts from today's orders. One line in queue.log says what changed (the maintainer, 2026-11-06: "I want
// to be able to configure in settings what I want for plan and for build").
use super::files::{say, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::reader::sources::{EqualRow, EqualSide, Orders, Step, NEON, SOURCE_KEYS};
use crate::Error;
use std::path::Path;

pub const USAGE: &str = "usage: set-order <plan|build> add <api|antigravity|subscription> | <plan|build> remove|up|down <n> | <plan|build> source <n> <api|antigravity|subscription> | <plan|build> model <n> <agy model> | exclude <api|antigravity|subscription> add|remove <model> | equal add <from_model> <from_effort> <to_model> <to_effort> | equal set <n> <from-model|from-effort|to-model|to-effort> <value> | equal remove <n>";

/// `prw-dev run set-order`: edits state/sources.json under its lock
pub struct SetOrder;

impl SetOrder {
    /// A non-empty value with no whitespace (a model id or effort word)
    fn valid_word(word: &str) -> bool {
        !word.is_empty() && !word.chars().any(char::is_whitespace)
    }

    /// A new step of that source word; Antigravity starts on Neon
    fn step_of(word: &str) -> Option<Step> {
        match word {
            "api" => Some(Step::Api),
            "subscription" => Some(Step::Subscription),
            "antigravity" => Some(Step::Agy(NEON.into())),
            _ => None,
        }
    }

    /// The index of entry `n` (counted from 1) in a slice of `len`
    fn index_at(len: usize, n: &str) -> Result<usize, Error> {
        n.parse::<usize>()
            .ok()
            .filter(|n| (1..=len).contains(n))
            .map(|n| n - 1)
            .ok_or_else(|| Error::Usage(USAGE.into()))
    }

    /// The order of `stage` changed as `args` say; returns the words of what changed
    fn change(steps: &mut Vec<Step>, args: &[&str]) -> Result<String, Error> {
        let usage = || Error::Usage(USAGE.into());
        match args {
            ["add", word] => {
                let step = Self::step_of(word).ok_or_else(usage)?;
                steps.push(step.clone());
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
                if steps[at].source() == *word {
                    return Ok(format!("step {} stays {}", at + 1, steps[at].text()));
                    // same source: keep the step
                }
                let was = std::mem::replace(&mut steps[at], step.clone());
                Ok(format!("step {} {} → {}", at + 1, was.text(), step.text()))
            }
            ["model", n, value] => {
                let at = Self::index_at(steps.len(), n)?;
                if !Self::valid_word(value) {
                    return Err(usage());
                }
                let Step::Agy(old) = &steps[at] else {
                    return Err(Error::Usage(format!(
                        "set-order: step {} is not an Antigravity step",
                        at + 1
                    )));
                };
                let was = old.clone();
                steps[at] = Step::Agy((*value).to_string());
                Ok(format!("step {} model {was} → {value}", at + 1))
            }
            _ => Err(usage()),
        }
    }

    /// Adds or removes an excluded model for a source; returns Some(words) when changed, None when already in that state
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

    /// Adds, edits, or removes an equal-levels row; returns Some(words) when changed, None when a set keeps the same value
    fn change_equal(orders: &mut Orders, args: &[&str]) -> Result<Option<String>, Error> {
        let usage = || Error::Usage(USAGE.into());
        match args {
            ["add", fm, fe, tm, te] => {
                if ![*fm, *fe, *tm, *te].into_iter().all(Self::valid_word) {
                    return Err(usage());
                }
                orders.equal.push(EqualRow {
                    from: EqualSide::new(fm, fe),
                    to: EqualSide::new(tm, te),
                });
                Ok(Some(format!("added {fm} {fe} = {tm} {te}")))
            }
            ["set", n, field, value] => {
                if !Self::valid_word(value) {
                    return Err(usage());
                }
                let at = Self::index_at(orders.equal.len(), n)?;
                let row = &mut orders.equal[at];
                let slot = match *field {
                    "from-model" => &mut row.from.model,
                    "from-effort" => &mut row.from.effort,
                    "to-model" => &mut row.to.model,
                    "to-effort" => &mut row.to.effort,
                    _ => return Err(usage()),
                };
                if slot == value {
                    return Ok(None);
                }
                let was = std::mem::replace(slot, (*value).to_string());
                Ok(Some(format!("row {} {field} {was} → {value}", at + 1)))
            }
            ["remove", n] => {
                let at = Self::index_at(orders.equal.len(), n)?;
                let old = orders.equal.remove(at);
                Ok(Some(format!(
                    "removed {} {} = {} {}",
                    old.from.model, old.from.effort, old.to.model, old.to.effort
                )))
            }
            _ => Err(usage()),
        }
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let state = DevHome::of(&tools).join("state");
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
        if let ["equal", rest @ ..] = words.as_slice() {
            let said = with_lock(
                &state.join("sources.json.lock"),
                || -> Result<Option<String>, Error> {
                    let (mut orders, _) = Orders::read(&state);
                    let Some(said) = Self::change_equal(&mut orders, rest)? else {
                        return Ok(None);
                    };
                    orders.write(&state)?;
                    Ok(Some(said))
                },
            )??;
            if let Some(said) = said {
                say(
                    tools,
                    &format!("setting: equal levels: {said}, {}", who(board)),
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
                let (mut orders, _) = Orders::read(&state); // a missing or bad file starts from the defaults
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
