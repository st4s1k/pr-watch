use crate::draftrow::DraftRow;
use crate::kit::{
    Fixture, Part, PartKind, PartState, PartStates, Setting, SettingValue, StateEntry,
};
use crate::surface::{FieldKind, Held, Look, Node, Place};
use crate::surfaceview::{SurfaceGo, SurfaceView};
use egui::Ui;

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(ButtonSetPart),
        Box::new(DialogPart),
        Box::new(SwitchLinePart),
        Box::new(JiraCommentPart),
        Box::new(DraftRowPart),
    ]
}

const FIVE: PartStates = PartStates {
    normal: StateEntry::Shown,
    hover: StateEntry::Shown,
    disabled: StateEntry::Shown,
    busy: StateEntry::Shown,
    error: StateEntry::Shown,
};

struct Sample {
    root: Node,
    act: &'static str,
    fault: String,
}

impl Sample {
    fn text(words: &str) -> Node {
        Node::Text {
            words: words.to_owned(),
            caption: false,
        }
    }

    fn caption(words: &str) -> Node {
        Node::Text {
            words: words.to_owned(),
            caption: true,
        }
    }

    fn button(id: &str, words: &str, look: Look, acts: bool) -> Node {
        Node::Button {
            id: id.to_owned(),
            face: Box::new(Self::text(words)),
            look,
            acts,
            open: true,
        }
    }

    fn view_fault(state: PartState, fixture: &Fixture) -> String {
        if state == PartState::Error {
            fixture.text("fault").to_owned()
        } else {
            String::new()
        }
    }

    fn draw(self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let pressed = if state == PartState::Disabled {
            vec![self.act.to_owned()]
        } else {
            Vec::new()
        };
        let view = SurfaceView {
            root: &self.root,
            pressed: &pressed,
            busy: (state == PartState::Busy).then_some(self.act),
            fault: &self.fault,
            text: None,
        };
        if let Some(SurfaceGo::Write(id, held)) = view.show(ui) {
            match (fixture.get_mut(&id), held) {
                (Some(SettingValue::Text(was)), Held::Text(now)) => *was = now,
                (Some(SettingValue::Bool(was)), Held::Flag(now)) => *was = now,
                _ => {}
            }
        }
    }
}

pub struct ButtonSetPart;

impl Part for ButtonSetPart {
    fn id(&self) -> &'static str {
        "widget-buttons"
    }

    fn title(&self) -> &'static str {
        "Widget: button set"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "A chat widget of buttons the session offers; a press goes back to the session, Chat about this closes it."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["main-button", "link", "spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("main", "Create it", "The main act."),
            Setting::text("second", "Open draft", "A plain act."),
            Setting::text("third", "Not now", "A lesser act, as a link."),
            Setting::text(
                "fault",
                "Jira refused: Summary is required.",
                "The refusal shown in Error.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        FIVE
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let root = Node::Row {
            children: vec![
                Sample::button("main", fixture.text("main"), Look::Main, true),
                Sample::button("second", fixture.text("second"), Look::Plain, true),
                Sample::button("third", fixture.text("third"), Look::Link, true),
            ],
            place: Place::Start,
        };
        let fault = Sample::view_fault(state, fixture);
        Sample {
            root,
            act: "main",
            fault,
        }
        .draw(ui, state, fixture);
    }
}

pub struct DialogPart;

impl Part for DialogPart {
    fn id(&self) -> &'static str {
        "widget-dialog"
    }

    fn title(&self) -> &'static str {
        "Widget: dialog"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "A chat widget that asks for values; Save sends them to the session, a failing check shows under its field."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["main-button", "checkbox", "spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Rename the PR", "The dialog's first line."),
            Setting::text("summary", "Add the orders export", "The field's value."),
            Setting::bool("notify", true, "The box's tick."),
            Setting::text(
                "fault",
                "Write a title.",
                "The field's check message in Error.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        FIVE
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let fault = Sample::view_fault(state, fixture);
        let root = Node::Card(Box::new(Node::Column {
            children: vec![
                Sample::text(fixture.text("title")),
                Node::TextField {
                    id: "summary".to_owned(),
                    label: "Title".to_owned(),
                    value: fixture.text("summary").to_owned(),
                    hint: "The PR's title".to_owned(),
                    kind: FieldKind::Short,
                    fault,
                },
                Node::CheckBox {
                    id: "notify".to_owned(),
                    label: "Tell the reviewers".to_owned(),
                    on: fixture.bool("notify"),
                    fault: String::new(),
                },
                Node::Row {
                    children: vec![
                        Sample::button("save", "Save", Look::Main, true),
                        Sample::button("cancel", "Cancel", Look::Plain, true),
                    ],
                    place: Place::Start,
                },
            ],
            place: Place::Start,
        }));
        Sample {
            root,
            act: "save",
            fault: String::new(),
        }
        .draw(ui, state, fixture);
    }
}

