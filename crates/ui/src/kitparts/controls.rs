// Interactive menus, folds, switches, and checkboxes of `prw-ui` for the UI kit catalog.
use super::choices::Choices;
use crate::controls::{self, Barred};
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::theme;
use crate::widgets;
use egui::{Sense, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(DropdownPart),
        Box::new(FoldHeaderPart),
        Box::new(CaretPart),
        Box::new(SwitchPart),
        Box::new(BoardSwitchPart),
        Box::new(CheckboxPart),
    ]
}

/// UI kit entry for `controls::dropdown_with`
pub struct DropdownPart;

impl Part for DropdownPart {
    fn id(&self) -> &'static str {
        "dropdown"
    }

    fn title(&self) -> &'static str {
        "Dropdown"
    }

    fn kind(&self) -> PartKind {
        PartKind::Menu
    }

    fn note(&self) -> &'static str {
        "Flat borderless dropdown face that lights on hover and supports notes and barred options."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::choice(
                "selected",
                0,
                Choices::INTERVALS,
                "Currently chosen option.",
            ),
            Setting::bool("barred", false, "Greys out the last option as unavailable."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A dropdown has no busy state of its own."),
            error: StateEntry::Lacks(
                "None. A dropdown has no error style; invalid picks are barred options instead.",
            ),
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let shown = fixture.choice("selected").to_string();
        let barred_list = if fixture.bool("barred") {
            vec!["15m".to_string()]
        } else {
            Vec::new()
        };
        let barred = Barred {
            options: &barred_list,
            note: "not allowed",
        };
        let name = format!("Interval ({})", state.title());
        if let Some(picked) = controls::dropdown_with(
            ui,
            &name,
            &shown,
            Choices::INTERVALS,
            &[],
            Some("Time between checks"),
            &barred,
            |ui, rect, open| widgets::caret(ui, rect.center(), open),
        ) {
            fixture.set_choice("selected", &picked);
        }
    }
}

/// UI kit entry for `widgets::fold_header`
pub struct FoldHeaderPart;

impl Part for FoldHeaderPart {
    fn id(&self) -> &'static str {
        "fold-header"
    }

    fn title(&self) -> &'static str {
        "Fold header"
    }

    fn kind(&self) -> PartKind {
        PartKind::Fold
    }

    fn note(&self) -> &'static str {
        "Full-width collapsible group header with a caret, title, count, optional note and optional link. A long title is cut to keep the rest."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["caret", "web-link"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Your turn", "Group heading text."),
            Setting::text("count", "3", "Count shown after the title."),
            Setting::text("lead", "You:", "First word of the note, empty for none."),
            Setting::bool("warm", true, "Whether the lead word is amber, not faint."),
            Setting::text("note", "private reviews", "Faint words of the note."),
            Setting::text(
                "link",
                "API-7",
                "Words of the link at the right edge, empty for none.",
            ),
            Setting::text("url", "https://example.invalid", "Address the link opens."),
            Setting::bool("open", true, "Whether the fold arrow points down."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A fold header only opens or closes its group."),
            error: StateEntry::Lacks("None. A fold header carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let count = fixture.text("count").to_string();
        let note = widgets::FoldNote {
            lead: fixture.text("lead"),
            warm: fixture.bool("warm"),
            rest: fixture.text("note"),
        };
        let link = Some((fixture.text("link"), fixture.text("url")))
            .filter(|(words, _)| !words.is_empty());
        let mut open = fixture.bool("open");
        widgets::fold_header(ui, &title, &count, note, link, &mut open);
        fixture.set_bool("open", open);
    }
}

/// UI kit entry for `widgets::caret`
pub struct CaretPart;

impl Part for CaretPart {
    fn id(&self) -> &'static str {
        "caret"
    }

    fn title(&self) -> &'static str {
        "Caret"
    }

    fn kind(&self) -> PartKind {
        PartKind::Fold
    }

    fn note(&self) -> &'static str {
        "Painted fold arrow pointing right when closed and down when open."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::bool(
            "open",
            true,
            "Points down when open, right when closed.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The caret is a painted glyph; its parent fold header handles hover.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A fold arrow has no busy animation."),
            error: StateEntry::Lacks("None. A fold arrow always uses muted ink."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let open = fixture.bool("open");
        let (rect, _) = ui.allocate_exact_size(theme::KIT_MARK_SIZE, Sense::hover());
        widgets::caret(ui, rect.center(), open);
    }
}

/// UI kit entry for `widgets::switch`
pub struct SwitchPart;

impl Part for SwitchPart {
    fn id(&self) -> &'static str {
        "switch"
    }

    fn title(&self) -> &'static str {
        "Switch"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Window on/off toggle switch with an animated sliding knob and green active track."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("label", "Auto review", "Accessible name of the switch."),
            Setting::bool("on", true, "Current on/off state."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The window switch keeps its track colour unchanged on hover.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A toggle switch shows no busy spinner."),
            error: StateEntry::Lacks("None. A toggle switch carries no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let label = fixture.text("label").to_string();
        let mut on = fixture.bool("on");
        let _ = widgets::switch(ui, &mut on, &label);
        fixture.set_bool("on", on);
    }
}

/// UI kit entry for `controls::switch`
pub struct BoardSwitchPart;

impl Part for BoardSwitchPart {
    fn id(&self) -> &'static str {
        "board-switch"
    }

    fn title(&self) -> &'static str {
        "Board switch"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Toggle switch with a blue active track, hover outline, and tooltip text."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("name", "Watchers", "Accessible name of the switch."),
            Setting::bool("on", true, "Current on/off state."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A toggle switch shows no busy spinner."),
            error: StateEntry::Lacks("None. A toggle switch carries no error style."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let name = fixture.text("name").to_string();
        let mut on = fixture.bool("on");
        let _ = controls::switch(ui, &mut on, &name, "Turns background watchers on or off");
        fixture.set_bool("on", on);
    }
}

/// UI kit entry for `controls::checkbox`
pub struct CheckboxPart;

impl Part for CheckboxPart {
    fn id(&self) -> &'static str {
        "checkbox"
    }

    fn title(&self) -> &'static str {
        "Checkbox"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Standard checkbox framed with a 1 px hairline border at rest and under the pointer."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("words", "Include drafts", "Label beside the checkbox."),
            Setting::bool("on", true, "Checked state."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The checkbox keeps its hairline border unchanged on hover.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A checkbox has no busy state."),
            error: StateEntry::Lacks("None. A checkbox carries no error border."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        let mut on = fixture.bool("on");
        let _ = controls::checkbox(ui, &mut on, &words);
        fixture.set_bool("on", on);
    }
}
