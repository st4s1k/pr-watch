use crate::rowslot::Faces;
use crate::run::Cmd;
use crate::tips::Tips;
use crate::Board;
use eframe::egui::{self, Response, Ui};
pub use prw_ui::controls::{checkbox, dot, sized, switch, web_link, widest_face, Barred, Kind};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, ICON_BOX};

const ICON: f32 = ICON_BOX;
const HEADER_BUTTON_HIGH: f32 = 20.0;
const HEADER_BUTTON_PAD_Y: f32 = 1.0;

pub struct Controls;

impl Controls {
    fn dismissed_click_tip_id() -> egui::Id {
        egui::Id::unique("prw dev dismissed click tooltip")
    }

    fn button_tip(res: Response, tip: &str) -> Response {
        let ctx = res.ctx.clone();
        let dismissed = ctx
            .data(|d| d.get_temp::<Option<egui::Id>>(Self::dismissed_click_tip_id()))
            .flatten();
        if res.clicked() {
            ctx.data_mut(|d| d.insert_temp(Self::dismissed_click_tip_id(), Some(res.id)));
            return res;
        }
        if !res.hovered() {
            if dismissed == Some(res.id) {
                ctx.data_mut(|d| d.remove::<Option<egui::Id>>(Self::dismissed_click_tip_id()));
            }
        } else if dismissed == Some(res.id) {
            return res;
        }
        if tip.is_empty() {
            res
        } else {
            prw_ui::widgets::tooltip(res, tip)
        }
    }

    pub(crate) fn action_w(ui: &Ui, words: &str) -> f32 {
        (SplitRow::button_w(ui, words, true) + (ICON_BOX - theme::ICON)).ceil()
    }

    pub(crate) fn header_action_w(ui: &Ui, words: &str) -> f32 {
        let pad = ui.spacing().button_padding.x - theme::SMALL_GAP;
        Self::action_w(ui, words) - 2.0 * pad
    }

    pub(crate) fn row_button_w(ui: &Ui, words: &str) -> f32 {
        Self::action_w(ui, words)
    }

    pub(crate) fn quiet_w() -> f32 {
        theme::CONTROL_HIGH
    }

    pub(crate) fn dropdown_w(ui: &Ui, face: &str) -> f32 {
        (SplitRow::button_w(ui, face, true) + theme::SMALL_GAP).ceil()
    }

    pub(crate) fn action_button(
        ui: &mut Ui,
        icon: Icon,
        words: &str,
        owner: &str,
        kind: Kind,
    ) -> Response {
        let res = Self::plain_button(ui, icon, words, kind);
        Self::button_tip(res, Tips::tip(words, owner))
    }

    pub(crate) fn plain_button(ui: &mut Ui, icon: Icon, words: &str, kind: Kind) -> Response {
        let t = theme::tokens(ui.ctx());
        prw_ui::controls::plain_button(ui, icon.image(ICON).tint(kind.colour(t)), words, kind)
    }

    fn press_button(
        ui: &mut Ui,
        b: &mut Board,
        words: &str,
        owner: &str,
        cmd: Cmd,
        draw: impl FnOnce(&mut Ui) -> Response,
    ) -> bool {
        let what = format!("{words} {owner}");
        let busy = b.busy(ui.ctx(), what.trim_end());
        let pressed = ui.add_enabled_ui(!busy, draw).inner.clicked();
        if pressed {
            b.press(what.trim_end(), cmd);
        }
        pressed
    }

