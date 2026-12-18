use eframe::egui;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

#[derive(Default)]
pub struct Newer {
    state: AtomicU8,
    main: OnceLock<String>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl Newer {
    pub fn waking(ctx: Arc<OnceLock<egui::Context>>) -> Self {
        Newer {
            state: AtomicU8::new(0),
            main: OnceLock::new(),
            ctx,
        }
    }

    fn wake(&self) {
        if let Some(ctx) = self.ctx.get() {
            ctx.request_repaint();
        }
    }

    pub fn set(&self, newer: bool) {
        let was = self.state.swap(1 + u8::from(newer), Ordering::Relaxed);
        if was != 1 + u8::from(newer) {
            self.wake();
        }
    }

    pub fn main(&self) -> Option<&str> {
        self.main.get().map(String::as_str)
    }

    pub fn get(&self) -> Option<bool> {
        match self.state.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n == 2),
        }
    }
}

pub fn let_go(pid_file: &Path, own: u32) {
    let holds = std::fs::read_to_string(pid_file).is_ok_and(|p| p.trim() == own.to_string());
    if holds {
        let _ = std::fs::remove_file(pid_file);
    }
}
