use crate::controls;
pub use crate::restartwatch::{let_go, Newer};
use crate::run::{cmd, Then};
use crate::tips::Tips;
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, pos2, vec2, Align, Layout, Pos2, RichText, Ui, Vec2};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, BODY, ICON_BOX, SMALL};
use std::sync::Arc;

pub const BUILT: Option<&str> = option_env!("BOARD_COMMIT");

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
    if b.snap.is_empty() {
        return None;
    }
    Some(
        b.switches
            .get(AUTO)
            .copied()
            .unwrap_or(b.snap.settings.auto_update),
    )
}

pub fn button(ui: &mut Ui, b: &mut Board) {
    let t = theme::tokens(ui.ctx());
    let newer = b.restart.newer.get() == Some(true);
    let auto = auto(b);
    if b.restart.building {
        ui.add_enabled_ui(false, |ui| face(ui, "Building…", t.faint));
        return;
    }
    let words = if auto == Some(false) {
        "Update · manual"
    } else {
        "Update"
    };
    let r = face(ui, words, if newer { t.blue } else { t.muted });
    egui::Popup::from_toggle_button_response(&r)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(3.0)
        .frame(egui::Frame::popup(&ui.ctx().global_style()).inner_margin(8))
        .show(|ui| popup(ui, b, newer, auto.unwrap_or(true)));
}

fn popup(ui: &mut Ui, b: &mut Board, newer: bool, auto: bool) {
    let t = theme::tokens(ui.ctx());
    ui.set_width(240.0);
    let failed = b.restart.failed;
    if failed {
        ui.label(RichText::new("The last build failed. Update tries again.").color(t.red));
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
            .color(t.faint),
    );
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let button =
            prw_ui::controls::image_button(Icon::Refresh.image(ICON_BOX).tint(t.muted), "Update")
                .image_tint_follows_text_color(true);
        let soon = due(newer, on, &b.restart, b.restart.newer.main(), false) && !failed;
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
        prw_ui::controls::image_button(
            Icon::Refresh.image(ICON_BOX).tint(colour),
            RichText::new(words).color(colour),
        )
        .image_tint_follows_text_color(true)
        .frame_when_inactive(false),
    );
    ui.add_space(4.0);
    r
}

fn begin(_ctx: &egui::Context, b: &mut Board) {
    b.restart.building = true;
    b.restart.failed = false;
    b.run(
        "Restart to update",
        cmd(&["dev-edition", "--restart"]),
        Then::Restart,
    );
}

pub fn button_width(ctx: &egui::Context, b: &Board) -> f32 {
    let words = if b.restart.building {
        "Building…"
    } else if auto(b) == Some(false) {
        "Update · manual"
    } else {
        "Update"
    };
    let s = ctx.global_style().spacing.clone();
    Widths::text(ctx, words, regular(BODY))
        + ICON_BOX
        + s.icon_spacing
        + 2.0 * s.button_padding.x
        + 8.0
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
        if let Some(ctx) = b.ctx.get() {
            ctx.request_repaint();
        }
    }
}
