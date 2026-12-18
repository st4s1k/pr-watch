use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::reading::Reading as PollReading;
use crate::reviews::Reviews;
use serde::Deserialize;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidPart {
    pub t: String,
    pub code: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidRow {
    #[serde(deserialize_with = "null_default")]
    pub what: Vec<DidPart>,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub book: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    Done,
    Working,
    Skipped,
    #[default]
    #[serde(other)]
    Waiting,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: StepState,
    #[serde(deserialize_with = "null_default")]
    pub says: String,
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<DidRow>,
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidResult {
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidPanel {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub running: bool,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub head: String,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub summary: Vec<String>,
    pub result: Option<DidResult>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<DidStep>,
    #[serde(deserialize_with = "null_default")]
    pub first: usize,
    #[serde(deserialize_with = "null_default")]
    pub none: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidRun {
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub findings: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct Picker {
    #[serde(deserialize_with = "null_default")]
    runs: Vec<DidRun>,
    pick: Option<String>,
}

use prw_types::prkey::{PrKey, PrNumber};

pub const NOW: &str = "now";

type Reading = Receiver<Told>;

pub struct DidView {
    pub repo: String,
    pub number: PrNumber,
    pub panel: DidPanel,
    live: Option<DidPanel>,
    pub runs: Vec<DidRun>,
    pub at: String,
    pub picked: usize,
    pub failed: Option<String>,
    listing: Option<Reading>,
    choosing: Option<(String, Reading)>,
}

impl DidView {
    pub fn open(prw: &dyn Prw, pr: &PrKey, panel: DidPanel) -> DidView {
        let listing = Some(prw.tool_read(Self::path(pr, None)));
        DidView {
            at: if panel.running {
                NOW.into()
            } else {
                panel.at.clone()
            },
            picked: panel.first,
            live: panel.running.then(|| panel.clone()),
            panel,
            repo: pr.repo().to_string(),
            number: pr.number(),
            runs: Vec::new(),
            failed: None,
            listing,
            choosing: None,
        }
    }

    fn path(pr: &PrKey, at: Option<&str>) -> String {
        match at {
            Some(at) => format!("/api/did?repo={}&pr={}&at={at}", pr.repo(), pr.number()),
            None => format!("/api/did?repo={}&pr={}", pr.repo(), pr.number()),
        }
    }

    pub fn picks(&self) -> bool {
        !self.runs.is_empty() || self.live.is_some()
    }

    pub fn choices(&self) -> Vec<(String, String, bool)> {
        let live = self
            .live
            .iter()
            .map(|_| (NOW.to_string(), "now \u{b7} running".to_string(), false));
        let runs = self
            .runs
            .iter()
            .map(|run| (run.at.clone(), run.label.clone(), run.tone == "amber"));
        live.chain(runs).collect()
    }

    pub fn amber(&self) -> bool {
        self.runs
            .iter()
            .any(|run| run.at == self.at && run.tone == "amber")
    }

    pub fn choose(&mut self, prw: &dyn Prw, at: &str) {
        if at == self.at && self.choosing.is_none() {
            return;
        }
        if at == NOW {
            if let Some(live) = self.live.clone() {
                self.show(live, NOW);
            }
            return;
        }
        let pr = self.repo.parse().map_or_else(
            |_| PrKey::empty(self.number),
            |name| PrKey::new(name, self.number),
        );
        self.choosing = Some((at.to_string(), prw.tool_read(Self::path(&pr, Some(at)))));
    }

    fn show(&mut self, panel: DidPanel, at: &str) {
        self.picked = panel.first;
        self.panel = panel;
        self.at = at.to_string();
        self.failed = None;
    }

    pub fn pick(&mut self, step: usize) {
        self.picked = step.min(self.panel.steps.len().saturating_sub(1));
    }

    pub fn follow(&mut self, prw: &dyn Prw, fresh: Option<&DidPanel>) {
        if self.live.is_none() {
            return;
        }
        match fresh {
            Some(panel) if panel.running => {
                self.live = Some(panel.clone());
                if self.at == NOW {
                    let kept = self.picked;
                    self.panel = panel.clone();
                    self.picked = kept.min(self.panel.steps.len().saturating_sub(1));
                }
            }
            ended => {
                self.live = None;
                if let (NOW, Some(panel)) = (self.at.as_str(), ended) {
                    let at = panel.at.clone();
                    self.show(panel.clone(), &at);
                }
                let pr = self.repo.parse().map_or_else(
                    |_| PrKey::empty(self.number),
                    |name| PrKey::new(name, self.number),
                );
                self.listing = Some(prw.tool_read(Self::path(&pr, None)));
            }
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.listing {
            if let Some(told) = Self::took(receiver) {
                self.listing = None;
                match told.read::<Picker>("") {
                    Ok(picker) if told.ok => {
                        self.runs = picker.runs;
                        let target = picker.pick.filter(|_| self.live.is_none());
                        if let Some(target) = target.filter(|target| *target != self.panel.at) {
                            self.choose(prw, &target);
                        }
                    }
                    _ => self.failed = Some(told.message()).filter(|why| !why.is_empty()),
                }
            }
        }
        if let Some((at, receiver)) = &self.choosing {
            if let Some(told) = Self::took(receiver) {
                let at = at.clone();
                self.choosing = None;
                match told.read::<DidPanel>("panel") {
                    Ok(panel) if told.ok => self.show(panel, &at),
                    _ => self.failed = Some(told.message()),
                }
            }
        }
    }

    pub fn open_key(
        prw: &dyn Prw,
        repo: &str,
        number: prw_types::PrNumber,
        panel: DidPanel,
    ) -> Self {
        let pr = repo.parse().map_or_else(
            |_| prw_types::PrKey::empty(number),
            |name| prw_types::PrKey::new(name, number),
        );
        Self::open(prw, &pr, panel)
    }

    pub fn follow_reviews(did: &mut Option<Self>, reviews: Option<&Reviews>, prw: &dyn Prw) {
        let (Some(view), Some(reviews)) = (did.as_mut(), reviews) else {
            return;
        };
        let fresh = reviews
            .card_of(&format!("{}#{}", view.repo, view.number))
            .and_then(|card| card.did.as_ref());
        view.follow(prw, fresh);
    }

    fn took(receiver: &Reading) -> Option<Told> {
        PollReading::<Told>::recv_raw(receiver).map(|outcome| {
            outcome.unwrap_or_else(|| Told::failed("Reading the run ended without an answer"))
        })
    }
}
