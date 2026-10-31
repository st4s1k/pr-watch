// Restart to update (the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or
// whatever"): the button beside Live once the clone's main has newer program code than this window was built from
// (stamp.rs; slow.rs checks after each fetch). Pressing it runs `board-window restart <x,y,w,h>`, which builds and opens
// the new window at this one's size and place; an OK answer closes this window, a failed build is a line in
// Notifications and the button shows again.
use crate::controls::{action_button, Kind};
use crate::icons::Icon;
use crate::run::{cmd, Then};
use crate::stamp;
use crate::theme::{regular, BODY};
use crate::widths;
use crate::Board;
use eframe::egui::{self, pos2, vec2, Pos2, Ui, Vec2, ViewportCommand};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The commit this program was built from (build.rs); none when git could not say
pub const BUILT: Option<&str> = option_env!("BOARD_COMMIT");

/// Whether main, in the clone of the tools folder `tools`, has newer program code than this program
pub fn newer(tools: &Path) -> bool {
    stamp::older(&tools.join("board-window"), BUILT)
}

/// What the window knows of its restart
#[derive(Default)]
pub struct Restart {
    pub newer: Arc<AtomicBool>, // set by slow.rs after each fetch
    pub building: bool,         // the press is out, the build runs
    pub closed: bool,           // the build was good: this window was told to close
}

/// The button, left of Live: greyed "Building…" while the build runs, else "Restart to update" when main is newer
pub fn button(ui: &mut Ui, b: &mut Board) {
    if b.restart.building {
        ui.add_enabled_ui(false, |ui| action_button(ui, Icon::Restart, "Building…", "", Kind::Plain));
    } else if b.restart.newer.load(Ordering::Relaxed)
        && action_button(ui, Icon::Restart, "Restart to update", "", Kind::Plain).clicked()
    {
        b.restart.building = true;
        let mut words = vec!["board-window", "restart"];
        let at = place(ui.ctx());
        words.extend(at.as_deref());
        b.run("Restart to update", cmd(&words), Then::Restart);
        b.presses.push("Restart to update".into());
    }
}

/// How wide the button is drawn now: none while it does not show (the header's fit counts on it)
pub fn width(ctx: &egui::Context, b: &Board) -> f32 {
    let words = if b.restart.building {
        "Building…"
    } else if b.restart.newer.load(Ordering::Relaxed) {
        "Restart to update"
    } else {
        return 0.0;
    };
    let s = ctx.global_style().spacing.clone();
    widths::width(ctx, words, regular(BODY)) + 16.0 + s.icon_spacing + 2.0 * s.button_padding.x
}

/// This window's place and size as "x,y,w,h", rounded; none while egui does not know them
fn place(ctx: &egui::Context) -> Option<String> {
    ctx.input(|i| {
        let v = i.viewport();
        let (outer, inner) = (v.outer_rect?, v.inner_rect?);
        Some(format!(
            "{},{},{},{}",
            outer.min.x.round(),
            outer.min.y.round(),
            inner.width().round(),
            inner.height().round()
        ))
    })
}

/// The place a restart hands over ("x,y,w,h"): the position and the size; none if the words do not read
pub fn handed(word: Option<&str>) -> Option<(Pos2, Vec2)> {
    let n: Vec<f32> = word?.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    (n.len() == 4).then(|| (pos2(n[0], n[1]), vec2(n[2], n[3])))
}

/// The restart's answer: the build ended; a good one closes this window
pub fn answered(b: &mut Board, ok: bool) {
    b.restart.building = false;
    if ok {
        b.restart.closed = true;
        if let Some(ctx) = b.ctx.lock().unwrap().as_ref() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

/// Removes the pid file, but only while it holds `own`: the new window has written its own by then
pub fn let_go(pid_file: &Path, own: u32) {
    let holds = std::fs::read_to_string(pid_file).is_ok_and(|p| p.trim() == own.to_string());
    if holds {
        let _ = std::fs::remove_file(pid_file);
    }
}
