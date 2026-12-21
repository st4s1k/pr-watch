use prw_answers::panel::{
    BannerButton, PanelBack, PanelBanner, PanelCheck, PanelCliSource, PanelLine, PanelPauseNote,
    PanelProviderNote, PanelStep, PanelTone,
};
use prw_answers::updates::UpdateStatus;
use prw_settings::actions::interval_text;
use prw_types::clock;
use serde_json::Value;
use std::fmt::Write as _;

use crate::mineentry::{list, text, truthy};
use crate::status::CHECK_PRESETS;
use crate::timeline::Timeline;

pub struct PanelBar<'a> {
    answer: &'a Value,
    update: &'a UpdateStatus,
    now: i64,
}

impl<'a> PanelBar<'a> {
    pub fn new(answer: &'a Value, update: &'a UpdateStatus, now: i64) -> Self {
        PanelBar {
            answer,
            update,
            now,
        }
    }

    pub fn version(&self) -> String {
        self.update.version.clone()
    }

    pub fn cli_source_typed(&self) -> PanelCliSource {
        let source = &self.answer["cliSource"];
        let label = text(&source["label"]).to_string();
        if label.is_empty() {
            return PanelCliSource::default();
        }
        let hover = list(&source["hover"])
            .iter()
            .map(|one| text(one).to_string())
            .collect();
        PanelCliSource { label, hover }
    }

    pub fn pause_note_typed(&self) -> Option<PanelPauseNote> {
        let watcher = &self.answer["watcher"];
        let seconds = watcher["pauseNote"]["interval"].as_i64()?;
        let gap = interval_text(seconds);
        let back =
            (truthy(&watcher["manual"]) && CHECK_PRESETS.contains(&seconds)).then(|| PanelBack {
                seconds,
                text: format!("Back to {gap}"),
            });
        Some(PanelPauseNote {
            text: format!(
                "Pause is now Manual: press Check now, or pick {gap} to check by itself again."
            ),
            back,
        })
    }

    pub fn provider_note_typed(&self) -> Option<PanelProviderNote> {
        let note = &self.answer["providerNote"];
        let (other, default) = (text(&note["other"]), text(&note["default"]));
        if other.is_empty() || default.is_empty() {
            return None;
        }
        Some(PanelProviderNote {
            text: format!("{other} is signed in too. New sessions still run on {default}."),
        })
    }

    pub fn banner_typed(&self) -> Option<PanelBanner> {
        let answer = self.answer;
        let bad = &answer["configProblem"];
        if truthy(bad) {
            let detail = if truthy(&bad["hasBackup"]) {
                "Undo last save is there".to_string()
            } else {
                format!("fix {} by hand", text(&bad["path"]))
            };
            return Some(PanelBanner {
                text: format!(
                    "{} · using the last good settings until it reads again.",
                    text(&bad["text"])
                ),
                detail,
                tone: PanelTone::Red,
                button: BannerButton::Settings,
            });
        }
        let away = &answer["watcher"]["elsewhere"];
        if truthy(away) {
            return Some(PanelBanner {
                text: format!(
                    "The watcher runs {}, with its settings, not this copy.",
                    text(&away["where"])
                ),
                detail: String::new(),
                tone: PanelTone::Amber,
                button: BannerButton::Take,
            });
        }
        let github = &answer["github"];
        if !truthy(github) {
            return None;
        }
        Some(self.github_banner(github))
    }

    fn github_banner(&self, github: &Value) -> PanelBanner {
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
            "rate" => match at(&github["until"]) {
                Some(when) => {
                    format!("GitHub's rate limit used up for {list_of} · checks go on at {when}")
                }
                None => format!(
                    "GitHub's rate limit used up for {list_of} · the checks go on once it resets"
                ),
            },
            "pause" => match at(&github["until"]) {
                Some(when) => {
                    format!("GitHub asks for a pause for {list_of} · checks go on at {when}")
                }
                None => format!("GitHub asks for a pause for {list_of}"),
            },
            "repo" => format!("{list_of}: repo not found or no access"),
            _ => format!("GitHub error in {list_of}"),
        };
        if let Some(when) = at(&github["asOf"]) {
            let _ = write!(said, " · cards as of {when}");
        }
        let amber = matches!(kind, "down" | "offline" | "rate" | "pause" | "slow");
        PanelBanner {
            text: said,
            detail: text(&github["detail"]).to_string(),
            tone: if amber {
                PanelTone::Amber
            } else {
                PanelTone::Red
            },
            button: BannerButton::None,
        }
    }

    pub fn check_typed(&self) -> PanelCheck {
        let (watcher, round) = (&self.answer["watcher"], &self.answer["watcher"]["steps"]);
        let rows = list(&round["steps"]);
        let started = clock::parse(text(&round["startedAt"]));
        let ended = clock::parse(text(&round["endedAt"]));
        let live = truthy(&watcher["checking"])
            && ended.is_none()
            && rows.iter().any(|step| step["state"] == "running");
        let lapse = |from: i64, to: i64| (to - from).max(0);
        let head = match (rows.is_empty(), started) {
            (false, Some(start)) if live => vec![
                "This check".into(),
                format!(
                    "started {} · {} s so far",
                    clock::local_time(start),
                    lapse(start, self.now)
                ),
            ],
            (false, Some(start)) => {
                let end = ended.map_or("…".to_string(), clock::local_time);
                vec![
                    "Last check".into(),
                    format!(
                        "{} – {} · {} s",
                        clock::local_time(start),
                        end,
                        lapse(start, ended.unwrap_or(self.now))
                    ),
                ]
            }
            _ => vec!["No check yet".into(), String::new()],
        };
        let steps: Vec<PanelStep> = rows
            .iter()
            .map(|step| {
                let bars = Timeline(&step["repos"]).bars_typed();
                let lines: Vec<PanelLine> = list(&step["lines"])
                    .iter()
                    .enumerate()
                    .map(|(at, line)| PanelLine {
                        text: text(&line["text"]).to_string(),
                        amber: truthy(&line["amber"]),
                        bar: bars.get(at).copied().flatten(),
                    })
                    .collect();
                PanelStep {
                    key: step["key"].as_str().map(str::to_string),
                    name: text(&step["name"]).to_string(),
                    state: text(&step["state"]).to_string(),
                    seconds: step["seconds"].as_f64().unwrap_or(0.0),
                    summary: text(&step["summary"]).to_string(),
                    at_once: step["atOnce"].as_u64().and_then(|v| u32::try_from(v).ok()),
                    lines,
                }
            })
            .collect();
        PanelCheck {
            head,
            steps,
            foot: self.foot(live),
        }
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
            let wait = watcher["paused"]["every"]
                .as_i64()
                .map_or(every, |tries| tries.min(every));
            clock::parse(text(&watcher["lastEnd"])).map(|end| end + wait)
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
