use crate::chatbutton::ChatButton;
use crate::controls::{self, Kind};
use crate::icons::Icon;
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::stripebutton::{StripeButton, StripeColours};
use crate::tabs::TabMark;
use crate::theme;
use crate::widgets;
use egui::{Sense, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(PlainButtonPart),
        Box::new(WalkButtonPart),
        Box::new(IconButtonPart),
        Box::new(ChatButtonPart),
        Box::new(ChipPart),
        Box::new(MainButtonPart),
        Box::new(LinkPart),
        Box::new(WebLinkPart),
        Box::new(BoxButtonPart),
        Box::new(DangerButtonPart),
        Box::new(CloseMarkPart),
        Box::new(RowButtonPart),
        Box::new(QuietButtonPart),
        Box::new(StripeButtonPart),
    ]
}

pub struct PlainButtonPart;

impl Part for PlainButtonPart {
    fn id(&self) -> &'static str {
        "plain-button"
    }

    fn places(&self) -> &'static [&'static str] {
        &["My PRs", "Settings"]
    }

    fn title(&self) -> &'static str {
        "Plain button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Action button with an icon and label; turns red in the danger or error role."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("words", "Check now", "Label shown beside the icon."),
            Setting::bool("danger", false, "Uses red text for destructive actions."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks(
                "None. A plain button has no spinner; callers disable it while work runs.",
            ),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let kind = if state == PartState::Error || fixture.bool("danger") {
            Kind::Danger
        } else {
            Kind::Plain
        };
        let icon = if kind == Kind::Danger {
            Icon::Cross.image(theme::ICON)
        } else {
            Icon::Check.image(theme::ICON)
        };
        let _ = controls::plain_button(ui, icon, &words, kind);
    }
}

pub struct WalkButtonPart;

impl Part for WalkButtonPart {
    fn id(&self) -> &'static str {
        "walk-button"
    }

    fn title(&self) -> &'static str {
        "Walk button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Borderless step button with an icon before or after muted text; shows a frame on hover."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("words", "Next page", "Muted button text."),
            Setting::bool("before", false, "Places the icon before the text."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A walk button steps pages and has no busy state."),
            error: StateEntry::Lacks("None. A walk button carries no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let before = fixture.bool("before");
        let _ = controls::walk(ui, Icon::External.image(theme::ICON), &words, before);
    }
}

pub struct IconButtonPart;

impl Part for IconButtonPart {
    fn id(&self) -> &'static str {
        "icon-button"
    }

    fn title(&self) -> &'static str {
        "Icon button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Icon-only 28 by 24 button with a tooltip and accessible name, lit when active or hovered."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("name", "Settings", "Tooltip and accessible name."),
            Setting::bool("active", false, "Keeps the button lit as active."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. An icon button shows no spinner of its own."),
            error: StateEntry::Lacks(
                "None. An icon button has no error style; callers tint the surface around it.",
            ),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let name = fixture.text("name").to_string();
        let active = fixture.bool("active");
        let _ = widgets::icon_button(ui, Icon::Gear, &name, active);
    }
}

pub struct ChatButtonPart;

impl Part for ChatButtonPart {
    fn id(&self) -> &'static str {
        "chat-button"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Repos", "My PRs"]
    }

    fn title(&self) -> &'static str {
        "Chat button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Chat icon on a row, or icon and word on a card; named Chat about its thing, with a blue dot for new messages."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon", "plain-button"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("about", "API-31", "The thing the chat starts on."),
            Setting::bool("words", false, "Shows the word Chat beside the icon."),
            Setting::bool("unread", false, "Marks new messages with a blue dot."),
        ]
    }

    fn states(&self) -> PartStates {
        IconButtonPart.states()
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let about = fixture.text("about").to_string();
        let _ = ChatButton {
            about: &about,
            words: fixture.bool("words"),
            unread: fixture.bool("unread"),
        }
        .show(ui);
    }
}

pub struct ChipPart;

impl Part for ChipPart {
    fn id(&self) -> &'static str {
        "chip"
    }

    fn title(&self) -> &'static str {
        "Chip"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Compact neutral outlined action chip painted by hand, such as the Stages chip."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("text", "Stages", "Text inside the chip.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A chip opens a view and has no busy spinner."),
            error: StateEntry::Lacks("None. A chip always uses neutral raised colours."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let text = fixture.text("text").to_string();
        let (rect, _) = ui.allocate_exact_size(theme::KIT_CHIP_SIZE, Sense::hover());
        let _ = widgets::chip(ui, rect, &text);
    }
}

pub struct BoxButtonPart;

impl Part for BoxButtonPart {
    fn id(&self) -> &'static str {
        "box-button"
    }

    fn title(&self) -> &'static str {
        "Box button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "The framed neutral box, such as Cancel in a dialog's foot."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("words", "Cancel", "Label of the box.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A framed button has no spinner of its own."),
            error: StateEntry::Lacks("None. A framed button carries no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let _ = controls::box_button(ui, &words);
    }
}

pub struct DangerButtonPart;

impl Part for DangerButtonPart {
    fn id(&self) -> &'static str {
        "danger-button"
    }

    fn title(&self) -> &'static str {
        "Danger button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "The Power look: red words on the soft red fill with a red border."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("words", "Shut down", "Label of the press.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A busy press is disabled and says so in its words."),
            error: StateEntry::Lacks("None. It is red already."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let icon = Icon::Power.image(theme::ICON);
        let _ = controls::danger_button(ui, Some(icon), &words);
    }
}

pub struct CloseMarkPart;

