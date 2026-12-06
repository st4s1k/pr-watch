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
use std::sync::{Arc, Mutex, PoisonError};

pub const BUILT: Option<&str> = option_env!("BOARD_COMMIT");

pub fn newer(tools: &Path) -> bool {
    Stamp::older(&tools.join("board-window"), BUILT)
}

#[derive(Default)]
pub struct Newer {
    state: AtomicU8,
    main: Mutex<Option<String>>,
    ctx: Arc<Mutex<Option<egui::Context>>>,
}

impl Newer {
    pub fn waking(ctx: Arc<Mutex<Option<egui::Context>>>) -> Self {
        Newer {
            state: AtomicU8::new(0),
            main: Mutex::new(None),
            ctx,
        }
    }

    fn wake(&self) {
        if let Some(ctx) = self
            .ctx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            ctx.request_repaint();
        }
    }

    pub fn set(&self, newer: bool) {
        let was = self.state.swap(1 + u8::from(newer), Ordering::Relaxed);
        if was != 1 + u8::from(newer) {
            self.wake();
        }
    }

    pub fn set_main(&self, sha: Option<&str>) {
        let sha = sha.map(str::to_owned);
        let mut held = self.main.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut *held, sha.clone()) != sha {
            drop(held);
            self.wake();
        }
    }

    pub fn main(&self) -> Option<String> {
        self.main
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn get(&self) -> Option<bool> {
        match self.state.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n == 2),
        }
    }
}

#[derive(Default)]
pub struct Restart {
    pub newer: Arc<Newer>,
    pub building: bool,
    pub closed: bool,
    pub tried: Option<String>,
    pub failed: bool,
}

pub const AUTO: &str = "Auto-update";

pub fn due(newer: bool, auto: bool, r: &Restart, main: Option<&str>, popup_open: bool) -> bool {
    let blocked = r.tried.is_some() && (main.is_none() || r.tried.as_deref() == main);
    auto && newer && !r.building && !r.closed && !blocked && !popup_open
}

pub fn can_update(newer: bool, r: &Restart) -> bool {
    !r.building && (r.failed || newer)
}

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

pub fn auto_start(ctx: &egui::Context, b: &mut Board) {
    let fetched = b.restart.newer.get();
    let newer = fetched == Some(true);
    let main = b.restart.newer.main();
    let moved = main.is_some() && b.restart.tried != main;
    if fetched == Some(false) || moved {
        b.restart.tried = None;
    }
    if due(
        newer,
        auto(b) == Some(true),
        &b.restart,
        main.as_deref(),
        egui::Popup::is_any_open(ctx),
    ) {
        b.restart.tried = Some(main.unwrap_or_default());
        begin(ctx, b);
    }
}

pub fn button(ui: &mut Ui, b: &mut Board) {
    let newer = b.restart.newer.get() == Some(true);
    let auto = auto(b);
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

fn popup(ui: &mut Ui, b: &mut Board, newer: bool, auto: bool) {
    ui.set_width(240.0);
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
        let soon = due(
            newer,
            on,
            &b.restart,
            b.restart.newer.main().as_deref(),
            false,
        ) && !failed;
        let r = ui
            .add_enabled(can_update(newer, &b.restart), button)
            .on_hover_text(Tips::tip("Update", if soon { "auto-update" } else { "" }));
        if r.clicked() {
            begin(ui.ctx(), b);
            b.presses.push("Restart to update".into());
            ui.close();
        }
    });
}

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

fn begin(ctx: &egui::Context, b: &mut Board) {
    b.restart.building = true;
    b.restart.failed = false;
    let mut words = vec!["prw-dev", "restart"];
    let at = place(ctx);
    words.extend(at.as_deref());
    b.run("Restart to update", cmd(&words), Then::Restart);
}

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

pub fn handed(word: Option<&str>) -> Option<(Pos2, Vec2)> {
    let n: Vec<f32> = word?
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    (n.len() == 4).then(|| (pos2(n[0], n[1]), vec2(n[2], n[3])))
}

pub fn answered(b: &mut Board, ok: bool) {
    b.restart.building = false;
    b.restart.failed = !ok;
    if ok {
        b.restart.closed = true;
        if let Some(ctx) = b
            .ctx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

pub fn let_go(pid_file: &Path, own: u32) {
    let holds = std::fs::read_to_string(pid_file).is_ok_and(|p| p.trim() == own.to_string());
    if holds {
        let _ = std::fs::remove_file(pid_file);
    }
}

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
