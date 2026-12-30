use super::choices::Choices;
use crate::controls;
use crate::icons::Icon;
use crate::inline::{InlineText, Piece};
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::labelplate::LabelPlate;
use crate::parts;
use crate::spin::Spin;
use crate::stepbar::{step_bar, Seg};
use crate::tabs::{TabMark, TabStrip};
use crate::theme::{self, Tone};
use crate::widgets::{self, Mark};
use egui::{Rect, Sense, Ui};
use num_traits::ToPrimitive;

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(CalloutPart),
        Box::new(PillPart),
        Box::new(BadgePart),
        Box::new(RowMarkPart),
        Box::new(DotPart),
        Box::new(StatusDotPart),
        Box::new(StatusPart),
        Box::new(SpinnerPart),
        Box::new(IconGlyphPart),
        Box::new(CutTextPart),
        Box::new(QuietTextPart),
        Box::new(SelectableTextPart),
        Box::new(InlinePiecesPart),
        Box::new(CodeBlockPart),
        Box::new(StepBarPart),
        Box::new(ChatTabPart),
        Box::new(LabelPlatePart),
    ]
}

pub struct CalloutPart;

impl Part for CalloutPart {
    fn id(&self) -> &'static str {
        "callout"
    }

    fn title(&self) -> &'static str {
        "Callout"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "Single-line notice bar with a tone colour, leading icon, title, and muted detail."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon", "cut-text"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Paused", "Bold notice title."),
            Setting::text(
                "detail",
                "Resumes at 08:00",
                "Muted detail after the title.",
            ),
            Setting::choice("tone", 3, Choices::TONES, "Tone colour for the title."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A callout is non-interactive notice text."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A callout uses a static icon, not a spinner."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let title = fixture.text("title").to_string();
        let detail = fixture.text("detail").to_string();
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        parts::callout(ui, tone, Icon::Warning.image(theme::ICON), &title, &detail);
    }
}

pub struct PillPart;

impl Part for PillPart {
    fn id(&self) -> &'static str {
        "pill"
    }

    fn title(&self) -> &'static str {
        "Pill"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Compact status pill in a tone wash, with an optional leading spinner when busy."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["spinner"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("words", "Running", "Words painted inside the pill."),
            Setting::choice("tone", 2, Choices::TONES, "Tone wash and ink colour."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A status pill is non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let tone = tone_for(state, fixture);
        parts::pill(ui, fixture.text("words"), tone, state == PartState::Busy);
    }
}

fn tone_for(state: PartState, fixture: &Fixture) -> Tone {
    if state == PartState::Error {
        Tone::Red
    } else {
        Choices::tone(fixture.choice("tone"))
    }
}

pub struct BadgePart;

impl Part for BadgePart {
    fn id(&self) -> &'static str {
        "badge"
    }

    fn title(&self) -> &'static str {
        "Badge"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Small count box painted in amber for waiting counts, muted for a plain count or red for errors."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("text", "2", "Short count inside the badge."),
            Setting::choice(
                "tone",
                3,
                Choices::TONES,
                "Amber for waiting, muted for a plain count, red for errors.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A count badge is painted and non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A count badge displays numbers only."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let tone = tone_for(state, fixture);
        let (rect, _) = ui.allocate_exact_size(theme::KIT_BADGE_SIZE, Sense::hover());
        widgets::badge(ui, rect, fixture.text("text"), tone);
    }
}

pub struct RowMarkPart;