impl Part for CloseMarkPart {
    fn id(&self) -> &'static str {
        "close-mark"
    }

    fn title(&self) -> &'static str {
        "Close mark"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "The one X that closes a tab, a note, a modal or a refused word."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "name",
            "Close",
            "Tooltip and accessible name.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A close mark closes at once."),
            error: StateEntry::Lacks("None. A close mark always uses muted ink."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let name = fixture.text("name").to_string();
        let _ = controls::close_mark(ui, &name);
    }
}

pub struct MainButtonPart;

impl Part for MainButtonPart {
    fn id(&self) -> &'static str {
        "main-button"
    }

    fn title(&self) -> &'static str {
        "Main button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "The one filled green box of a view, such as Start or Resume on a ticket row; lesser actions are links."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("words", "Start", "Label inside the box.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A press sends at once and the list reads again."),
            error: StateEntry::Lacks("None. A refused press says why in the status bar."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let _ = widgets::main_button(ui, &words);
    }
}

pub struct LinkPart;

impl Part for LinkPart {
    fn id(&self) -> &'static str {
        "link"
    }

    fn title(&self) -> &'static str {
        "Link"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Blue clickable words, with an optional external arrow icon; red when they end something."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("text", "Open on GitHub", "Clickable link text."),
            Setting::bool("external", true, "Adds the external arrow icon."),
            Setting::bool(
                "red",
                false,
                "Red words that end something (stop_link): Stop.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A text link has no busy state."),
            error: StateEntry::Lacks("None. A text link carries no error state."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let text = fixture.text("text").to_string();
        let external = fixture.bool("external");
        let _ = if fixture.bool("red") {
            widgets::stop_link(ui, &text)
        } else {
            widgets::link(ui, &text, external)
        };
    }
}

pub struct WebLinkPart;

impl Part for WebLinkPart {
    fn id(&self) -> &'static str {
        "web-link"
    }

    fn title(&self) -> &'static str {
        "Web link"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Hyperlink styled in body size that opens a URL in the default browser."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("words", "View docs", "Visible link text."),
            Setting::text(
                "url",
                "https://example.invalid",
                "Target URL opened on click.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A browser link opens a tab and has no busy state."),
            error: StateEntry::Lacks("None. A browser link has no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let url = fixture.text("url").to_string();
        controls::web_link(ui, &words, &url);
    }
}

pub struct RowButtonPart;

impl Part for RowButtonPart {
    fn id(&self) -> &'static str {
        "row-button"
    }

    fn title(&self) -> &'static str {
        "Row button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Borderless muted icon and words button for table rows and context menus."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "Park",
            "Button label beside the icon.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Row actions disable while work runs."),
            error: StateEntry::Lacks("None. A row button has no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let _ = controls::row_button(
            ui,
            Icon::Park.image(theme::ICON_BOX),
            &words,
            ui.is_enabled(),
            "Park this item",
            None,
        );
    }
}

pub struct QuietButtonPart;

impl Part for QuietButtonPart {
    fn id(&self) -> &'static str {
        "quiet-button"
    }

    fn title(&self) -> &'static str {
        "Quiet button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "Compact 22 by 22 icon button with a hover frame and tooltip."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "name",
            "Resume",
            "Tooltip and accessible name.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Quiet buttons disable while work runs."),
            error: StateEntry::Lacks("None. A quiet button carries no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let name = fixture.text("name").to_string();
        let _ = controls::quiet_button(
            ui,
            Icon::Play.image(theme::ICON_BOX),
            &name,
            &name,
            ui.is_enabled(),
            None,
        );
    }
}

pub struct StripeButtonPart;

impl Part for StripeButtonPart {
    fn id(&self) -> &'static str {
        "stripe-button"
    }

    fn title(&self) -> &'static str {
        "Side bar button"
    }

    fn kind(&self) -> PartKind {
        PartKind::Button
    }

    fn note(&self) -> &'static str {
        "A side bar's tool button, at rest and pressed, with and without its label; the developer edition's Dev chat is violet."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon"]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Lacks("None. A side bar button is never disabled."),
            busy: StateEntry::Lacks("None. A side bar button shows no spinner."),
            error: StateEntry::Lacks("None. A tool's errors are a badge on its button."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, _fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        egui::Frame::NONE
            .fill(t.side)
            .inner_margin(theme::SMALL_MARGIN)
            .show(ui, |ui| {
                for (name, icon, colours) in [
                    ("Chat", Icon::Comment, StripeColours::plain(t)),
                    ("Dev chat", Icon::DevChat, StripeColours::violet(t)),
                ] {
                    ui.horizontal(|ui| {
                        for picked in [false, true] {
                            for labelled in [true, false] {
                                let width = if labelled {
                                    StripeButton::labelled_width(ui, name)
                                } else {
                                    theme::TOOL_BUTTON
                                };
                                let _ = StripeButton {
                                    icon,
                                    name,
                                    label: labelled.then_some(name),
                                    width,
                                    badge: None,
                                    mark: TabMark::None,
                                    colours,
                                }
                                .show(ui, picked, Sense::click());
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    for mark in [TabMark::Unread, TabMark::Waits] {
                        for labelled in [true, false] {
                            let width = if labelled {
                                StripeButton::labelled_width(ui, "Dev chat")
                            } else {
                                theme::TOOL_BUTTON
                            };
                            let _ = StripeButton {
                                icon: Icon::DevChat,
                                name: "Dev chat",
                                label: labelled.then_some("Dev chat"),
                                width,
                                badge: None,
                                mark,
                                colours: StripeColours::violet(t),
                            }
                            .show(ui, false, Sense::click());
                        }
                    }
                });
            });
    }
}
