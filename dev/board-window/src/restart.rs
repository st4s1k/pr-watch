// Restart to update (the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or
// whatever"): the "Update" item beside Live (flat like Status and Week, 2026-11-05: "B flat item") once the clone's main has newer program code than this window was built from
// (stamp.rs; slow.rs checks after each fetch). Pressing it runs `prw-dev restart <x,y,w,h>`, which builds and opens
// the new window at this one's size and place; an OK answer closes this window, a failed build is a line in
// Notifications and the button shows again. It also runs by itself, once per window, when no popup is open (due);
// the button is the retry, so a broken build never loops (the item, 2026-11-01: the app restarts itself on new code).
use crate::icons::Icon;
use crate::run::{cmd, Then};
use crate::stamp::Stamp;
use crate::theme::{regular, ACCENT, BODY, TEXT3};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, pos2, vec2, Pos2, RichText, Ui, Vec2, ViewportCommand};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The commit this program was built from (build.rs); none when git could not say
pub const BUILT: Option<&str> = option_env!("BOARD_COMMIT");

/// Whether main, in the clone of the tools folder `tools`, has newer program code than this program
pub fn newer(tools: &Path) -> bool {
    Stamp::older(&tools.join("board-window"), BUILT)
}

/// What the window knows of its restart
#[derive(Default)]
pub struct Restart {
    pub newer: Arc<AtomicBool>, // set by slow.rs after each fetch
    pub building: bool,         // the press is out, the build runs
    pub closed: bool,           // the build was good: this window was told to close
    pub tried: bool,            // the restart already ran by itself once in this window
}

/// Whether the restart starts by itself now: newer code, nothing under way or tried, no popup open
pub fn due(newer: bool, r: &Restart, popup_open: bool) -> bool {
    newer && !r.building && !r.closed && !r.tried && !popup_open
}

/// The item, left of Live: greyed "Building…" while the build runs, else "Update" in the accent colour when main is newer
pub fn button(ui: &mut Ui, b: &mut Board) {
    let newer = b.restart.newer.load(Ordering::Relaxed);
    if due(newer, &b.restart, egui::Popup::is_any_open(ui.ctx())) {
        b.restart.tried = true;
        begin(ui, b);
    } else if b.restart.building {
        ui.add_enabled_ui(false, |ui| face(ui, "Building…", TEXT3));
    } else if newer && face(ui, "Update", ACCENT).clicked() {
        begin(ui, b);
        b.presses.push("Restart to update".into());
    }
}

/// The flat item: its icon and words in `colour`, the frame and the tip only under the pointer
fn face(ui: &mut Ui, words: &str, colour: egui::Color32) -> egui::Response {
    ui.add_space(4.0);
    let r = ui.add(
        egui::Button::image_and_text(Icon::Restart.image(16.0, colour), RichText::new(words).color(colour))
            .image_tint_follows_text_color(true)
            .frame_when_inactive(false),
    );
    ui.add_space(4.0);
    r.on_hover_text("Restarts the devboard on the newest code, at this size and place.")
}

/// Starts the restart: `prw-dev restart <x,y,w,h>`, the answer comes back as Then::Restart
fn begin(ui: &Ui, b: &mut Board) {
    b.restart.building = true;
    let mut words = vec!["prw-dev", "restart"];
    let at = place(ui.ctx());
    words.extend(at.as_deref());
    b.run("Restart to update", cmd(&words), Then::Restart);
}

/// How wide the item is drawn now: none while it does not show (the header's fit counts on it); "Building…" is the
/// wider of its two faces, so the room holds when the press turns one into the other
pub fn width(ctx: &egui::Context, b: &Board) -> f32 {
    if !b.restart.building && !b.restart.newer.load(Ordering::Relaxed) {
        return 0.0;
    }
    let s = ctx.global_style().spacing.clone();
    Widths::text(ctx, "Building…", regular(BODY)) + 16.0 + s.icon_spacing + 2.0 * s.button_padding.x + 8.0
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

/// Builds the program quietly, with no restart and no note, when main's newest program commit is not the one `last`
/// built: a commit of only dev commands (stamp.rs COMMAND_ONLY) leaves the window as it is, but the hooks and `prw-dev
/// run` need the new program. A window with newer code builds by its restart. `last` is kept even when the build fails,
/// so a broken build is not repeated every fetch; the build's error comes back once
pub fn rebuild(crate_dir: &Path, window_newer: bool, last: &mut Option<String>, build: impl FnOnce() -> Result<(), crate::Error>) -> Option<String> {
    let main = Stamp::newest_program(crate_dir, "main").filter(|m| !window_newer && last.as_ref() != Some(m))?;
    *last = Some(main);
    build().err().map(|said| crate::cmds::restart::Relaunch::last_error(&said.to_string()))
}