impl Part for RowMarkPart {
    fn id(&self) -> &'static str {
        "row-mark"
    }

    fn title(&self) -> &'static str {
        "Row mark"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Row status mark painted as a ringed dot, a red diamond, or a hollow circle."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::choice("shape", 0, Choices::MARK_KINDS, "Mark geometry."),
            Setting::choice("tone", 3, Choices::TONES, "Ring dot tone."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A row mark is decorative and has no hover state."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let tone = Choices::tone(fixture.choice("tone"));
        let mark = match state {
            PartState::Busy => Mark::Ring(Tone::Blue),
            PartState::Error => Mark::Diamond,
            PartState::Normal | PartState::Hover | PartState::Disabled => {
                match fixture.choice("shape") {
                    "Diamond" => Mark::Diamond,
                    "Hollow" => Mark::Hollow,
                    _ => Mark::Ring(tone),
                }
            }
        };
        let (rect, _) = ui.allocate_exact_size(theme::KIT_MARK_SIZE, Sense::hover());
        widgets::mark(ui, rect.center(), mark);
    }
}

pub struct DotPart;

impl Part for DotPart {
    fn id(&self) -> &'static str {
        "dot"
    }

    fn title(&self) -> &'static str {
        "Dot"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Small filled circular dot used beside status bar queues."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::choice(
            "tone",
            2,
            Choices::TONES,
            "Dot colour token.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A painted dot is non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A static dot does not spin."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        let (rect, _) = ui.allocate_exact_size(theme::KIT_MARK_SIZE, Sense::hover());
        widgets::dot(ui, rect.center(), tone.colour(t));
    }
}

pub struct StatusDotPart;

impl Part for StatusDotPart {
    fn id(&self) -> &'static str {
        "status-dot"
    }

    fn title(&self) -> &'static str {
        "Status dot"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Allocated status dot painted filled for active items or stroked for idle ones."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::bool("filled", true, "Filled circle when active, ring when idle."),
            Setting::choice("tone", 4, Choices::TONES, "Dot colour token."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A status dot has no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let filled = fixture.bool("filled");
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        if state == PartState::Busy {
            controls::breathing_dot(ui, tone.colour(t));
        } else {
            controls::dot(ui, tone.colour(t), filled);
        }
    }
}

pub struct SpinnerPart;

impl Part for SpinnerPart {
    fn id(&self) -> &'static str {
        "spinner"
    }

    fn title(&self) -> &'static str {
        "Spinner"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Turning busy arc that requests repaints at 30 fps only while visible."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::choice(
            "tone",
            2,
            Choices::TONES,
            "Arc colour token.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Lacks(
                "None. A spinner represents ongoing work and appears only while busy.",
            ),
            hover: StateEntry::Lacks("None. A spinner is non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        Spin::spinner(ui, theme::KIT_SPINNER, tone.colour(t));
    }
}

pub struct IconGlyphPart;

impl Part for IconGlyphPart {
    fn id(&self) -> &'static str {
        "icon"
    }

    fn title(&self) -> &'static str {
        "Icon"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "16 by 16 monochrome SVG line icon tinted to the active palette colour."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::choice("icon", 0, Choices::ICONS, "Glyph to render."),
            Setting::choice("tone", 0, Choices::TONES, "Tint colour token."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A bare icon glyph has no hover state of its own."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Icons are static SVGs; use Spinner for busy work."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let icon = Choices::icon(fixture.choice("icon"));
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        let (rect, _) = ui.allocate_exact_size(theme::KIT_ICON_SAMPLE, Sense::hover());
        let box_rect = Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON));
        icon.paint(ui, box_rect, tone.colour(t));
    }
}

pub struct CutTextPart;

impl Part for CutTextPart {
    fn id(&self) -> &'static str {
        "cut-text"
    }

    fn title(&self) -> &'static str {
        "Cut text"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Single-line text with inline backtick code that truncates while keeping trailing times whole."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "Check `prw` status 14:41",
            "Line with optional inline code and trailing time.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. Cut text only opens a tooltip when elided and has no hover fill.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Plain text has no busy state."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let words = fixture.text("words").to_string();
        let colour = if state == PartState::Error {
            t.red
        } else {
            t.text
        };
        ui.set_max_width(theme::KIT_CUT_WIDTH);
        parts::cut(ui, &words, theme::regular(theme::BODY), colour);
    }
}

