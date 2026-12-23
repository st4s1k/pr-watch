use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewSide {
    Prs,
    Mine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackgroundRuns {
    pub prs: Vec<String>,
    pub mine: Vec<String>,
}

impl BackgroundRuns {
    pub fn for_side(&self, side: ReviewSide) -> &[String] {
        match side {
            ReviewSide::Prs => &self.prs,
            ReviewSide::Mine => &self.mine,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackgroundAtOnce {
    pub prs: u32,
    pub mine: u32,
}

impl BackgroundAtOnce {
    pub fn for_side(&self, side: ReviewSide) -> u32 {
        match side {
            ReviewSide::Prs => self.prs,
            ReviewSide::Mine => self.mine,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackgroundState {
    pub active: bool,
    pub asks: bool,
    pub why: Option<String>,
    pub running: Vec<String>,
    pub runs: BackgroundRuns,
    pub at_once: BackgroundAtOnce,
    pub at_once_most: u32,
}

impl BackgroundState {
    pub fn json(&self) -> Value {
        json!({
            "active": self.active,
            "asks": self.asks,
            "wanted": self.active,
            "failing": Value::Null,
            "held": {},
            "why": self.why,
            "running": self.running,
            "runs": {"prs": self.runs.prs, "mine": self.runs.mine},
            "atOnce": {"mine": self.at_once.mine, "prs": self.at_once.prs},
            "atOnceMost": self.at_once_most,
        })
    }
}