    pub fn action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        kind: Kind,
        cmd: Cmd,
    ) -> bool {
        Self::press_button(ui, b, words, owner, cmd, |ui| {
            Self::action_button(ui, icon, words, owner, kind)
        })
    }

    pub(crate) fn header_button(ui: &mut Ui, icon: Icon, words: &str, owner: &str) -> Response {
        let t = theme::tokens(ui.ctx());
        let res = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(theme::SMALL_GAP, HEADER_BUTTON_PAD_Y);
                ui.spacing_mut().interact_size.y = HEADER_BUTTON_HIGH;
                let v = ui.visuals_mut();
                v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                v.widgets.noninteractive.weak_bg_fill = egui::Color32::TRANSPARENT;
                v.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
                v.widgets.hovered.weak_bg_fill = t.hovered_fill;
                v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                v.widgets.active.weak_bg_fill = t.active_fill;
                v.widgets.active.bg_stroke = egui::Stroke::NONE;
                let face = prw_ui::controls::image_button(
                    icon.image(ICON).tint(t.muted),
                    egui::RichText::new(words).color(t.muted),
                )
                .image_tint_follows_text_color(true)
                .corner_radius(theme::corner())
                .min_size(egui::vec2(theme::NO_GAP, HEADER_BUTTON_HIGH))
                .frame_when_inactive(theme::forced_hover(ui.ctx()));
                ui.add(face)
            })
            .inner;
        Self::button_tip(res, Tips::tip(words, owner))
    }

    pub(crate) fn header_action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        cmd: Cmd,
    ) -> bool {
        Self::press_button(ui, b, words, owner, cmd, |ui| {
            Self::header_button(ui, icon, words, owner)
        })
    }

    pub fn session(
        ui: &mut Ui,
        b: &mut Board,
        owner: &str,
        why: Option<&str>,
        worded: bool,
    ) -> bool {
        if worded {
            Self::action(ui, b, Icon::Sessions, "Session", owner, Kind::Plain, vec![])
        } else {
            let tip = QuietTip {
                icon: Icon::Sessions,
                name: "Session",
                owner,
                tip: Tips::tip("Session", owner),
            };
            Self::quiet_tip(ui, b, &tip, why, vec![])
        }
    }

    pub fn log(ui: &mut Ui, b: &mut Board, owner: &str, open: bool) -> bool {
        let words = if open { "Close log" } else { "Log" };
        Self::action(ui, b, Icon::Logs, words, owner, Kind::Plain, vec![])
    }

    pub fn menu_action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        kind: Kind,
        ways: &[(&str, Cmd)],
    ) {
        if let Some((way, cmd)) = Self::pick_way(ui, icon, words, kind, ways) {
            b.press(way, cmd);
        }
    }

    pub fn pick_way(
        ui: &mut Ui,
        icon: Icon,
        words: &str,
        kind: Kind,
        ways: &[(&str, Cmd)],
    ) -> Option<(String, Cmd)> {
        let res = Self::action_button(ui, icon, words, "", kind);
        egui::Popup::menu(&res)
            .show(|ui| {
                ways.iter()
                    .find(|(way, _)| prw_ui::controls::menu_item(ui, way).clicked())
                    .map(|(way, cmd)| (way.to_string(), cmd.clone()))
            })
            .and_then(|r| r.inner)
    }

    pub fn row_action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        cmd: Cmd,
    ) -> bool {
        Self::row_action_why(ui, b, icon, words, owner, None, cmd)
    }

    pub fn row_action_why(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        let what = format!("{words} {owner}");
        let busy = b.busy(ui.ctx(), what.trim_end());
        let res = prw_ui::controls::row_button(
            ui,
            icon.image(ICON),
            words,
            why.is_none() && !busy,
            Tips::tip(words, ""),
            why,
        );
        crate::rowmenu::RowMenu::own_tip(&res);
        let pressed = res.clicked();
        if pressed {
            b.press(what.trim_end(), cmd);
        }
        pressed
    }

    pub(crate) fn slot_action(
        ui: &mut Ui,
        b: &mut Board,
        faces: Faces,
        icon: Icon,
        words: &str,
        owner: &str,
        cmd: Cmd,
    ) -> bool {
        match faces {
            Faces::Worded => Self::row_action(ui, b, icon, words, owner, cmd),
            Faces::Icons => {
                let tip = Tips::tip(words, "");
                let face = QuietTip {
                    icon,
                    name: words,
                    owner,
                    tip: if tip.is_empty() { words } else { tip },
                };
                Self::quiet_tip(ui, b, &face, None, cmd)
            }
        }
    }

    pub fn walk(ui: &mut Ui, icon: Icon, words: &str, before: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        prw_ui::controls::walk(ui, icon.image(ICON).tint(t.muted), words, before)
    }

    pub fn quiet(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        name: &str,
        owner: &str,
        enabled: bool,
        cmd: Cmd,
    ) -> bool {
        Self::quiet_why(ui, b, icon, name, owner, (!enabled).then_some(""), cmd)
    }

    pub fn quiet_why(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        name: &str,
        owner: &str,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        let tip = QuietTip {
            icon,
            name,
            owner,
            tip: name,
        };
        Self::quiet_tip(ui, b, &tip, why, cmd)
    }

    pub fn quiet_tip(
        ui: &mut Ui,
        b: &mut Board,
        face: &QuietTip,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        let QuietTip {
            icon,
            name,
            owner,
            tip,
        } = *face;
        let enabled = why.is_none() && !b.busy(ui.ctx(), format!("{name} {owner}").trim());
        let res = prw_ui::controls::quiet_button(ui, icon.image(ICON), name, "", enabled, why);
        let res = Self::button_tip(res, tip);
        crate::rowmenu::RowMenu::own_tip(&res);
        let pressed = res.clicked();
        if pressed {
            b.press(format!("{name} {owner}").trim(), cmd);
        }
        pressed
    }

    pub fn flip(ui: &mut Ui, b: &mut Board, name: &str, read: bool, cmd: impl Fn(bool) -> Cmd) {
        let mut on = b.switches.get(name).copied().unwrap_or(read);
        if switch(ui, &mut on, name, Tips::switch_tip(name)).changed() {
            b.press(
                format!("{name}: {}", if on { "on" } else { "off" }),
                cmd(on),
            );
        }
        b.switches.insert(name.to_string(), on);
    }

    pub fn dropdown<S: AsRef<str>>(
        ui: &mut Ui,
        name: &str,
        shown: &str,
        options: &[S],
        notes: &[String],
    ) -> Option<String> {
        Self::face(ui, name, shown, options, notes, None, &Barred::default())
    }

    pub fn dropdown_face<S: AsRef<str>>(
        ui: &mut Ui,
        name: &str,
        shown: &str,
        face: &str,
        options: &[S],
        notes: &[String],
    ) -> Option<String> {
        prw_ui::controls::dropdown_face(ui, name, shown, face, options, notes)
    }

    fn face<S: AsRef<str>>(
        ui: &mut Ui,
        name: &str,
        shown: &str,
        options: &[S],
        notes: &[String],
        hover: Option<&str>,
        barred: &Barred,
    ) -> Option<String> {
        prw_ui::controls::dropdown_with(ui, name, shown, options, notes, hover, barred)
    }

    pub fn pick<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        hover: Option<&str>,
        cmd: impl Fn(&str) -> Cmd,
    ) {
        let extras = PickExtras {
            notes: &[],
            hover,
            barred: &Barred::default(),
        };
        Self::pick_with(ui, b, id, read, options, &extras, cmd);
    }

    pub fn pick_noted<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        notes: &[String],
        cmd: impl Fn(&str) -> Cmd,
    ) {
        let extras = PickExtras {
            notes,
            hover: None,
            barred: &Barred::default(),
        };
        Self::pick_with(ui, b, id, read, options, &extras, cmd);
    }

    pub fn pick_barred<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        barred: &Barred,
        cmd: impl Fn(&str) -> Cmd,
    ) {
        let extras = PickExtras {
            notes: &[],
            hover: None,
            barred,
        };
        Self::pick_with(ui, b, id, read, options, &extras, cmd);
    }

    fn pick_with<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        extras: &PickExtras,
        cmd: impl Fn(&str) -> Cmd,
    ) {
        let shown = b.picks.get(id).cloned().unwrap_or_else(|| read.to_string());
        let PickExtras {
            notes,
            hover,
            barred,
        } = *extras;
        if let Some(o) = Self::face(ui, id, &shown, options, notes, hover, barred) {
            b.press(format!("{id}: {o}"), cmd(&o));
            b.picks.insert(id.to_string(), o);
        }
    }
}

#[derive(Clone, Copy)]
struct PickExtras<'a> {
    notes: &'a [String],
    hover: Option<&'a str>,
    barred: &'a Barred<'a>,
}

#[derive(Clone, Copy)]
pub struct QuietTip<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub owner: &'a str,
    pub tip: &'a str,
}
