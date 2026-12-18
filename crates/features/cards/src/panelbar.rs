use prw_settings::actions::interval_text;
use prw_types::clock;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::mineentry::{list, text, truthy};
use crate::status::CHECK_PRESETS;
use crate::timeline::Timeline;

pub struct PanelBar<'a> {
    answer: &'a Value,
    now: i64,
}

impl<'a> PanelBar<'a> {
    pub fn new(answer: &'a Value, now: i64) -> Self {
        PanelBar { answer, now }
    }

    pub fn version(&self) -> String {
        text(&self.answer["update"]["version"]).to_string()
    }

    pub fn cli_source(&self) -> Value {
        let source = &self.answer["cliSource"];
        let label = text(&source["label"]);
        if label.is_empty() {
            return json!({"label": "", "hover": []});
        }
        let hover: Vec<&str> = list(&source["hover"]).iter().map(text).collect();
        json!({"label": label, "hover": hover})
    }

    pub fn pause_note(&self) -> Value {
        let watcher = &self.answer["watcher"];
        let Some(seconds) = watcher["pauseNote"]["interval"].as_i64() else {
            return Value::Null;
        };
        let gap = interval_text(seconds);
        let back = watcher["interval"].as_i64() == Some(0) && CHECK_PRESETS.contains(&seconds);
        json!({
            "text": format!("Pause is now Manual: press Check now, or pick {gap} to check by itself again."),
            "back": back.then(|| json!({"seconds": seconds, "text": format!("Back to {gap}")})),
        })
    }

    pub fn provider_note(&self) -> Value {
        let note = &self.answer["providerNote"];
        let (other, default) = (text(&note["other"]), text(&note["default"]));
        if other.is_empty() || default.is_empty() {
            return Value::Null;
        }
        json!({
            "text": format!("{other} is signed in too. New sessions still run on {default}."),
        })
    }

    pub fn banner(&self) -> Value {
        let answer = self.answer;
        let bad = &answer["configProblem"];
        if truthy(bad) {
            let detail = if truthy(&bad["hasBackup"]) {
                "Undo last save is there".to_string()
            } else {
                format!("fix {} by hand", text(&bad["path"]))
            };
            return json!({
                "text": format!("{} · using the last good settings until it reads again.", text(&bad["text"])),
                "detail": detail, "tone": "red", "button": "settings",
            });
        }
        let away = &answer["watcher"]["elsewhere"];
        if truthy(away) {
            return json!({
                "text": format!("The watcher runs {}, with its settings, not this copy.", text(&away["where"])),
                "detail": "", "tone": "amber", "button": "take",
            });
        }
        let github = &answer["github"];
        if !truthy(github) {
            return Value::Null;
        }
        let list_of = if truthy(&github["every"]) {
            "every repo".to_string()
        } else {
            list(&github["repos"])
                .iter()
                .map(text)
                .collect::<Vec<_>>()
                .join(", ")
        };
        let at = |stamp: &Value| clock::parse(text(stamp)).map(|at| clock::when(at, self.now));
        let kind = text(&github["kind"]);
        let mut said = match kind {
            "offline" => {
                let hosts: Vec<&str> = list(&github["hosts"]).iter().map(text).collect();
                let hosts = if hosts.is_empty() {
                    "GitHub".to_string()
                } else {
                    hosts.join(", ")
                };
                let since =
                    at(&github["since"]).map_or(String::new(), |when| format!(" since {when}"));
                format!("Can't reach {hosts} from this Mac{since} · check the VPN or the network")
            }
            "auth" => format!("GitHub is not signed in for {list_of}"),
            "down" => format!("GitHub down for {list_of}"),
            "slow" => format!("GitHub is slow for {list_of}"),
            "rate" => format!(
                "GitHub's rate limit used up for {list_of} · the checks go on once it resets"
            ),
            "repo" => format!("{list_of}: repo not found or no access"),
            _ => format!("GitHub error in {list_of}"),
        };
        if let Some(when) = at(&github["asOf"]) {
            let _ = write!(said, " · cards as of {when}");
        }
        let amber = matches!(kind, "down" | "offline" | "rate" | "slow");
        json!({
            "text": said, "detail": text(&github["detail"]),
            "tone": if amber { "amber" } else { "red" }, "button": null,
        })
    }

    pub fn check(&self) -> Value {
        let (watcher, round) = (&self.answer["watcher"], &self.answer["watcher"]["steps"]);
        let rows = list(&round["steps"]);
        let started = clock::parse(text(&round["startedAt"]));
        let ended = clock::parse(text(&round["endedAt"]));
        let live = truthy(&watcher["checking"])
            && ended.is_none()
            && rows.iter().any(|step| step["state"] == "running");
        let lapse = |from: i64, to: i64| (to - from).max(0);
        let head = match (rows.is_empty(), started) {
            (false, Some(start)) if live => json!([
                "This check",
                format!(
                    "started {} · {} s so far",
                    clock::local_time(start),
                    lapse(start, self.now)
                )
            ]),
            (false, Some(start)) => {
                let end = ended.map_or("…".to_string(), clock::local_time);
                json!([
                    "Last check",
                    format!(
                        "{} – {} · {} s",
                        clock::local_time(start),
                        end,
                        lapse(start, ended.unwrap_or(self.now))
                    )
                ])
            }
            _ => json!(["No check yet", ""]),
        };
        let steps: Vec<Value> = rows
            .iter()
            .map(|step| {
                let bars = Timeline(&step["repos"]).bars();
                let lines: Vec<Value> = list(&step["lines"])
                    .iter()
                    .enumerate()
                    .map(|(at, line)| {
                        json!({"text": line["text"], "amber": truthy(&line["amber"]),
                            "bar": bars.get(at).cloned().unwrap_or(Value::Null)})
                    })
                    .collect();
                json!({
                    "key": step["key"], "name": step["name"], "state": step["state"],
                    "seconds": step["seconds"], "summary": step["summary"], "atOnce": step["atOnce"],
                    "lines": lines,
                })
            })
            .collect();
        json!({"head": head, "steps": steps, "foot": self.foot(live)})
    }

    fn foot(&self, live: bool) -> String {
        let (watcher, round) = (&self.answer["watcher"], &self.answer["watcher"]["steps"]);
        if truthy(&watcher["off"]) {
            return String::new();
        }
        if live {
            let last = &round["last"];
            return match (
                clock::parse(text(&last["startedAt"])),
                clock::parse(text(&last["endedAt"])),
            ) {
                (Some(from), Some(to)) => format!(
                    "Last check {} – {} · {} s",
                    clock::local_time(from),
                    clock::local_time(to),
                    (to - from).max(0)
                ),
                _ => String::new(),
            };
        }
        let after = &watcher["afterHours"];
        let every = if truthy(after) {
            after["every"].as_i64().unwrap_or(0)
        } else {
            watcher["interval"].as_i64().unwrap_or(0)
        };
        if every == 0 {
            return match text(&after["from"]) {
                "" => "Manual: only Check now checks".to_string(),
                from => format!("Manual until {from}"),
            };
        }
        let next = if truthy(after) {
            clock::parse(text(&after["next"]))
        } else {
            clock::parse(text(&watcher["lastEnd"])).map(|end| end + every)
        };
        next.map_or(String::new(), |at| {
            format!(
                "Next check {} · {} between checks",
                clock::local_time(at),
                interval_text(every)
            )
        })
    }
}

#[cfg(test)]
#[path = "tests/panelbar.rs"]
mod tests;
