#[macro_export]
macro_rules! profile_fn {
    () => {
        #[cfg(feature = "dev")]
        ::puffin::profile_function!();
    };
}

#[cfg(feature = "dev")]
use crate::profilecost::Cost;
#[cfg(feature = "dev")]
use eframe::egui::{Context, Grid, Key, Modifiers, ScrollArea, Window};
#[cfg(feature = "dev")]
use prw_ui::widgets;
#[cfg(feature = "dev")]
use puffin::{FrameView, GlobalFrameView, GlobalProfiler, ScopeCollection};
#[cfg(feature = "dev")]
use std::fs::File;
#[cfg(feature = "dev")]
use std::io::{BufReader, BufWriter, Write};
#[cfg(feature = "dev")]
use std::path::PathBuf;

#[cfg(feature = "dev")]
const SHOWN: usize = 20;
#[cfg(feature = "dev")]
const LIVE_FRAMES: usize = 120;
#[cfg(feature = "dev")]
const MAGIC: &[u8; 4] = b"PUF0";

#[cfg(feature = "dev")]
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Frame(String),
}

#[cfg(feature = "dev")]
pub struct Profiler {
    view: GlobalFrameView,
    open: bool,
    file: PathBuf,
    loaded: Option<FrameView>,
    said: String,
}

#[cfg(feature = "dev")]
#[derive(Default)]
struct Pressed {
    save: bool,
    load: bool,
    live: bool,
}

#[cfg(feature = "dev")]
impl Profiler {
    pub fn new(file: PathBuf) -> Self {
        puffin::set_scopes_on(false);
        Profiler {
            view: GlobalFrameView::default(),
            open: false,
            file,
            loaded: None,
            said: String::new(),
        }
    }

    pub fn new_frame(&self) {
        if puffin::are_scopes_on() {
            GlobalProfiler::lock().new_frame();
        }
    }

    pub fn press(&mut self, ctx: &Context) {
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F12)) {
            self.toggle();
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        puffin::set_scopes_on(self.open);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    pub fn frames(&self) -> usize {
        self.shown(|view| view.recent_frames().count())
    }

    pub fn counted(&self) -> usize {
        self.frames().min(LIVE_FRAMES)
    }

    pub fn costs(&self, last: usize) -> Vec<Cost> {
        self.shown(|view| Cost::of(view.latest_frames(last), view.scope_collection()))
    }

    pub fn save(&mut self) {
        let wrote = File::create(&self.file)
            .map_err(SaveError::from)
            .and_then(|file| self.save_to(file));
        self.said = match wrote {
            Ok(()) => format!("Saved to {}", self.file.display()),
            Err(why) => format!("Not saved: {why}"),
        };
    }

    pub fn save_to(&self, sink: impl Write) -> Result<(), SaveError> {
        let mut sink = BufWriter::new(sink);
        Self::write_frames(&self.view.lock(), &mut sink)?;
        Ok(sink.flush()?)
    }

    fn write_frames(view: &FrameView, sink: &mut impl Write) -> Result<(), SaveError> {
        sink.write_all(MAGIC)?;
        let none = ScopeCollection::default();
        for (at, frame) in view.all_uniq().enumerate() {
            let scopes = if at == 0 {
                view.scope_collection()
            } else {
                &none
            };
            frame
                .write_into(Some(scopes), sink)
                .map_err(|err| SaveError::Frame(err.to_string()))?;
        }
        Ok(())
    }

    pub fn load(&mut self) {
        let read = File::open(&self.file)
            .map_err(|err| err.to_string())
            .and_then(|file| {
                FrameView::read(&mut BufReader::new(file)).map_err(|err| err.to_string())
            });
        match read {
            Ok(view) => {
                self.said = format!("Read {}", self.file.display());
                self.loaded = Some(view);
            }
            Err(why) => self.said = format!("Not read: {why}"),
        }
    }

    pub fn show(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        crate::profile_fn!();
        let counted = self.counted();
        let rows = self.costs(counted);
        let mut open = self.open;
        let pressed = Window::new("Profiler")
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| {
                let mut pressed = Pressed::default();
                ui.horizontal(|ui| {
                    pressed.save = widgets::main_button(ui, "Save").clicked();
                    pressed.load = widgets::main_button(ui, "Load").clicked();
                    if self.loaded.is_some() {
                        pressed.live = widgets::main_button(ui, "Live").clicked();
                    }
                });
                ui.label(&self.said);
                ui.label(format!(
                    "Self time of the scopes, added up over the last {counted} frames"
                ));
                ScrollArea::vertical().show(ui, |ui| {
                    Grid::new("profiler-costs").striped(true).show(ui, |ui| {
                        for cost in rows.iter().take(SHOWN) {
                            ui.label(&cost.name);
                            ui.label(&cost.place);
                            ui.label(format!("{} calls", cost.calls));
                            ui.label(format!("{:.3} ms", cost.ms()));
                            ui.end_row();
                        }
                    });
                });
                pressed
            })
            .and_then(|shown| shown.inner)
            .unwrap_or_default();
        self.open = open;
        if !self.open {
            puffin::set_scopes_on(false);
        }
        if pressed.save {
            self.save();
        }
        if pressed.load {
            self.load();
        }
        if pressed.live {
            self.loaded = None;
        }
    }

    fn shown<T>(&self, read: impl FnOnce(&FrameView) -> T) -> T {
        match &self.loaded {
            Some(view) => read(view),
            None => read(&self.view.lock()),
        }
    }
}
