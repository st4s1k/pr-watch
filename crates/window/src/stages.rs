use crate::prw::Prw;
use crate::reading::Reading as PollReading;
use eframe::egui::Vec2;
use num_traits::ToPrimitive;
pub use prw_answers::stages::{
    ArrowLabel, ArrowMark, BoxMark, Frame, GoRow, Kind, LegendItem, LegendMark, MapArrow, MapBox,
    Picture, Piece, PrLink, StageRow, StagesAnswer, SubMark, SubRow, REVIEW, TICKET,
};
use prw_ui::theme;
use std::collections::HashSet;
use std::sync::mpsc::Receiver;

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
        let Some(result) = PollReading::recv(receiver, "Reading Stages") else {
            return;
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
