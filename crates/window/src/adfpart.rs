use eframe::egui::{vec2, Vec2};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct AdfPicture {
    pub id: String,
    pub name: String,
    pub size: Option<Vec2>,
}

impl AdfPicture {
    pub fn of(node: &Value) -> Self {
        let attrs = &node["attrs"];
        let side = |name: &str| {
            f32::deserialize(&attrs[name])
                .ok()
                .filter(|long| *long > 0.0)
        };
        Self {
            id: attrs["id"].as_str().unwrap_or_default().to_string(),
            name: attrs["alt"].as_str().unwrap_or_default().to_string(),
            size: side("width").zip(side("height")).map(|(w, h)| vec2(w, h)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub markdown: String,
    pub pictures: Vec<AdfPicture>,
}
