use crate::icons::Icon;
use crate::run::Cmd;
use crate::theme::{CONTROL_HIGH, ICON_BOX, TEXT, TEXT2};
use crate::tips::Tips;
use crate::Board;
use eframe::egui::{self, accesskit::Role, vec2, Rect, Response, RichText, Ui, WidgetInfo};
pub use prw_ui::controls::{checkbox, dot, sized, switch, web_link, widest_face, Barred, Kind};

const ICON: f32 = ICON_BOX;
const QUIET: f32 = CONTROL_HIGH;

pub struct Controls;

impl Controls {
    pub(crate) fn action_button(
        ui: &mut Ui,
        icon: Icon,
        words: &str,
        owner: &str,
        kind: Kind,
    ) -> Response {
        let res = Self::plain_button(ui, icon, words, kind);
        match Tips::tip(words, owner) {
            "" => res,
            tip => res.on_hover_text(tip),
        }
    }

    pub(crate) fn plain_button(ui: &mut Ui, icon: Icon, words: &str, kind: Kind) -> Response {
        let colour = kind.colour(&prw_ui::theme::DEVBOARD);
        prw_ui::controls::plain_button(ui, icon.image(ICON, colour), words, kind)
    }

    pub(crate) fn button_face(icon: Icon, words: &str, kind: Kind) -> egui::Button<'static> {
        let t = &prw_ui::theme::DEVBOARD;
        prw_ui::controls::button_face(icon.image(ICON, kind.colour(t)), words, kind, t)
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
        let what = format!("{words} {owner}");
        let busy = b.busy(ui.ctx(), what.trim_end());
        let pressed = ui
            .add_enabled_ui(!busy, |ui| {
                Self::action_button(ui, icon, words, owner, kind)
            })
            .inner
            .clicked();
        if pressed {
            b.press(what.trim_end(), cmd);
        }
        pressed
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
                    .find(|(way, _)| ui.button(*way).clicked())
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
        let button = prw_ui::controls::image_button(
            icon.image(ICON, TEXT2),
            RichText::new(words).color(TEXT2),
        )
        .image_tint_follows_text_color(true)
        .frame_when_inactive(false);
        let what = format!("{words} {owner}");
        let busy = b.busy(ui.ctx(), what.trim_end());
        let mut res = ui.add_enabled(why.is_none() && !busy, button);
        match Tips::tip(words, "") {
            "" => {}
            tip => res = res.on_hover_text(tip),
        }
        if let Some(why) = why.filter(|w| !w.is_empty()) {
            res = res.on_disabled_hover_text(why);
        }
        crate::rowmenu::RowMenu::own_tip(&res);
        let pressed = res.clicked();
        if pressed {
            b.press(what.trim_end(), cmd);
        }
        pressed
    }

    pub fn walk(ui: &mut Ui, icon: Icon, words: &str, before: bool) -> bool {
        prw_ui::controls::walk(ui, icon.image(ICON, TEXT2), words, before)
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
        let button = egui::Button::image(icon.image(ICON, TEXT2))
            .image_tint_follows_text_color(true)
            .frame_when_inactive(false)
            .min_size(vec2(QUIET, QUIET));
        let pad = vec2((QUIET - ICON) / 2.0, (QUIET - ICON) / 2.0);
        let mut res = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = pad;
                ui.add_enabled(enabled, button)
            })
            .inner
            .on_hover_text(tip);
        if let Some(why) = why.filter(|w| !w.is_empty()) {
            res = res.on_disabled_hover_text(why);
        }
        res.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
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
        prw_ui::controls::dropdown_face(ui, name, shown, face, options, notes, Self::chevron)
    }

    fn chevron(ui: &Ui, rect: Rect, open: bool) {
        let icon = if open { Icon::Up } else { Icon::Down };
        icon.image(12.0, TEXT)
            .paint_at(ui, Rect::from_center_size(rect.center(), vec2(12.0, 12.0)));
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
        prw_ui::controls::dropdown_with(
            ui,
            name,
            shown,
            options,
            notes,
            hover,
            barred,
            Self::chevron,
        )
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
