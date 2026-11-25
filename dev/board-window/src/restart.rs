// Restart to update (the maintainer, 2026-10-30: "can we have a button on it appear saying to restart or update or
// whatever"): the "Update" item beside Live (flat like Status and Week, 2026-11-05: "B flat item") once the clone's main has newer program code than this window was built from
// (stamp.rs; slow.rs checks after each fetch). Pressing it runs `prw-dev restart <x,y,w,h>`, which builds and opens
// the new window at this one's size and place; an OK answer closes this window, a failed build is a line in
// Notifications and the popup's Update tries again. The item is always there; its popup holds the status, the
// Auto-update switch (sessions.json autoUpdate, on by default) and the Update button. With the switch on the restart also
// runs by itself, once for each time main gets ahead (a fetch that finds it not ahead lets the next one count again, in a window a
// restart opened too), when no popup is open (due); the button works whenever main is newer and is the retry, so a broken build never loops
// (the item, 2026-11-01: the app restarts itself on new code).
use crate::controls;
use crate::icons::Icon;
use crate::run::{cmd, Then};
use crate::stamp::Stamp;
use crate::theme::{regular, ACCENT, BODY, ICON_BOX, RED, SMALL, TEXT2, TEXT3};
use crate::tips::Tips;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, pos2, vec2, Align, Layout, Pos2, RichText, Ui, Vec2, ViewportCommand};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// The commit this program was built from (build.rs); none when git could not say
pub const BUILT: Option<&str> = option_env!("BOARD_COMMIT");

/// Whether main, in the clone of the tools folder `tools`, has newer program code than this program
pub fn newer(tools: &Path) -> bool {
    Stamp::older(&tools.join("board-window"), BUILT)
}

/// Whether main has newer program code, as the last fetch found it; unknown until the first fetch ends
#[derive(Default)]
pub struct Newer {
    state: AtomicU8,
    ctx: Arc<Mutex<Option<egui::Context>>>, // the window's, to draw once the answer changes: an idle window draws nothing else
}

impl Newer {
    /// Wakes the window held in `ctx` (the board's, filled at its first frame) when the answer changes
    pub fn waking(ctx: Arc<Mutex<Option<egui::Context>>>) -> Self {
        Newer {
            state: AtomicU8::new(0),
            ctx,
        }
    }

    /// Kept by slow.rs after each fetch; the window draws again when the answer changed, so `button()` decides the restart
    pub fn set(&self, newer: bool) {
        let was = self.state.swap(1 + u8::from(newer), Ordering::Relaxed);
        if was != 1 + u8::from(newer) {
            if let Some(ctx) = self.ctx.lock().unwrap().as_ref() {
                ctx.request_repaint();
            }
        }
    }

    /// None before the first fetch ended
    pub fn get(&self) -> Option<bool> {
        match self.state.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n == 2),
        }
    }
}

/// What the window knows of its restart
#[derive(Default)]
pub struct Restart {
    pub newer: Arc<Newer>, // set by slow.rs after each fetch
    pub building: bool,    // the press is out, the build runs
    pub closed: bool,      // the build was good: this window was told to close
    pub tried: bool, // the restart already ran by itself for the code now newer (a window a restart opened starts with it set)
    pub failed: bool, // the last build failed
}

/// The switch's name on the board, and sessions.json's `autoUpdate`
pub const AUTO: &str = "Auto-update";

/// Whether the restart starts by itself now: Auto-update on, newer code, nothing under way or tried, no popup open
pub fn due(newer: bool, auto: bool, r: &Restart, popup_open: bool) -> bool {
    auto && newer && !r.building && !r.closed && !r.tried && !popup_open
}

/// Whether the popup's Update button works: not while it builds; with newer code, or after a failed build
pub fn can_update(newer: bool, r: &Restart) -> bool {
    !r.building && (r.failed || newer)
}

/// The Auto-update switch: none while the board is not read, else the press kept on the board, else the saved setting
pub fn auto(b: &Board) -> Option<bool> {
    if b.read.is_null() {
        return None;
    }
    Some(
        b.switches
            .get(AUTO)
            .copied()
            .unwrap_or_else(|| crate::read::settings(&b.read).auto_update),
    )
}

