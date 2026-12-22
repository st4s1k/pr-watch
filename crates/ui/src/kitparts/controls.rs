use super::choices::Choices;
use crate::controls::{self, Barred};
use crate::kit::{
    Fixture, Part, PartKind, PartState, PartStates, Setting, SettingValue, StateEntry,
};
use crate::summaryfold::SummaryFold;
use crate::theme;
use crate::widgets;
use egui::{Role, Sense, Ui};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(DropdownPart),
        Box::new(FoldHeaderPart),
        Box::new(GroupFoldPart),
        Box::new(SummaryFoldPart),
        Box::new(CaretPart),
        Box::new(SwitchPart),
        Box::new(BoardSwitchPart),
        Box::new(CheckboxPart),
        Box::new(StoryHeadPart),
        Box::new(TextFieldPart),
        Box::new(MenuPart),
        Box::new(TooltipPart),
        Box::new(ScrollBarPart),
    ]
}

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
        ) {
            fixture.set_choice("selected", &picked);
        }
    }
}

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
            ..widgets::FoldNote::default()
        };
        let link = Some((fixture.text("link"), fixture.text("url")))
            .filter(|(words, _)| !words.is_empty());
        let mut open = fixture.bool("open");
        widgets::fold_header(ui, &title, &count, note, link, &mut open);
        fixture.set_bool("open", open);
    }
}

pub struct GroupFoldPart;

impl Part for GroupFoldPart {
    fn id(&self) -> &'static str {
        "group-fold"
    }

    fn title(&self) -> &'static str {
        "Group fold"
    }

    fn kind(&self) -> PartKind {
        PartKind::Fold
    }

    fn note(&self) -> &'static str {
        "The fold inside a fold header: one column in, no fill, small words, and a line under it while shut."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["caret"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Pending", "Group name."),
            Setting::text("count", "3", "Count shown after the name."),
            Setting::text("note", "ended Wed 11 Nov", "Faint words after the count."),
            Setting::bool("open", false, "Whether the fold arrow points down."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A group fold only opens or closes its group."),
            error: StateEntry::Lacks("None. A group fold carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let count = fixture.text("count").to_string();
        let note = fixture.text("note").to_string();
        let mut open = fixture.bool("open");
        widgets::group_fold(ui, &title, &count, &note, &mut open);
        fixture.set_bool("open", open);
    }
}

pub struct SummaryFoldPart;

impl Part for SummaryFoldPart {
    fn id(&self) -> &'static str {
        "summary-fold"
    }

    fn title(&self) -> &'static str {
        "Summary fold"
    }

    fn kind(&self) -> PartKind {
        PartKind::Fold
    }

    fn note(&self) -> &'static str {
        "One-line collapsible section header with caret, title, optional count, right-aligned hint and bottom hairline."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["caret"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Reviewers", "Section name."),
            Setting::text("count", "3", "Optional count after the title."),
            Setting::text(
                "hint",
                "2 pending",
                "Faint summary aligned to the right edge.",
            ),
            Setting::bool("open", false, "Whether the fold arrow points down."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A summary fold only opens or closes its section."),
            error: StateEntry::Lacks("None. A summary fold carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let count = fixture.text("count").to_string();
        let hint = fixture.text("hint").to_string();
        let mut open = fixture.bool("open");
        widgets::summary_fold(ui, &title, &count, &hint, &mut open);
        if open {
            SummaryFold::body(ui, |ui| ui.label("What the section holds"));
        }
        fixture.set_bool("open", open);
    }
}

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
        both_ways(ui, fixture, &label, |ui, on, name| {
            let _ = widgets::switch(ui, on, name);
        });
    }
}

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
        both_ways(ui, fixture, &name, |ui, on, name| {
            let _ = controls::switch(ui, on, name, "Turns background watchers on or off");
        });
    }
}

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
        both_ways(ui, fixture, &words, |ui, on, words| {
            let _ = controls::checkbox(ui, on, words);
        });
    }
}

fn both_ways(
    ui: &mut Ui,
    fixture: &mut Fixture,
    name: &str,
    mut draw: impl FnMut(&mut Ui, &mut bool, &str),
) {
    let before = fixture.bool("on");
    let mut on = before;
    let mut other = !before;
    let other_name = format!("{name}, the other way");
    ui.horizontal(|ui| {
        draw(ui, &mut on, name);
        draw(ui, &mut other, &other_name);
    });
    let flipped = on != before || other == before;
    fixture.set_bool("on", before != flipped);
}

pub struct StoryHeadPart;

