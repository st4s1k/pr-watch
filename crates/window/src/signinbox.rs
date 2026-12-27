use crate::accounts::SignIn;
use crate::settings::{SettingsAsk, SettingsState};
use eframe::egui::{accesskit::Role, Frame, Key, RichText, Stroke, Ui, WidgetInfo};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

pub struct SignInBox<'a> {
    pub target: &'a str,
    pub name: &'a str,
    pub sign_in: &'a SignIn,
    pub settings: &'a mut SettingsState,
}

impl SignInBox<'_> {
    pub fn show_button(
        ui: &mut Ui,
        target: &str,
        signing_in: bool,
        failed: bool,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        if signing_in {
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            ui.label(RichText::new("Signing in…").color(t.muted));
        }
        let label = if failed { "Try again" } else { "Sign in" };
        let btn = ui.add_enabled(
            !signing_in,
            controls::button_face(Icon::External.image(theme::ICON), label, Kind::Plain, t),
        );
        if btn.clicked() {
            asks.push(SettingsAsk::SignIn(target.to_string()));
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let sending = self.settings.sign_in_sending.contains_key(self.target);
        let cancelling = self.settings.sign_in_cancelling.contains_key(self.target);
        ui.add_space(theme::ROW_GAP);
        ui.push_id(("sign-in-box", self.target), |ui| {
            Frame::new()
                .fill(t.well)
                .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
                .corner_radius(theme::corner())
                .inner_margin(theme::PANE_PAD)
                .show(ui, |ui| {
                    ui.set_width(
                        (ui.available_width() - f32::from(theme::PANE_PAD) * 2.0)
                            .max(theme::NO_GAP),
                    );
                    self.browser_flow(ui, sending, asks);
                    ui.add_space(theme::ROW_GAP);
                    ui.add_enabled_ui(!cancelling, |ui| {
                        if widgets::link(ui, "Cancel", false).clicked() {
                            asks.push(SettingsAsk::CancelSignIn(self.target.to_string()));
                        }
                    });
                });
        });
    }

    fn browser_flow(&mut self, ui: &mut Ui, sending: bool, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        if self.sign_in.link.is_empty() {
            ui.label(RichText::new("Waiting for sign-in link…").color(t.muted));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Open").color(t.text));
                controls::web_link(ui, &self.sign_in.link, &self.sign_in.link);
                ui.label(
                    RichText::new("and sign in. The browser may open by itself.").color(t.text),
                );
            });
        }
        if self.sign_in.prompt.asks_code {
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new(format!("{} asks for the code the page shows:", self.name))
                    .color(t.muted),
            );
            ui.add_space(theme::ROW_GAP);
            let draft = self
                .settings
                .sign_in_codes
                .entry(self.target.to_string())
                .or_default();
            let send_w = SplitRow::button_w(ui, "Send code", true);
            let ready_before = !draft.trim().is_empty() && !sending;
            let (pressed_enter, clicked) = SplitRow::wrap(send_w, theme::STEP_NAME_MIN).show(
                ui,
                |ui| {
                    let width = ui.available_width().min(theme::KIT_PREVIEW_MIN);
                    let field = prw_ui::controls::field(draft)
                        .hint_text("Paste the code")
                        .desired_width(width);
                    let res = ui.add_enabled(!sending, field);
                    res.widget_info(|| {
                        WidgetInfo::labeled(Role::TextInput, !sending, "Paste the code")
                    });
                    res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                },
                |ui| {
                    ui.add_enabled(
                        ready_before,
                        controls::button_face(
                            Icon::Send.image(theme::ICON),
                            "Send code",
                            Kind::Plain,
                            t,
                        ),
                    )
                    .clicked()
                },
            );
            let ready = !draft.trim().is_empty() && !sending;
            if (clicked || pressed_enter) && ready {
                asks.push(SettingsAsk::SendSignInCode {
                    target: self.target.to_string(),
                    code: draft.trim().to_string(),
                });
            }
        } else if self.sign_in.prompt.asks_enter {
            for line in self
                .sign_in
                .said
                .iter()
                .filter(|line| !line.trim().is_empty())
            {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(line.as_str()).color(t.muted));
            }
            ui.add_space(theme::ROW_GAP);
            let send_btn = ui.add_enabled(
                !sending,
                controls::button_face(Icon::Send.image(theme::ICON), "Send Enter", Kind::Plain, t),
            );
            if send_btn.clicked() {
                asks.push(SettingsAsk::SendSignInEnter(self.target.to_string()));
            }
        }
    }
}