/// The item, left of Live: greyed "Building…" while the build runs, else "Update" (in the accent colour when main is
/// newer) with the popup it opens
pub fn button(ui: &mut Ui, b: &mut Board) {
    let fetched = b.restart.newer.get();
    let newer = fetched == Some(true);
    if fetched == Some(false) {
        b.restart.tried = false; // main is not ahead of this build: the next newer code restarts again, even in a window a restart opened
    }
    let auto = auto(b);
    if due(
        newer,
        auto == Some(true),
        &b.restart,
        egui::Popup::is_any_open(ui.ctx()),
    ) {
        b.restart.tried = true;
        begin(ui, b);
    }
    if b.restart.building {
        ui.add_enabled_ui(false, |ui| face(ui, "Building…", TEXT3));
        return;
    }
    let words = if auto == Some(false) {
        "Update · manual"
    } else {
        "Update"
    };
    let r = face(ui, words, if newer { ACCENT } else { TEXT2 });
    egui::Popup::from_toggle_button_response(&r)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(3.0)
        .frame(egui::Frame::popup(&ui.ctx().global_style()).inner_margin(8))
        .show(|ui| popup(ui, b, newer, auto.unwrap_or(true)));
}

/// The popup: the status, the Auto-update switch and the Update button at the right
fn popup(ui: &mut Ui, b: &mut Board, newer: bool, auto: bool) {
    ui.set_width(240.0); // narrow: the dim line wraps and the button sits at the right of it
    let failed = b.restart.failed;
    if failed {
        ui.label(RichText::new("The last build failed. Update tries again.").color(RED));
    } else {
        ui.label(if newer {
            "A newer devboard is ready."
        } else {
            "Up to date"
        });
    }
    let mut on = auto;
    if controls::checkbox(ui, &mut on, AUTO).changed() {
        let value = if on { "on" } else { "off" };
        b.press(
            format!("{AUTO}: {value}"),
            cmd(&["set-setting", "auto-update", value]),
        );
        b.switches.insert(AUTO.into(), on);
    }
    ui.label(
        RichText::new("Restarts this window by itself when newer code is ready.")
            .font(regular(SMALL))
            .color(TEXT3),
    );
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let button = egui::Button::image_and_text(Icon::Restart.image(ICON_BOX, TEXT2), "Update")
            .image_tint_follows_text_color(true);
        let soon = due(newer, on, &b.restart, false) && !failed;
        let r = ui
            .add_enabled(can_update(newer, &b.restart), button)
            .on_hover_text(Tips::tip("Update", if soon { "auto-update" } else { "" }));
        if r.clicked() {
            begin(ui, b);
            b.presses.push("Restart to update".into());
            ui.close();
        }
    });
}

/// The flat item: its icon and words in `colour`, the frame only under the pointer; the face opens the popup
fn face(ui: &mut Ui, words: &str, colour: egui::Color32) -> egui::Response {
    ui.add_space(4.0);
    let r = ui.add(
        egui::Button::image_and_text(
            Icon::Restart.image(ICON_BOX, colour),
            RichText::new(words).color(colour),
        )
        .image_tint_follows_text_color(true)
        .frame_when_inactive(false),
    );
    ui.add_space(4.0);
    r
}

/// Starts the restart: `prw-dev restart <x,y,w,h>`, the answer comes back as Then::Restart
fn begin(ui: &Ui, b: &mut Board) {
    b.restart.building = true;
    b.restart.failed = false;
    let mut words = vec!["prw-dev", "restart"];
    let at = place(ui.ctx());
    words.extend(at.as_deref());
    b.run("Restart to update", cmd(&words), Then::Restart);
}

/// How wide the item is drawn: the wider of its faces ("Update · manual", "Building…"), so the room holds when the press turns one into the other
pub fn width(ctx: &egui::Context, _b: &Board) -> f32 {
    let s = ctx.global_style().spacing.clone();
    Widths::text(ctx, "Update · manual", regular(BODY)).max(Widths::text(
        ctx,
        "Building…",
        regular(BODY),
    )) + ICON_BOX
        + s.icon_spacing
        + 2.0 * s.button_padding.x
        + 8.0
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
    let n: Vec<f32> = word?
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    (n.len() == 4).then(|| (pos2(n[0], n[1]), vec2(n[2], n[3])))
}

/// The restart's answer: the build ended; a good one closes this window
pub fn answered(b: &mut Board, ok: bool) {
    b.restart.building = false;
    b.restart.failed = !ok;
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
pub fn rebuild(
    crate_dir: &Path,
    window_newer: bool,
    last: &mut Option<String>,
    build: impl FnOnce() -> Result<(), crate::Error>,
) -> Option<String> {
    let main = Stamp::newest_program(crate_dir, "main")
        .filter(|m| !window_newer && last.as_ref() != Some(m))?;
    *last = Some(main);
    build()
        .err()
        .map(|said| crate::cmds::restart::Relaunch::last_error(&said.to_string()))
}
