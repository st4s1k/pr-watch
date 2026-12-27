use std::fmt::Write as _;

use prw_answers::panel::{
    BannerButton, PanelBanner, PanelCheck, PanelCliSource, PanelLine, PanelProviderNote, PanelStep,
    PanelTone,
};
use prw_answers::updates::UpdateStatus;
use prw_settings::actions::interval_text;
use prw_types::clock;

use crate::github::{GithubIssue, GithubKind};
use crate::mineentry::{list, text, truthy};
use crate::pageheader::PageHeader;
use crate::timeline::Timeline;

pub struct PanelBar<'a> {
    header: &'a PageHeader,
    update: &'a UpdateStatus,
    now: i64,
}

impl<'a> PanelBar<'a> {
    pub fn new(header: &'a PageHeader, update: &'a UpdateStatus, now: i64) -> Self {
        PanelBar {
            header,
            update,
            now,
        }
    }

    pub fn version(&self) -> String {
        self.update.version.clone()
    }

    pub fn cli_source_typed(&self) -> PanelCliSource {
        let source = &self.header.providers.cli_source;
        if source.label.is_empty() {
            return PanelCliSource::default();
        }
        PanelCliSource {
            label: source.label.clone(),
            hover: source.hover.clone(),
        }
    }

    pub fn provider_note_typed(&self) -> Option<PanelProviderNote> {
        let note = self.header.providers.note.as_ref()?;
        if note.other.is_empty() || note.default.is_empty() {
            return None;
        }
        Some(PanelProviderNote {
            text: format!(
                "{} is signed in too. New sessions still run on {}.",
                note.other, note.default
            ),
        })
    }

    pub fn banner_typed(&self) -> Option<PanelBanner> {
        if let Some(bad) = &self.header.config_problem {
            let detail = if bad.has_backup {
                "Undo last save is there".to_string()
            } else {
                format!("fix {} by hand", bad.path.display())
            };
            return Some(PanelBanner {
                text: format!(
                    "{} · using the last good settings until it reads again.",
                    bad.text
                ),
                detail,
                tone: PanelTone::Red,
                button: BannerButton::Settings,
            });
        }
        let github = self.header.github.as_ref()?;
        Some(self.github_banner(github))
    }

    fn github_banner(&self, github: &GithubIssue) -> PanelBanner {
        let list_of = if github.every {
            "every repo".to_string()
        } else {
            github.repos.join(", ")
        };
        let at = |secs: Option<i64>| secs.map(|at| clock::when(at, self.now));
        let mut said = match github.kind {
            GithubKind::Offline => {
                let hosts = if github.hosts.is_empty() {
                    "GitHub".to_string()
                } else {
                    github.hosts.join(", ")
                };
                let since = at(github.since).map_or(String::new(), |when| format!(" since {when}"));
                let computer = prw_types::System::current().this_computer();
                format!("Can't reach {hosts} from {computer}{since} · check the VPN or the network")
            }
            GithubKind::Auth => format!("GitHub is not signed in for {list_of}"),
            GithubKind::Down => format!("GitHub down for {list_of}"),
            GithubKind::Slow => format!("GitHub is slow for {list_of}"),
            GithubKind::Rate => match at(github.until) {
                Some(when) => {
                    format!("GitHub's rate limit used up for {list_of} · checks go on at {when}")
                }
                None => format!(
                    "GitHub's rate limit used up for {list_of} · the checks go on once it resets"
                ),
            },
            GithubKind::Pause => match at(github.until) {
                Some(when) => {
                    format!("GitHub asks for a pause for {list_of} · checks go on at {when}")
                }
                None => format!("GitHub asks for a pause for {list_of}"),
            },
            GithubKind::Repo => format!("{list_of}: repo not found or no access"),
            GithubKind::Error => format!("GitHub error in {list_of}"),
        };
        if let Some(when) = at(github.as_of) {
            let _ = write!(said, " · cards as of {when}");
        }
        let amber = matches!(
            github.kind,
            GithubKind::Down
                | GithubKind::Offline
                | GithubKind::Rate
                | GithubKind::Pause
                | GithubKind::Slow
        );
        PanelBanner {
            text: said,
            detail: github.detail.clone(),
            tone: if amber {
                PanelTone::Amber
            } else {
                PanelTone::Red
            },
            button: BannerButton::None,
        }
    }

    pub fn check_typed(&self) -> PanelCheck {
        let watcher = &self.header.watcher;
        let round = &watcher.steps;
        let rows = list(&round["steps"]);
        let started = clock::parse(text(&round["startedAt"]));
        let ended = clock::parse(text(&round["endedAt"]));
        let live = watcher.checking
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
        let watcher = &self.header.watcher;
        let round = &watcher.steps;
        if watcher.off_since.is_some() {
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
        let after = watcher.after_hours.as_ref();
        let every = after.map_or(watcher.interval, |after| after.every);
        if every == 0 {
            return match after.and_then(|after| after.from.as_deref()).unwrap_or("") {
                "" => "Manual: only Check now checks".to_string(),
                from => format!("Manual until {from}"),
            };
        }
        let next = watcher
            .paused
            .as_ref()
            .and_then(|paused| paused.next)
            .or_else(|| {
                if let Some(after) = after {
                    after.next
                } else {
                    watcher.last_end.map(|end| end + every)
                }
            });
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
