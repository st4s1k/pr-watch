use crate::prw::Prw;
use crate::reading::Reading as PollReading;
use crate::reviews::Reviews;
pub use prw_answers::did::{
    DidPanel, DidPart, DidPicker, DidResult, DidRow, DidRun, DidStep, StepState,
};
use prw_types::prkey::{PrKey, PrNumber};
use std::sync::mpsc::Receiver;

pub const NOW: &str = "now";

pub struct DidView {
    pub repo: String,
    pub number: PrNumber,
    pub panel: DidPanel,
    live: Option<DidPanel>,
    pub runs: Vec<DidRun>,
    pub at: String,
    pub picked: usize,
    pub failed: Option<String>,
    listing: Option<Listing>,
    choosing: Option<(String, Receiver<Result<DidPanel, String>>)>,
}

struct Listing {
    answer: Receiver<Result<DidPicker, String>>,
    shows_pick: bool,
}

impl DidView {
    pub fn open(prw: &dyn Prw, pr: &PrKey, panel: DidPanel) -> DidView {
        let listing = Some(Listing {
            answer: prw.did_runs(pr.clone()),
            shows_pick: !panel.running,
        });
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
            self.choosing = None;
            if let Some(live) = self.live.clone() {
                self.show(live, NOW);
            }
            return;
        }
        let pr = self.repo.parse().map_or_else(
            |_| PrKey::empty(self.number),
            |name| PrKey::new(name, self.number),
        );
        self.choosing = Some((at.to_string(), prw.did_panel(pr, at.to_string())));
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
                self.listing = Some(Listing {
                    answer: prw.did_runs(pr),
                    shows_pick: false,
                });
            }
        }
    }

    fn nothing_to_stay_on(&self) -> bool {
        self.live.is_none() && self.choosing.is_none() && (self.at == NOW || self.at.is_empty())
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(listing) = &self.listing {
            if let Some(outcome) = PollReading::recv(&listing.answer, "Reading the runs") {
                let moves = listing.shows_pick || self.nothing_to_stay_on();
                self.listing = None;
                match outcome {
                    Ok(picker) => {
                        self.runs = picker.runs;
                        let target = picker.pick.filter(|_| moves);
                        if let Some(target) = target.filter(|target| *target != self.panel.at) {
                            self.choose(prw, &target);
                        }
                    }
                    Err(why) => self.failed = (!why.is_empty()).then_some(why),
                }
            }
        }
        if let Some((at, receiver)) = &self.choosing {
            if let Some(outcome) = PollReading::recv(receiver, "Reading the run") {
                let at = at.clone();
                self.choosing = None;
                match outcome {
                    Ok(panel) => self.show(panel, &at),
                    Err(why) => self.failed = Some(why),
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
}
