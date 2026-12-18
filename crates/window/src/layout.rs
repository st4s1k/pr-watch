use crate::folds::Folds;
use crate::framelayout::FrameLayout;
use crate::keptframe::KeptFrame;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Kept {
    #[serde(default)]
    folds: Folds,
}

pub trait LayoutStore: Send + Sync {
    fn read(&self) -> Option<String>;
    fn write(&self, json: String);
}

pub struct MemLayoutStore;

impl LayoutStore for MemLayoutStore {
    fn read(&self) -> Option<String> {
        None
    }

    fn write(&self, _json: String) {}
}

pub struct Layout {
    store: Box<dyn LayoutStore>,
    kept: Option<(FrameLayout, Folds)>,
}

impl Layout {
    fn frame_of(json: &str) -> Option<FrameLayout> {
        serde_json::from_str::<KeptFrame>(json)
            .ok()
            .map(KeptFrame::into_frame)
    }

    pub fn open(store: Box<dyn LayoutStore>) -> (Layout, FrameLayout, Folds) {
        let text = store.read();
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
        let mut layout = Layout { store, kept: None };
        let frame = if let Some(mut frame) = read_frame {
            frame.normalize();
            let now = Self::value(&frame, &folds);
            if raw.as_ref() == Some(&now) {
                layout.kept = Some((frame.clone(), folds.clone()));
            } else {
                layout.keep(&frame, &folds);
            }
            frame
        } else {
            let frame = FrameLayout::default();
            layout.keep(&frame, &folds);
            frame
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
        self.store.write(Self::value(frame, folds).to_string());
        self.kept = Some((frame.clone(), folds.clone()));
    }
}
