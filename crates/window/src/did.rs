// What the review did: the wire types of a pass's panel (`prw_cards::Did`, carried by a PR reviews card as `did` and by
// `GET /api/did` for each run of a PR) and the state of the panel open in its dialog: the pass shown, the PR's other runs for the
// picker, and the step picked. `prw` words everything; the window keeps what is open and which run is picked.
use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// A piece of the words of a row: the words, or code in `like this`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidPart {
    pub t: String,
    pub code: bool,
}

/// One thing the pass did under a step: what, why, how often, and whether it is the app's own bookkeeping.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidRow {
    #[serde(deserialize_with = "null_default")]
    pub what: Vec<DidPart>,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    /// "×3", empty for a row that was done once.
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub book: bool,
}

/// How a step stands.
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

/// One step of the pass: its name, what it does (why, when skipped), its actions and the rows it recorded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidStep {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub state: StepState,
    #[serde(deserialize_with = "null_default")]
    pub says: String,
    /// "12 actions", empty when none were counted.
    #[serde(deserialize_with = "null_default")]
    pub count: String,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<DidRow>,
    /// Why there is no row, empty when there are some.
    #[serde(deserialize_with = "null_default")]
    pub empty: String,
}

/// How the review came out: its words and the tone they take (`green`, `amber` or `red`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidResult {
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub words: String,
}

/// A pass as the panel shows it, worded by `prw`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidPanel {
    /// The PR, `repo#number`.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    /// The pass has not ended.
    #[serde(deserialize_with = "null_default")]
    pub running: bool,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    /// "review of 9c5502d · yesterday 20:10 · 6 min", empty while the pass runs.
    #[serde(deserialize_with = "null_default")]
    pub head: String,
    /// When the pass ended, as `prw` stamps it: the run's name in the picker.
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    /// "6 steps done", "2 skipped", "61 actions".
    #[serde(deserialize_with = "null_default")]
    pub summary: Vec<String>,
    pub result: Option<DidResult>,
    #[serde(deserialize_with = "null_default")]
    pub steps: Vec<DidStep>,
    /// The step the panel opens on.
    #[serde(deserialize_with = "null_default")]
    pub first: usize,
    /// Says so when no step was kept.
    #[serde(deserialize_with = "null_default")]
    pub none: String,
}

/// A run of the PR in the picker: when it ended (its name), its words and the tone they take.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DidRun {
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    /// `amber` with findings, else empty.
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(deserialize_with = "null_default")]
    pub findings: u32,
}

/// What `GET /api/did?repo=&pr=` answers: the PR's runs, newest first, and the one to show while none runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct Picker {
    #[serde(deserialize_with = "null_default")]
    runs: Vec<DidRun>,
    pick: Option<String>,
}

/// The pick of the run a live pass stands for.
pub const NOW: &str = "now";

type Reading = Receiver<Told>;

/// The panel open in its dialog. The pass is read from the card when it opens; the PR's runs are read once for the picker, and
/// a run picked is read when it is.
pub struct DidView {
    pub repo: String,
    pub number: u32,
    /// The pass shown.
    pub panel: DidPanel,
    /// The pass that runs now, kept while one does, so that the picker can come back to it.
    live: Option<DidPanel>,
    /// The PR's runs, newest first.
    pub runs: Vec<DidRun>,
    /// The run shown: `NOW` for the pass that runs, else a run's `at`.
    pub at: String,
    /// The step picked.
    pub picked: usize,
    /// Why a run could not be read.
    pub failed: Option<String>,
    listing: Option<Reading>,
    choosing: Option<(String, Reading)>,
}

impl DidView {
    /// Opens the panel of a card's pass and reads the PR's runs.
    pub fn open(prw: &dyn Prw, repo: String, number: u32, panel: DidPanel) -> DidView {
        let listing = Some(prw.tool_read(Self::path(&repo, number, None)));
        DidView {
            at: if panel.running {
                NOW.into()
            } else {
                panel.at.clone()
            },
            picked: panel.first,
            live: panel.running.then(|| panel.clone()),
            panel,
            repo,
            number,
            runs: Vec::new(),
            failed: None,
            listing,
            choosing: None,
        }
    }

    fn path(repo: &str, number: u32, at: Option<&str>) -> String {
        match at {
            Some(at) => format!("/api/did?repo={repo}&pr={number}&at={at}"),
            None => format!("/api/did?repo={repo}&pr={number}"),
        }
    }

    /// The picker stands once the PR has a run or a pass runs now.
    pub fn picks(&self) -> bool {
        !self.runs.is_empty() || self.live.is_some()
    }

    /// The choices of the picker: the pass that runs, then each run, newest first.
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

    /// Whether the run shown has findings, for the picker's tone.
    pub fn amber(&self) -> bool {
        self.runs
            .iter()
            .any(|run| run.at == self.at && run.tone == "amber")
    }

    /// Shows the run `at` (`NOW` for the pass that runs); a run is read first.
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
        self.choosing = Some((
            at.to_string(),
            prw.tool_read(Self::path(&self.repo, self.number, Some(at))),
        ));
    }

    fn show(&mut self, panel: DidPanel, at: &str) {
        self.picked = panel.first;
        self.panel = panel;
        self.at = at.to_string();
        self.failed = None;
    }

    /// Picks a step: its rows show.
    pub fn pick(&mut self, step: usize) {
        self.picked = step.min(self.panel.steps.len().saturating_sub(1));
    }

    /// The card's pass as it is now, while the pass that runs is shown: its steps follow it. A pass that ended leaves the run
    /// shown and reads the PR's runs again.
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
                self.listing = Some(prw.tool_read(Self::path(&self.repo, self.number, None)));
            }
        }
    }

    /// Whether a read is in flight.
    pub fn is_reading(&self) -> bool {
        self.listing.is_some() || self.choosing.is_some()
    }

    /// Takes the answers that have come. The runs show in the picker, and a pass that is not shown yet is chosen as the page
    /// does: the one `prw` picked.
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

    fn took(receiver: &Reading) -> Option<Told> {
        match receiver.try_recv() {
            Ok(told) => Some(told),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Told::failed(
                "Reading the run ended without an answer".into(),
            )),
        }
    }
}
