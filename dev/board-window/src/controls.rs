// The board's controls: `Board` and `Cmd` wrappers over `prw_ui::controls`.
use crate::icons::Icon;
use crate::run::Cmd;
use crate::theme::{CONTROL_HIGH, ICON_BOX, TEXT, TEXT2};
use crate::tips::Tips;
use crate::Board;
use eframe::egui::{self, accesskit::Role, vec2, Rect, Response, RichText, Ui, WidgetInfo};
pub use prw_ui::controls::{checkbox, dot, sized, switch, web_link, widest_face, Barred, Kind};

const ICON: f32 = ICON_BOX;
const QUIET: f32 = CONTROL_HIGH; // a quiet icon button is as wide as it is tall: its 16 pt icon in a 22 pt square

/// Devboard wrappers over the shared controls
pub struct Controls;

impl Controls {
    /// An action's button: its icon before its words, red for Danger; its hover text from `tips.rs`, when its words do not
    /// say all it does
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

    /// The same with no hover text of its own: for a button whose words are made on the spot (the stuck button)
    pub(crate) fn plain_button(ui: &mut Ui, icon: Icon, words: &str, kind: Kind) -> Response {
        let colour = kind.colour(&prw_ui::theme::DEVBOARD);
        prw_ui::controls::plain_button(ui, icon.image(ICON, colour), words, kind)
    }

    /// An action's button as drawn, not yet added: for one that may be greyed
    pub(crate) fn button_face(icon: Icon, words: &str, kind: Kind) -> egui::Button<'static> {
        let t = &prw_ui::theme::DEVBOARD;
        prw_ui::controls::button_face(icon.image(ICON, kind.colour(t)), words, kind, t)
    }

    /// An action: egui's button, its icon before its words; the press recorded as "<words> <owner>" and `cmd` run; true
    /// when pressed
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

    /// An action that asks how first: a menu under its button, one entry per way (its words and its command); a pick is
    /// recorded as "<entry>" and its command run
    pub fn menu_action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        kind: Kind,
        ways: Vec<(&str, Cmd)>,
    ) {
        if let Some((way, cmd)) = Self::pick_way(ui, icon, words, kind, ways) {
            b.press(way, cmd);
        }
    }

    /// The same menu, giving the way picked (its words and command) for a caller that does not run it at once
    pub fn pick_way(
        ui: &mut Ui,
        icon: Icon,
        words: &str,
        kind: Kind,
        ways: Vec<(&str, Cmd)>,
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

    /// A row's action that shows while the pointer is on the row: no frame until the pointer is on it
    pub fn row_action(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        cmd: Cmd,
    ) -> bool {
        let button = egui::Button::image_and_text(
            icon.image(ICON, TEXT2),
            RichText::new(words).color(TEXT2),
        )
        .image_tint_follows_text_color(true)
        .frame_when_inactive(false);
        let what = format!("{words} {owner}");
        let busy = b.busy(ui.ctx(), what.trim_end()); // greyed while its command runs (hold.rs)
        let mut res = ui.add_enabled(!busy, button);
        match Tips::tip(words, "") {
            "" => {}
            tip => res = res.on_hover_text(tip),
        }
        crate::rowmenu::RowMenu::own_tip(&res); // the row's tip stays away while this has its own text
        let pressed = res.clicked();
        if pressed {
            b.press(what.trim_end(), cmd);
        }
        pressed
    }

    /// A step to the day before or after: the icon set's chevron on the side it goes, the day's name beside it, framed
    /// only under the pointer. It changes only what the card shows: no press is recorded
    pub fn walk(ui: &mut Ui, icon: Icon, words: &str, before: bool) -> bool {
        prw_ui::controls::walk(ui, icon.image(ICON, TEXT2), words, before)
    }

    /// A square button with only an icon, framed only under the pointer; `name` for its tooltip, screen readers and
    /// tests; the press recorded as "<name> <owner>" and `cmd` run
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

    /// The same, greyed with `why` on hover while it cannot act: a Session while no session runs
    pub fn quiet_why(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        name: &str,
        owner: &str,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        Self::quiet_tip(ui, b, icon, name, owner, name, why, cmd)
    }

    /// The same, its hover while it acts `tip` (its name by default): a Run now says what it starts
    #[allow(clippy::too_many_arguments)]
    pub fn quiet_tip(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        name: &str,
        owner: &str,
        tip: &str,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        let enabled = why.is_none() && !b.busy(ui.ctx(), format!("{name} {owner}").trim());
        let button = egui::Button::image(icon.image(ICON, TEXT2))
            .image_tint_follows_text_color(true)
            .frame_when_inactive(false)
            .min_size(vec2(QUIET, QUIET));
        // the padding a button with words has would make it 30 wide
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

    /// A switch kept in the board's switches under its name, `read` at first; each flip recorded ("workflows bugs: on")
    /// and its command, from the new state, run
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

    /// One of several: flat dropdown with the devboard's chevron icon
    pub fn dropdown<S: AsRef<str>>(
        ui: &mut Ui,
        name: &str,
        shown: &str,
        options: &[S],
        notes: &[String],
    ) -> Option<String> {
        Self::face(ui, name, shown, options, notes, None, &Barred::default())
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
            |ui, rect, open| {
                let icon = if open { Icon::Up } else { Icon::Down };
                icon.image(12.0, TEXT)
                    .paint_at(ui, Rect::from_center_size(rect.center(), vec2(12.0, 12.0)));
            },
        )
    }

    /// A dropdown that keeps and records its pick, and runs its command (from the option picked)
    #[allow(clippy::too_many_arguments)]
    pub fn pick<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        notes: &[String],
        hover: Option<&str>,
        cmd: impl Fn(&str) -> Cmd,
    ) {
        Self::pick_barred(
            ui,
            b,
            id,
            read,
            options,
            notes,
            hover,
            &Barred::default(),
            cmd,
        );
    }

    /// The same, with options that cannot be picked: drawn greyed with their note
    #[allow(clippy::too_many_arguments)]
    pub fn pick_barred<S: AsRef<str>>(
        ui: &mut Ui,
        b: &mut Board,
        id: &str,
        read: &str,
        options: &[S],
        notes: &[String],
        hover: Option<&str>,
        barred: &Barred,
        cmd: impl Fn(&str) -> Cmd,
    ) {
        let shown = b.picks.get(id).cloned().unwrap_or_else(|| read.to_string());
        if let Some(o) = Self::face(ui, id, &shown, options, notes, hover, barred) {
            b.press(format!("{id}: {o}"), cmd(&o));
            b.picks.insert(id.to_string(), o);
        }
    }
}