impl Part for StoryHeadPart {
    fn id(&self) -> &'static str {
        "story-head"
    }

    fn title(&self) -> &'static str {
        "Story head"
    }

    fn kind(&self) -> PartKind {
        PartKind::Fold
    }

    fn note(&self) -> &'static str {
        "A story's fold on My tickets and My PRs: the story band, its caret, its title and count."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["caret"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "API-12 Billing export", "Story title."),
            Setting::text("count", "3", "Count shown after the title."),
            Setting::bool("open", true, "Whether the fold arrow points down."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A story head only opens or closes its story."),
            error: StateEntry::Lacks("None. A story head carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let count = fixture.text("count").to_string();
        let mut open = fixture.bool("open");
        let _ = widgets::story_header(
            ui,
            &title,
            &count,
            widgets::FoldNote::default(),
            None,
            &mut open,
        );
        fixture.set_bool("open", open);
    }
}

pub struct TextFieldPart;

impl Part for TextFieldPart {
    fn id(&self) -> &'static str {
        "text-field"
    }

    fn title(&self) -> &'static str {
        "Text field"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "A one-line text field with its hint, as Settings and the chat's forms draw it."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("text", "acme/api", "Words in the field."),
            Setting::text("hint", "owner/repo", "Hint shown while the field is empty."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A text field has no busy state."),
            error: StateEntry::Lacks("None. A refused value says why beside the field."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let mut text = fixture.text("text").to_string();
        let hint = fixture.text("hint").to_string();
        let mut empty = String::new();
        ui.horizontal(|ui| {
            for (words, name) in [(&mut text, "Repo"), (&mut empty, "Repo, empty")] {
                let field = egui::TextEdit::singleline(words)
                    .hint_text(hint.as_str())
                    .desired_width(theme::KIT_FIELD_WIDTH);
                let response = ui.add(field);
                let value = words.clone();
                response.widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(Role::TextInput, true, name);
                    info.current_text_value = Some(value.clone());
                    info
                });
            }
        });
        fixture.set("text", SettingValue::Text(text));
    }
}

pub struct MenuPart;

impl Part for MenuPart {
    fn id(&self) -> &'static str {
        "menu"
    }

    fn title(&self) -> &'static str {
        "Menu"
    }

    fn kind(&self) -> PartKind {
        PartKind::Menu
    }

    fn note(&self) -> &'static str {
        "An open menu or combo list: its frame and its rows, the chosen one lit."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::choice(
            "selected",
            0,
            Choices::INTERVALS,
            "The lit row.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A menu closes when a row is picked."),
            error: StateEntry::Lacks("None. A barred row is greyed, the menu has no error."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let chosen = fixture.choice("selected").to_string();
        egui::Frame::menu(ui.style()).show(ui, |ui| {
            ui.set_width(theme::KIT_FIELD_WIDTH);
            for option in Choices::INTERVALS {
                if controls::menu_item_checked(ui, option, *option == chosen).clicked() {
                    fixture.set_choice("selected", option);
                }
            }
        });
    }
}

pub struct TooltipPart;

impl Part for TooltipPart {
    fn id(&self) -> &'static str {
        "tooltip"
    }

    fn title(&self) -> &'static str {
        "Tooltip"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "The hover text's frame and words, as a control's tooltip draws them."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "Signed in to GitHub",
            "Words of the tooltip.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A tooltip is the hover itself."),
            disabled: StateEntry::Lacks("None. A tooltip has no disabled look."),
            busy: StateEntry::Lacks("None. A tooltip is static words."),
            error: StateEntry::Lacks("None. A tooltip carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.label(words);
        });
    }
}

pub struct ScrollBarPart;

impl Part for ScrollBarPart {
    fn id(&self) -> &'static str {
        "scroll-bar"
    }

    fn title(&self) -> &'static str {
        "Scroll bar"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "A list taller than its pane, with its scroll bar always shown."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("row", "Row", "Words of each row.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Lacks("None. A scroll bar scrolls in every state."),
            busy: StateEntry::Lacks("None. A scroll bar has no busy state."),
            error: StateEntry::Lacks("None. A scroll bar carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let row = fixture.text("row").to_string();
        let hovered = state == PartState::Hover || theme::forced_hover(ui.ctx());
        ui.scope(|ui| {
            let scroll = &mut ui.spacing_mut().scroll;
            if hovered {
                scroll.dormant_background_opacity = scroll.interact_background_opacity;
                scroll.dormant_handle_opacity = scroll.interact_handle_opacity;
                scroll.floating_width = scroll.bar_width;
            } else {
                scroll.dormant_background_opacity = scroll.active_background_opacity;
                scroll.dormant_handle_opacity = scroll.active_handle_opacity;
            }
            egui::ScrollArea::vertical()
                .id_salt(("kit-scroll", state))
                .max_height(theme::KIT_PLOT_HEIGHT)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    ui.set_width(theme::KIT_FIELD_WIDTH);
                    for n in 1..=theme::KIT_SCROLL_ROWS {
                        ui.label(format!("{row} {n}"));
                    }
                });
        });
    }
}