pub struct QuietTextPart;

impl Part for QuietTextPart {
    fn id(&self) -> &'static str {
        "quiet-text"
    }

    fn title(&self) -> &'static str {
        "Quiet text"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Muted single-line text using the same truncation and tooltip behaviour as Cut text."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["cut-text"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "Checked 20 s ago",
            "Muted single-line text.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Quiet text is read-only and has no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Quiet text has no busy state."),
            error: StateEntry::Lacks("None. Quiet text is always muted or faint."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let words = fixture.text("words").to_string();
        ui.set_max_width(theme::KIT_CUT_WIDTH);
        parts::quiet(ui, words, t.muted);
    }
}

pub struct SelectableTextPart;

impl Part for SelectableTextPart {
    fn id(&self) -> &'static str {
        "selectable-text"
    }

    fn title(&self) -> &'static str {
        "Selectable text"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Single-line label that lets the user select and copy text, eliding with an ellipsis."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "prw-window/src/uikit.rs",
            "Text the user can select and copy.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Selectable text uses the text cursor, no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Selectable text has no busy state."),
            error: StateEntry::Lacks("None. Selectable text carries no error colour."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let words = fixture.text("words").to_string();
        ui.set_max_width(theme::KIT_CUT_WIDTH);
        ui.add(widgets::selectable(words));
    }
}

pub struct InlinePiecesPart;

impl Part for InlinePiecesPart {
    fn id(&self) -> &'static str {
        "inline-pieces"
    }

    fn title(&self) -> &'static str {
        "Inline pieces"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Wrapped text with code pieces: a light box with a thin edge round each, in one look everywhere."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("lead", "A event with ce_type ", "Plain text before code."),
            Setting::text("code", "a-b.v1", "Inline code span in monospace."),
            Setting::text("tail", " adds it", "Plain text after code."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Inline pieces are read-only text with no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Inline pieces have no busy state."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let colour = if state == PartState::Error {
            t.red
        } else {
            t.text
        };
        let pieces = vec![
            Piece::Text(fixture.text("lead").to_string()),
            Piece::Code(fixture.text("code").to_string()),
            Piece::Text(fixture.text("tail").to_string()),
        ];
        ui.set_max_width(theme::KIT_INLINE_WIDTH);
        InlineText::draw(ui, &pieces, colour);
    }
}

const STEP_PARTS: usize = 9;

pub struct StepBarPart;

impl Part for StepBarPart {
    fn id(&self) -> &'static str {
        "step-bar"
    }

    fn title(&self) -> &'static str {
        "Step bar"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "Thin bar of nine equal parts: green done, blue running, amber held, grey to come."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::number(
                "done",
                4.0,
                "How many parts from the left are done (0 to 9).",
            ),
            Setting::bool(
                "held",
                false,
                "The running part is amber: the run is paused.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The bar only shows progress; its steps are listed under it.",
            ),
            disabled: StateEntry::Lacks(
                "None. A paused run shows its part in amber, not as a disabled control.",
            ),
            busy: StateEntry::Shown,
            error: StateEntry::Lacks(
                "None. A problem in a step shows in the step list, not in the bar.",
            ),
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let done = fixture
            .number("done")
            .max(0.0)
            .to_usize()
            .unwrap_or(usize::MAX)
            .min(STEP_PARTS);
        let running = if state != PartState::Busy && fixture.bool("held") {
            Seg::Held
        } else {
            Seg::Now
        };
        let segs: Vec<Seg> = (0..STEP_PARTS)
            .map(|at| match at.cmp(&done) {
                std::cmp::Ordering::Less => Seg::Done,
                std::cmp::Ordering::Equal => running,
                std::cmp::Ordering::Greater => Seg::Wait,
            })
            .collect();
        ui.scope(|ui| {
            ui.set_max_width(theme::KIT_INLINE_WIDTH);
            step_bar(ui, "Review steps", &segs);
        });
    }
}

