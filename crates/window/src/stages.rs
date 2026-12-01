use crate::prw::Prw;
use eframe::egui::Vec2;
use num_traits::ToPrimitive;
use prw_ui::theme;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

pub const TICKET: &str = "ticket:";

pub const REVIEW: &str = "review:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Pr,
    Ticket,
    Story,
    Review,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub t: String,
    pub b: bool,
    pub tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StageRow {
    pub key: String,
    pub label: String,
    pub words: String,
    pub time: String,
    pub since: String,
    pub detail: String,
    pub ids: Vec<String>,
    pub links: Vec<PrLink>,
    pub rounds: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GoRow {
    pub label: String,
    pub who: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PrLink {
    pub pr: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubMark {
    Done,
    Run,
    Waits,
    #[default]
    Ring,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SubRow {
    pub key: String,
    pub title: String,
    pub label: String,
    pub since: String,
    pub mark: SubMark,
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LegendItem {
    pub mark: LegendMark,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendMark {
    Done,
    Waits,
    Run,
    Go,
    Holds,
    #[default]
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoxMark {
    #[default]
    Plain,
    Holds,
    Done,
    Now,
    Go,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowMark {
    #[default]
    Plain,
    Done,
    Go,
    Off,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MapBox {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub title: String,
    pub owner: Option<String>,
    pub notes: Vec<String>,
    pub kind: String,
    pub dashed: bool,
    pub end: bool,
    pub mark: BoxMark,
    pub keys: Vec<String>,
    pub say: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ArrowLabel {
    pub x: f32,
    pub y: f32,
    pub anchor: String,
    pub lines: Vec<String>,
    pub rotated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MapArrow {
    pub points: Vec<[f32; 2]>,
    pub moves: Vec<String>,
    pub label: Option<ArrowLabel>,
    pub mark: ArrowMark,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub view: [f32; 4],
    pub groups: Vec<Frame>,
    pub starts: Vec<[f32; 2]>,
    pub boxes: Vec<MapBox>,
    pub arrows: Vec<MapArrow>,
    pub tone: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StagesAnswer {
    pub kind: Kind,
    pub sub: String,
    pub key: String,
    pub line: Vec<Piece>,
    pub kept: String,
    pub note: String,
    pub tone: String,
    pub done: Vec<StageRow>,
    pub now: Option<StageRow>,
    pub to_go: Vec<GoRow>,
    pub subtasks: Vec<SubRow>,
    pub prs: Vec<PrLink>,
    pub picture: Picture,
    pub legend: Vec<LegendItem>,
}

impl StagesAnswer {
    pub fn parse(body: &str) -> Result<StagesAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub level: f32,
    pub pan: Vec2,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom {
            level: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

impl Zoom {
    pub fn fit(&mut self) {
        *self = Zoom::default();
    }

    pub fn by(&mut self, factor: f32) {
        self.level = (self.level * factor).clamp(1.0, theme::ZOOM_MAX);
        if self.level <= 1.0 {
            self.pan = Vec2::ZERO;
        }
    }

    pub fn percent(&self) -> u32 {
        (self.level * 100.0).round().to_u32().unwrap_or_default()
    }
}

type Reading = Receiver<Result<StagesAnswer, String>>;

pub struct StagesView {
    pub key: String,
    pub trail: Vec<String>,
    pub answer: Option<StagesAnswer>,
    pub failed: Option<String>,
    pub shown: HashSet<String>,
    pub zoom: Zoom,
    reading: Option<Reading>,
}

impl StagesView {
    pub fn open(prw: &dyn Prw, key: String) -> StagesView {
        let reading = Some(prw.stages(key.clone()));
        StagesView {
            key,
            trail: Vec::new(),
            answer: None,
            failed: None,
            shown: HashSet::new(),
            zoom: Zoom::default(),
            reading,
        }
    }

    pub fn go(&mut self, prw: &dyn Prw, key: String) {
        self.trail.push(std::mem::take(&mut self.key));
        self.load(prw, key);
    }

    pub fn pick(&mut self, prw: &dyn Prw, key: String) {
        self.load(prw, key);
    }

    pub fn back(&mut self, prw: &dyn Prw) {
        if let Some(key) = self.trail.pop() {
            self.load(prw, key);
        }
    }

    pub fn back_name(&self) -> Option<String> {
        self.trail.last().map(|key| {
            let name = key.trim_start_matches(TICKET);
            name.trim_start_matches(REVIEW).replace('#', " #")
        })
    }

    fn load(&mut self, prw: &dyn Prw, key: String) {
        self.reading = Some(prw.stages(key.clone()));
        self.key = key;
        self.answer = None;
        self.failed = None;
        self.shown.clear();
        self.zoom.fit();
    }

    pub fn poll(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Reading Stages ended without an answer".into()),
        };
        self.reading = None;
        match result {
            Ok(answer) => {
                self.answer = Some(answer);
                self.failed = None;
            }
            Err(why) => self.failed = Some(why),
        }
    }

    pub fn flip(&mut self, key: &str) {
        if !self.shown.remove(key) {
            self.shown.insert(key.to_string());
        }
    }

    pub fn reveal(&mut self, box_id: &str) {
        let Some(answer) = &self.answer else {
            return;
        };
        let row = answer
            .done
            .iter()
            .chain(&answer.now)
            .find(|row| row.ids.iter().any(|id| id == box_id));
        if let Some(row) = row {
            self.shown.insert(row.key.clone());
        }
    }
}
