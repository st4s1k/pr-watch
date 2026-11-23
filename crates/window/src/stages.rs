// The Stages map's data: the wire types of `GET /api/stages` (a PR's, a ticket's or a story's map, worded by `prw`, with its
// picture as boxes and arrows already lit) and the state of the map open in its dialog: what it was asked, the answer, the
// maps it was opened from, which rows show their detail and how far the picture is zoomed. The window draws what it is
// given; it never works out which box is done or which arrow was taken (`prw-cards`' `Stages` does).
use crate::prw::Prw;
use eframe::egui::Vec2;
use prw_ui::theme;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The key of a ticket's map: `ticket:KEY`; any other key is a PR's, `repo#number`.
pub const TICKET: &str = "ticket:";

/// The key of the map of a teammate's PR you review: `review:repo#number`.
pub const REVIEW: &str = "review:";

/// What a map is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Pr,
    Ticket,
    Story,
    /// A teammate's PR you review: its ten states.
    Review,
}

/// A piece of the line under the head: its words, bold or not, and the tone it is coloured in (`waits`, `run` or `merged`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub t: String,
    pub b: bool,
    pub tone: String,
}

/// A row of Done or Now: what it is, what came of it, when, the detail a press shows, and the boxes of the picture it stands for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StageRow {
    pub key: String,
    pub label: String,
    pub words: String,
    pub time: String,
    /// Now: since when, said as `prw` says a time.
    pub since: String,
    pub detail: String,
    pub ids: Vec<String>,
    /// A ticket's PR open row lists the ticket's PRs, each a map of its own.
    pub links: Vec<PrLink>,
    /// A teammate's PR's Reviewing now: a line for each round, "09:05 · review · reviewed".
    pub rounds: Vec<String>,
}

/// A step still to go and whose move it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GoRow {
    pub label: String,
    pub who: String,
}

/// A PR of the ticket: its key (`repo#number`) and where it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PrLink {
    pub pr: String,
    pub label: String,
}

/// How a subtask stands, as its row marks it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubMark {
    Done,
    Run,
    Waits,
    #[default]
    Ring,
}

/// A story's subtask: its row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SubRow {
    pub key: String,
    pub title: String,
    pub label: String,
    pub since: String,
    pub mark: SubMark,
    /// Its step and since when: "Building since 08:00", or "not started".
    pub words: String,
}

/// A part of the picture's legend: the mark and its words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LegendItem {
    pub mark: LegendMark,
    pub text: String,
}

/// The sign a legend part shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegendMark {
    Done,
    Waits,
    Run,
    Go,
    Holds,
    /// The faint one: it has no sign of its own.
    #[default]
    Off,
}

/// How a box is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoxMark {
    #[default]
    Plain,
    /// A story's box that holds a subtask.
    Holds,
    Done,
    Now,
    Go,
    Off,
}

/// How an arrow is lit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowMark {
    #[default]
    Plain,
    Done,
    Go,
    Off,
}

/// A state's box in the picture's own units.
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
    /// Who moves it: `session`, `app`, `you`, `github` or `stopped`.
    pub kind: String,
    pub dashed: bool,
    pub end: bool,
    pub mark: BoxMark,
    /// A story: the keys of the subtasks in this step, one to a line under the box.
    pub keys: Vec<String>,
    /// What the pointer resting on it says.
    pub say: String,
}

/// An arrow's words: where they stand, which way they run and their lines.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ArrowLabel {
    pub x: f32,
    pub y: f32,
    /// `start`, `middle` or `end`: which side of `x` the words stand.
    pub anchor: String,
    pub lines: Vec<String>,
    /// The words run down a vertical arrow.
    pub rotated: bool,
}

/// A move between two boxes (or a frame): its points, its words, and how it is lit.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MapArrow {
    pub points: Vec<[f32; 2]>,
    pub moves: Vec<String>,
    pub label: Option<ArrowLabel>,
    pub mark: ArrowMark,
}

/// A dashed frame round the states that share a move.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The picture, lit: boxes, arrows, frames and the dots a move from no state starts at.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// What the picture shows: x, y, width and height.
    pub view: [f32; 4],
    pub groups: Vec<Frame>,
    pub starts: Vec<[f32; 2]>,
    pub boxes: Vec<MapBox>,
    pub arrows: Vec<MapArrow>,
    /// The colour of the box it is in: `waits`, `run` or `merged`.
    pub tone: String,
}

/// The whole answer: a map worded for the screen.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StagesAnswer {
    pub kind: Kind,
    /// The line under the head: `KEY · title`, or a PR's ticket and repo.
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

/// How the picture is zoomed and moved in its pane: 1.0 is the fitted size (what the page calls 100 %).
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
    /// Back to the fitted size.
    pub fn fit(&mut self) {
        *self = Zoom::default();
    }

    /// Zooms by `factor`, within the fitted size and `ZOOM_MAX`; the fitted size has nothing to move.
    pub fn by(&mut self, factor: f32) {
        self.level = (self.level * factor).clamp(1.0, theme::ZOOM_MAX);
        if self.level <= 1.0 {
            self.pan = Vec2::ZERO;
        }
    }

    pub fn percent(&self) -> u32 {
        (self.level * 100.0).round() as u32
    }
}

type Reading = Receiver<Result<StagesAnswer, String>>;

/// The map open in its dialog. It is read when opened and when another map is picked, never by a timer.
pub struct StagesView {
    /// The map shown: `ticket:KEY` or `repo#number`.
    pub key: String,
    /// The maps it was opened from, the newest last: Back comes to the last.
    pub trail: Vec<String>,
    pub answer: Option<StagesAnswer>,
    pub failed: Option<String>,
    /// The rows whose detail shows, by row key.
    pub shown: HashSet<String>,
    pub zoom: Zoom,
    reading: Option<Reading>,
}

impl StagesView {
    /// Opens the map of `key` and reads it at once.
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

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// Opens `key` from this map: Back comes back to this one.
    pub fn go(&mut self, prw: &dyn Prw, key: String) {
        self.trail.push(std::mem::take(&mut self.key));
        self.load(prw, key);
    }

    /// Shows the map of `key` in place of this one, at the same depth: Back goes where it did.
    pub fn pick(&mut self, prw: &dyn Prw, key: String) {
        self.load(prw, key);
    }

    /// Comes back to the map this one was opened from.
    pub fn back(&mut self, prw: &dyn Prw) {
        if let Some(key) = self.trail.pop() {
            self.load(prw, key);
        }
    }

    /// What the map before this one is called, for the Back button: `ABC-1`, `api #7`; none for the first.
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

    /// Takes the answer when it has come.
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

    /// Opens or closes the detail of the row `key`.
    pub fn flip(&mut self, key: &str) {
        if !self.shown.remove(key) {
            self.shown.insert(key.to_string());
        }
    }

    /// A press on a box shows the row it stands for: the first done row or the now row whose `ids` hold it.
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