pub struct CodeBlockPart;

impl Part for CodeBlockPart {
    fn id(&self) -> &'static str {
        "code-block"
    }

    fn title(&self) -> &'static str {
        "Code block"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Fenced code box on code_bg with monospace selectable text and a Copy code icon button."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["icon-button"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "code",
            "let count = 1;\nprintln!(\"{count}\");",
            "Code lines inside the block.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Copying runs at once with no wait."),
            error: StateEntry::Lacks("None. A code block only shows and copies text."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let code = fixture.text("code").to_string();
        ui.scope(|ui| {
            ui.set_max_width(theme::KIT_INLINE_WIDTH);
            crate::codeblock::CodeBlock::show(ui, &code);
        });
    }
}

pub struct ChatTabPart;

impl Part for ChatTabPart {
    fn id(&self) -> &'static str {
        "chat-tab"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Chat"]
    }

    fn title(&self) -> &'static str {
        "Chat tab"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "The chat dock's tab strip: a mark, the title and a hide cross per tab, New chat, then a list for the rest."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["dot", "icon"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("title", "PRJ-7", "The tab's title.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Shown,
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let mark = match state {
            PartState::Normal => TabMark::Unread,
            PartState::Hover => TabMark::Waits,
            PartState::Disabled => TabMark::Stopped,
            PartState::Busy => TabMark::Working,
            PartState::Error => TabMark::Ended,
        };
        let tabs = [
            (fixture.text("title").to_string(), mark),
            ("Chat".to_string(), TabMark::None),
        ];
        TabStrip {
            tabs: &tabs,
            picked: 0,
            dot: Some((1, theme::tokens(ui.ctx()).violet)),
        }
        .show(ui);
    }
}

pub struct StatusPart;

impl Part for StatusPart {
    fn id(&self) -> &'static str {
        "status"
    }

    fn title(&self) -> &'static str {
        "Status"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Jira status as a dot in its kind colour followed by body or muted words."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["dot"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A status is static row text and dot."),
            disabled: StateEntry::Lacks("None. Done statuses read in muted ink."),
            busy: StateEntry::Lacks("None. A status has no busy spinner."),
            error: StateEntry::Lacks("None. Blocked statuses use the red dot."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, _fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let rows = [
            (t.bg, "bg"),
            (t.panel, "panel"),
            (t.selected, "selected"),
            (t.hover, "hover"),
        ];
        let items = [
            ("To Do", t.muted, false),
            ("In Progress", t.prwatch, false),
            ("In Review", t.violet, false),
            ("Blocked", t.red, false),
            ("Done", t.green, true),
        ];
        for (ground, name) in rows {
            egui::Frame::NONE
                .fill(ground)
                .inner_margin(theme::SMALL_MARGIN)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(name).color(t.faint));
                        for (words, dot, muted) in items {
                            widgets::status(ui, words, dot, muted);
                        }
                    });
                });
        }
    }
}

pub struct LabelPlatePart;

impl Part for LabelPlatePart {
    fn id(&self) -> &'static str {
        "label-plate"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Stages"]
    }

    fn title(&self) -> &'static str {
        "Label plate"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Panel-filled rounded backdrop behind diagram labels so crossing lines stay behind text."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "words",
            "API-214",
            "Short key painted on the backdrop plate.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A diagram label plate is painted and non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A diagram label plate has no busy state."),
            error: StateEntry::Lacks("None. A diagram label plate uses panel ground and text ink."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(theme::KIT_CUT_WIDTH, theme::ROW), Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.center().y,
            egui::Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let galley = ui.painter().layout_no_wrap(
            fixture.text("words").to_string(),
            theme::semibold(theme::MAP_KEY),
            t.text,
        );
        let pos = egui::Pos2::new(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        );
        LabelPlate::paint(ui.painter(), t, pos, galley, t.text);
    }
}
