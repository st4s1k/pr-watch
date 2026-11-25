use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::keptframe::KeptFrame;
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Kept {
    #[serde(default)]
    folds: Folds,
}

pub struct Layout {
    file: PathBuf,
    kept: Option<(FrameLayout, Folds)>,
}

impl Layout {
    fn frame_of(json: &str) -> Option<FrameLayout> {
        serde_json::from_str::<KeptFrame>(json)
            .ok()
            .map(KeptFrame::into_frame)
    }

    pub fn open(file: PathBuf) -> (Layout, FrameLayout, Folds) {
        let text = std::fs::read_to_string(&file).ok();
        let raw = text
            .as_deref()
            .and_then(|json| serde_json::from_str::<Value>(json).ok());
        let folds = raw
            .as_ref()
            .and_then(|_| {
                text.as_deref()
                    .and_then(|json| serde_json::from_str::<Kept>(json).ok())
            })
            .map(|kept| kept.folds)
            .unwrap_or_default();
        let read_frame = raw
            .as_ref()
            .and_then(|_| text.as_deref().and_then(Self::frame_of));
        let mut layout = Layout { file, kept: None };
        let frame = match read_frame {
            Some(mut frame) => {
                frame.normalize();
                let now = Self::value(&frame, &folds);
                if raw.as_ref() == Some(&now) {
                    layout.kept = Some((frame.clone(), folds.clone()));
                } else {
                    layout.keep(&frame, &folds);
                }
                frame
            }
            None => {
                let frame = FrameLayout::default();
                layout.keep(&frame, &folds);
                frame
            }
        };
        (layout, frame, folds)
    }

    fn value(frame: &FrameLayout, folds: &Folds) -> Value {
        let mut value = serde_json::to_value(frame).unwrap_or_default();
        if let Value::Object(fields) = &mut value {
            fields.insert(
                "folds".into(),
                serde_json::to_value(folds).unwrap_or_default(),
            );
        }
        value
    }

    pub fn keep(&mut self, frame: &FrameLayout, folds: &Folds) {
        if self
            .kept
            .as_ref()
            .is_some_and(|(kept, held)| kept == frame && held == folds)
        {
            return;
        }
        if self
            .replace_file(&Self::value(frame, folds).to_string())
            .is_ok()
        {
            self.kept = Some((frame.clone(), folds.clone()));
        }
    }

    fn replace_file(&self, json: &str) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut own = self.file.clone().into_os_string();
        own.push(format!(".{}.tmp", std::process::id()));
        let own = PathBuf::from(own);
        let moved = std::fs::write(&own, json).and_then(|()| std::fs::rename(&own, &self.file));
        if moved.is_err() {
            let _ = std::fs::remove_file(&own);
        }
        moved
    }
}