pub struct SwitchLinePart;

impl Part for SwitchLinePart {
    fn id(&self) -> &'static str {
        "widget-switch"
    }

    fn title(&self) -> &'static str {
        "Widget: switch line"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "A chat widget that only informs, such as a switch the session flipped; it closes by Dismiss."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["link", "spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("line", "Auto-fix is on for api #230.", "What changed."),
            Setting::text("when", "You via chat, 14:02", "Who and when."),
            Setting::text(
                "fault",
                "The card moved meanwhile; nothing changed.",
                "The refusal shown in Error.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        FIVE
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let root = Node::Column {
            children: vec![
                Sample::text(fixture.text("line")),
                Sample::caption(fixture.text("when")),
                Sample::button("open", "Open the PR", Look::Link, false),
            ],
            place: Place::Start,
        };
        let fault = Sample::view_fault(state, fixture);
        Sample {
            root,
            act: "open",
            fault,
        }
        .draw(ui, state, fixture);
    }
}

pub struct JiraCommentPart;

impl Part for JiraCommentPart {
    fn id(&self) -> &'static str {
        "widget-jira-comment"
    }

    fn title(&self) -> &'static str {
        "Widget: Jira comment"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "A chat widget with a comment the session drafted; Post it sends the press to the session, which posts it."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["main-button", "spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("key", "API-8120", "The ticket the comment goes on."),
            Setting::text(
                "body",
                "The export is merged; QA can start on staging.",
                "The comment.",
            ),
            Setting::text(
                "fault",
                "Jira refused the comment.",
                "The refusal shown in Error.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        FIVE
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let root = Node::Card(Box::new(Node::Column {
            children: vec![
                Sample::caption(&format!("Comment on {}", fixture.text("key"))),
                Sample::text(fixture.text("body")),
                Node::Row {
                    children: vec![Sample::button("post", "Post it", Look::Main, true)],
                    place: Place::End,
                },
            ],
            place: Place::Start,
        }));
        let fault = Sample::view_fault(state, fixture);
        Sample {
            root,
            act: "post",
            fault,
        }
        .draw(ui, state, fixture);
    }
}

pub struct DraftRowPart;

impl Part for DraftRowPart {
    fn id(&self) -> &'static str {
        "widget-draft-row"
    }

    fn title(&self) -> &'static str {
        "Widget: draft row"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "The ticket draft's row above the chat's box; Create it writes Jira, and after it the row says the key with Open in Jira."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["main-button", "link"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Add the orders export", "The draft's title."),
            Setting::text("answers", "", "The ask this draft answers."),
            Setting::text("needs", "Jira still needs: Team", "What Jira still needs."),
            Setting::text(
                "fault",
                "Jira refused: Summary is required.",
                "The refusal shown in Error.",
            ),
            Setting::bool("made", false, "Shows the row after the ticket is made."),
        ]
    }

    fn states(&self) -> PartStates {
        FIVE
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let refusal = Sample::view_fault(state, fixture);
        let row = if fixture.bool("made") {
            DraftRow::Made {
                message: "API-8141 created.",
                link: "https://jira.example/browse/API-8141",
            }
        } else {
            DraftRow::Open {
                heading: "New Task",
                place: "in api",
                title: fixture.text("title"),
                answers: fixture.text("answers"),
                needs: fixture.text("needs"),
                refusal: &refusal,
                press: "Create it",
                busy: state == PartState::Busy,
                presses: true,
            }
        };
        let enabled = state != PartState::Disabled;
        ui.add_enabled_ui(enabled, |ui| row.show(ui));
    }
}
