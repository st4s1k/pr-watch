use eframe::egui::{Event, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::claudetool::{
    ClaudeAnswer, ClaudeState, Editor, EditorKey, Instruction, InstructionAdd, InstructionEdit,
    InstructionReply, Instructions, LearnedEditor, LearnedFile, SwitchOutcome,
};
use prw_window::editing::{Draft, Editing};
use prw_window::prw::Prw;
use std::cell::RefCell;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;

struct OkPrw;

fn ok() -> Receiver<Result<InstructionReply, String>> {
    let (send, receive) = sync_channel(1);
    let _ = send.send(Ok(InstructionReply {
        ok: true,
        ..Default::default()
    }));
    receive
}

impl Prw for OkPrw {
    fn edit_instruction(
        &self,
        _edit: InstructionEdit,
    ) -> Receiver<Result<InstructionReply, String>> {
        ok()
    }

    fn remove_instruction(&self, _id: i64) -> Receiver<Result<InstructionReply, String>> {
        ok()
    }

    fn edit_learned_instruction(
        &self,
        _scope: String,
        _text: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        ok()
    }

    fn remove_learned_instruction(
        &self,
        _scope: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Save {
    Add(InstructionAdd),
    Edit(InstructionEdit),
}

#[derive(Default)]
struct SlowPrw {
    held: RefCell<Vec<SyncSender<Result<InstructionReply, String>>>>,
    pages: RefCell<Vec<SyncSender<Result<ClaudeAnswer, String>>>>,
    saves: RefCell<Vec<Save>>,
}

impl SlowPrw {
    fn hold(&self) -> Receiver<Result<InstructionReply, String>> {
        let (send, receive) = sync_channel(1);
        self.held.borrow_mut().push(send);
        receive
    }

    fn answer(&self, reply: Result<InstructionReply, String>) {
        let send = self.held.borrow_mut().remove(0);
        assert!(send.send(reply).is_ok());
    }

    fn answer_page(&self, instructions: Instructions) {
        let send = self.pages.borrow_mut().remove(0);
        let page = ClaudeAnswer {
            instructions,
            ..Default::default()
        };
        assert!(send.send(Ok(page)).is_ok());
    }

    fn accept(&self) {
        self.answer(Ok(InstructionReply {
            ok: true,
            ..Default::default()
        }));
    }
}

impl Prw for SlowPrw {
    fn claude_switch(&self, _which: String, _on: bool) -> Receiver<Result<SwitchOutcome, String>> {
        let (send, receive) = sync_channel(1);
        let _ = send.send(Ok(SwitchOutcome {
            view: ClaudeAnswer {
                instructions: Instructions {
                    items_unread: Some(BUSY.into()),
                    learned_unread: Some(BUSY.into()),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        }));
        receive
    }

    fn claude_tool(&self) -> Receiver<Result<ClaudeAnswer, String>> {
        let (send, receive) = sync_channel(1);
        self.pages.borrow_mut().push(send);
        receive
    }

    fn add_instruction(&self, add: InstructionAdd) -> Receiver<Result<InstructionReply, String>> {
        self.saves.borrow_mut().push(Save::Add(add));
        self.hold()
    }

    fn edit_instruction(
        &self,
        edit: InstructionEdit,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.saves.borrow_mut().push(Save::Edit(edit));
        self.hold()
    }

    fn remove_instruction(&self, _id: i64) -> Receiver<Result<InstructionReply, String>> {
        self.hold()
    }

    fn pick_mine_instruction(&self, _skill: String) -> Receiver<Result<InstructionReply, String>> {
        self.hold()
    }

    fn edit_learned_instruction(
        &self,
        _scope: String,
        _text: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.hold()
    }

    fn remove_learned_instruction(
        &self,
        _scope: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.hold()
    }
}

fn open_on<D: Draft + Default>(draft: D) -> Editing<D> {
    let mut editing = Editing::default();
    editing.open(draft);
    editing
}

fn type_in<D: Draft>(editing: &mut Editing<D>, saved: D, typed: D) {
    if editing.draft().map(Draft::key) != Some(saved.key()) {
        editing.open(saved);
    }
    editing.type_in(typed);
}

fn editor_on(id: i64) -> Editor {
    Editor {
        id: Some(id),
        ..Default::default()
    }
}

fn learned_editor_on(scope: &str) -> LearnedEditor {
    LearnedEditor {
        scope: scope.into(),
        text: "typed".into(),
    }
}

#[test]
fn removing_one_instruction_keeps_the_editor_open_on_another() {
    let mut state = ClaudeState {
        editor: open_on(editor_on(2)),
        ..Default::default()
    };
    state.remove_instruction(1, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.draft().is_some());
}

#[test]
fn removing_the_instruction_the_editor_is_on_closes_it() {
    let mut state = ClaudeState {
        editor: open_on(editor_on(2)),
        removing: Some(2),
        ..Default::default()
    };
    state.remove_instruction(2, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.draft().is_none());
}

#[test]
fn saving_the_instruction_closes_its_editor() {
    let mut state = ClaudeState::default();
    let editor = editor_on(2);
    state.editor.open(editor.clone());
    state.save_instruction(&editor, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.draft().is_none());
}

#[test]
fn removing_one_learned_file_keeps_the_editor_open_on_another() {
    let mut state = ClaudeState {
        learned_editor: open_on(learned_editor_on("api")),
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_editor_on("api"))
    );
    assert_eq!(state.removing_learned, None);
}

#[test]
fn removing_the_learned_file_the_editor_is_on_closes_it() {
    let mut state = ClaudeState {
        learned_editor: open_on(learned_editor_on("web")),
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.learned_editor.draft(), None);
}

#[test]
fn saving_a_learned_file_closes_its_editor() {
    let mut state = ClaudeState {
        learned_editor: open_on(learned_editor_on("api")),
        ..Default::default()
    };
    state.save_learned("api", "typed", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.learned_editor.draft(), None);
}

#[test]
fn a_save_pressed_while_a_remove_is_on_its_way_is_sent() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState::default();
    state.remove_learned("web", &prw);
    state.save_learned("api", "typed", &prw);
    assert_eq!(prw.held.borrow().len(), 2);
}

#[test]
fn a_late_answer_to_a_remove_keeps_the_editor_and_the_question_opened_since_on_another() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState {
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &prw);
    state.removing_learned = Some("api".into());
    state.learned_editor.open(learned_editor_on("api"));
    prw.accept();
    state.poll(&prw);
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_editor_on("api"))
    );
    assert_eq!(state.removing_learned.as_deref(), Some("api"));
}

#[test]
fn a_refused_remove_moves_nothing_opened_since_on_another() {
    for refused in [
        Ok(InstructionReply::default()),
        Err("the store is busy".to_string()),
    ] {
        let prw = SlowPrw::default();
        let mut state = ClaudeState {
            removing_learned: Some("web".into()),
            ..Default::default()
        };
        state.remove_learned("web", &prw);
        state.removing_learned = Some("api".into());
        state.learned_editor.open(learned_editor_on("api"));
        prw.answer(refused);
        state.poll(&prw);
        assert_eq!(state.learned_removal_sent, None);
        assert_eq!(
            state.learned_editor.draft(),
            Some(&learned_editor_on("api"))
        );
        assert_eq!(state.removing_learned.as_deref(), Some("api"));
    }
}

#[test]
fn an_accepted_learned_save_keeps_the_editor_opened_since_on_another() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState {
        learned_editor: open_on(learned_editor_on("web")),
        ..Default::default()
    };
    state.save_learned("web", "typed", &prw);
    state.learned_editor.open(learned_editor_on("api"));
    prw.accept();
    state.poll(&prw);
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_editor_on("api"))
    );
}

#[test]
fn an_accepted_instruction_save_keeps_the_editor_opened_since_on_another() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState {
        editor: open_on(editor_on(1)),
        ..Default::default()
    };
    state.save_instruction(&editor_on(1), &prw);
    state.editor.open(editor_on(2));
    prw.accept();
    state.poll(&prw);
    assert_eq!(state.editor.draft(), Some(&editor_on(2)));
}

#[test]
fn an_accepted_save_keeps_what_was_typed_since_in_the_same_editor() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState {
        learned_editor: open_on(learned_editor_on("api")),
        ..Default::default()
    };
    state.save_learned("api", "typed", &prw);
    let newer = LearnedEditor {
        scope: "api".into(),
        text: "typed and more".into(),
    };
    state.learned_editor.type_in(newer.clone());
    prw.accept();
    state.poll(&prw);
    assert_eq!(state.learned_editor.draft(), Some(&newer));
}

#[test]
fn an_accepted_save_or_pick_leaves_the_open_questions() {
    let presses: [fn(&mut ClaudeState, &SlowPrw); 3] = [
        |state, prw| state.save_learned("api", "typed", prw),
        |state, prw| state.save_instruction(&editor_on(1), prw),
        |state, prw| state.pick_mine("my-skill", prw),
    ];
    for press in presses {
        let prw = SlowPrw::default();
        let mut state = ClaudeState {
            removing: Some(2),
            removing_learned: Some("web".into()),
            ..Default::default()
        };
        press(&mut state, &prw);
        prw.accept();
        state.poll(&prw);
        assert_eq!(state.removing, Some(2));
        assert_eq!(state.removing_learned.as_deref(), Some("web"));
    }
}

#[test]
fn an_accepted_instruction_remove_keeps_the_editor_and_the_question_opened_since_on_another() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState {
        removing: Some(1),
        ..Default::default()
    };
    state.remove_instruction(1, &prw);
    state.removing = Some(2);
    state.editor.open(editor_on(2));
    prw.accept();
    state.poll(&prw);
    assert_eq!(state.editor.draft(), Some(&editor_on(2)));
    assert_eq!(state.removing, Some(2));
}

#[test]
fn a_learned_save_pressed_while_another_is_on_its_way_can_be_pressed_again() {
    let prw = SlowPrw::default();
    let mut state = ClaudeState::default();
    state.save_learned("web", "typed", &prw);
    state.learned_editor.open(learned_editor_on("api"));
    state.save_learned("api", "typed", &prw);
    prw.accept();
    state.poll(&prw);
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_editor_on("api"))
    );
    state.save_learned("api", "typed", &prw);
    prw.accept();
    state.poll(&prw);
    assert_eq!(state.learned_editor.draft(), None);
}

fn listed(ids: &[i64], scopes: &[&str]) -> Instructions {
    Instructions {
        items: ids
            .iter()
            .map(|id| Instruction {
                id: *id,
                kind: "text".into(),
                text: "saved".into(),
                ..Default::default()
            })
            .collect(),
        learned: scopes
            .iter()
            .map(|scope| LearnedFile {
                scope: (*scope).into(),
                text: "saved".into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn two_of_each() -> Instructions {
    listed(&[1, 2], &["api", "web"])
}

fn reading(instructions: Instructions) -> ClaudeState {
    let mut state = ClaudeState::default();
    state.feed.answer = Some(Arc::new(ClaudeAnswer {
        instructions,
        ..Default::default()
    }));
    state
}

fn refusals() -> [Result<InstructionReply, String>; 2] {
    [
        Ok(refusal_listing(two_of_each())),
        Err("the store is busy".into()),
    ]
}

fn refusal_listing(instructions: Instructions) -> InstructionReply {
    InstructionReply {
        ok: false,
        message: "the store is busy".into(),
        instructions,
    }
}

fn text_on(id: i64, value: &str) -> Editor {
    Editor {
        id: Some(id),
        kind: "text".into(),
        place: String::new(),
        value: value.into(),
    }
}

fn new_text(value: &str) -> Editor {
    Editor {
        id: None,
        ..text_on(0, value)
    }
}

fn learned_on(scope: &str, text: &str) -> LearnedEditor {
    LearnedEditor {
        scope: scope.into(),
        text: text.into(),
    }
}

#[test]
fn a_refused_save_keeps_its_text_when_another_editor_was_opened_since() {
    for refusal in refusals() {
        let prw = SlowPrw::default();
        let mut state = reading(two_of_each());
        state.save_instruction(&text_on(1, "typed"), &prw);
        state.editor.open(text_on(2, "saved"));
        state.save_learned("api", "typed", &prw);
        state.learned_editor.open(learned_on("web", "saved"));
        prw.answer(refusal.clone());
        prw.answer(refusal);
        state.poll(&prw);
        assert_eq!(state.editor.draft(), Some(&text_on(2, "saved")));
        assert_eq!(
            state.editor.unsaved(&EditorKey::Listed(1)),
            Some(&text_on(1, "typed"))
        );
        assert_eq!(
            state.learned_editor.draft(),
            Some(&learned_on("web", "saved"))
        );
        assert_eq!(
            state.learned_editor.unsaved(&"api".to_string()),
            Some(&learned_on("api", "typed"))
        );
    }
}

#[test]
fn a_refused_save_opens_again_when_no_editor_is_open() {
    for refusal in refusals() {
        let prw = SlowPrw::default();
        let mut state = reading(two_of_each());
        state.save_instruction(&text_on(1, "typed"), &prw);
        state.save_learned("api", "typed", &prw);
        prw.answer(refusal.clone());
        prw.answer(refusal);
        state.poll(&prw);
        assert_eq!(state.editor.draft(), Some(&text_on(1, "typed")));
        assert_eq!(
            state.learned_editor.draft(),
            Some(&learned_on("api", "typed"))
        );
    }
}

#[test]
fn a_refused_save_leaves_what_was_typed_since_in_the_same_editor() {
    for refusal in refusals() {
        let prw = SlowPrw::default();
        let mut state = reading(two_of_each());
        state.save_instruction(&text_on(1, "typed"), &prw);
        type_in(
            &mut state.editor,
            text_on(1, "saved"),
            text_on(1, "typed and more"),
        );
        state.save_learned("api", "typed", &prw);
        type_in(
            &mut state.learned_editor,
            learned_on("api", "saved"),
            learned_on("api", "typed and more"),
        );
        prw.answer(refusal.clone());
        prw.answer(refusal);
        state.poll(&prw);
        assert_eq!(state.editor.draft(), Some(&text_on(1, "typed and more")));
        assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
        assert_eq!(
            state.learned_editor.draft(),
            Some(&learned_on("api", "typed and more"))
        );
        assert_eq!(state.learned_editor.unsaved(&"api".to_string()), None);
    }
}

#[test]
fn a_refused_save_never_replaces_newer_text_left_in_the_same_editor() {
    let prw = SlowPrw::default();
    let list = two_of_each();
    let mut state = reading(list.clone());
    state.save_instruction(&text_on(1, "typed"), &prw);
    type_in(
        &mut state.editor,
        text_on(1, "saved"),
        text_on(1, "typed and more"),
    );
    state.editor.open(text_on(2, "saved"));
    prw.answer(Ok(refusal_listing(list)));
    state.poll(&prw);
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(1)),
        Some(&text_on(1, "typed and more"))
    );
}

#[test]
fn text_never_sent_is_there_when_its_editor_opens_again() {
    let list = two_of_each();
    let mut state = reading(list.clone());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.editor.open(text_on(2, "saved"));
    assert_eq!(state.editor.draft(), Some(&text_on(2, "saved")));
    state.editor.open(text_on(1, "saved"));
    assert_eq!(state.editor.draft(), Some(&text_on(1, "typed")));
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(2)), None);

    type_in(
        &mut state.learned_editor,
        learned_on("api", "saved"),
        learned_on("api", "typed"),
    );
    state.learned_editor.open(learned_on("web", "saved"));
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_on("web", "saved"))
    );
    state.learned_editor.open(learned_on("api", "saved"));
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_on("api", "typed"))
    );
    assert_eq!(state.learned_editor.unsaved(&"web".to_string()), None);
}

#[test]
fn a_text_on_its_way_opens_as_it_was_sent_and_is_not_called_unsaved() {
    let prw = SlowPrw::default();
    let list = two_of_each();
    let mut state = reading(list.clone());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.save_instruction(&text_on(1, "typed"), &prw);
    state.editor.open(text_on(2, "saved"));
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
    state.editor.open(text_on(1, "saved"));
    assert_eq!(state.editor.draft(), Some(&text_on(1, "typed")));
}

#[test]
fn a_refused_new_instruction_waits_behind_the_link_that_adds_its_kind() {
    let prw = SlowPrw::default();
    let list = two_of_each();
    let mut state = reading(list.clone());
    state.save_instruction(&new_text("typed"), &prw);
    state.editor.open(text_on(2, "saved"));
    prw.answer(Ok(refusal_listing(list.clone())));
    state.poll(&prw);
    state.editor.open(Editor::adding("file", &list));
    assert_eq!(state.editor.draft(), Some(&Editor::adding("file", &list)));
    state.editor.open(Editor::adding("text", &list));
    assert_eq!(state.editor.draft(), Some(&new_text("typed")));
}

#[test]
fn an_instruction_removed_meanwhile_takes_its_unsaved_text_with_it() {
    let prw = SlowPrw::default();
    let list = two_of_each();
    let mut state = reading(list.clone());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.editor.open(text_on(2, "saved"));
    type_in(
        &mut state.learned_editor,
        learned_on("api", "saved"),
        learned_on("api", "typed"),
    );
    state.learned_editor.open(learned_on("web", "saved"));
    assert!(state.editor.unsaved(&EditorKey::Listed(1)).is_some());
    assert!(state.learned_editor.unsaved(&"api".to_string()).is_some());
    state.pick_mine("my-skill", &prw);
    prw.answer(Ok(refusal_listing(listed(&[2], &["web"]))));
    state.poll(&prw);
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
    assert_eq!(state.learned_editor.unsaved(&"api".to_string()), None);
}

#[test]
fn a_refused_save_of_a_removed_instruction_opens_nothing() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_instruction(&text_on(1, "typed"), &prw);
    prw.answer(Ok(refusal_listing(listed(&[2], &[]))));
    state.poll(&prw);
    assert_eq!(state.editor.draft(), None);
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
}

#[test]
fn a_refusal_that_could_not_read_the_list_keeps_the_rows_and_the_text() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_instruction(&text_on(1, "typed"), &prw);
    state.editor.open(text_on(2, "saved"));
    prw.answer(Ok(refusal_listing(Instructions {
        items_unread: Some(BUSY.into()),
        ..listed(&[], &["api", "web"])
    })));
    state.poll(&prw);
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(1)),
        Some(&text_on(1, "typed"))
    );
    assert_eq!(shown(&state).items, two_of_each().items);
}

const BUSY: &str = "the database is busy";

fn accepted_with(instructions: Instructions) -> InstructionReply {
    InstructionReply {
        ok: true,
        instructions,
        ..Default::default()
    }
}

fn shown(state: &ClaudeState) -> Instructions {
    state.feed.answer.as_ref().unwrap().instructions.clone()
}

#[test]
fn an_added_instruction_shows_when_only_the_learned_rules_could_not_be_read() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_instruction(&new_text("typed"), &prw);
    prw.answer(Ok(accepted_with(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[1, 2, 3], &[])
    })));
    state.poll(&prw);
    let now = shown(&state);
    assert_eq!(now.items, listed(&[1, 2, 3], &[]).items);
    assert_eq!(now.learned, two_of_each().learned);
    assert_eq!(now.learned_unread.as_deref(), Some(BUSY));
}

#[test]
fn a_removed_instruction_goes_when_only_the_learned_rules_could_not_be_read() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.editor.open(text_on(2, "saved"));
    state.remove_instruction(1, &prw);
    prw.answer(Ok(accepted_with(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[2], &[])
    })));
    state.poll(&prw);
    assert_eq!(shown(&state).items, listed(&[2], &[]).items);
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
}

#[test]
fn a_list_read_without_the_other_drops_only_its_own_unsaved_text() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.editor.open(text_on(2, "saved"));
    type_in(
        &mut state.learned_editor,
        learned_on("api", "saved"),
        learned_on("api", "typed"),
    );
    state.learned_editor.open(learned_on("web", "saved"));
    state.pick_mine("my-skill", &prw);
    prw.answer(Ok(accepted_with(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[2], &[])
    })));
    state.poll(&prw);
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
    assert!(state.learned_editor.unsaved(&"api".to_string()).is_some());
}

#[test]
fn a_save_whose_own_list_could_not_be_read_reads_the_page_again_and_keeps_the_rows() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_learned("api", "typed", &prw);
    prw.answer(Ok(accepted_with(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[1, 2], &[])
    })));
    state.poll(&prw);
    assert_eq!(prw.pages.borrow().len(), 1);
    prw.answer_page(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[1, 2, 3], &[])
    });
    state.poll(&prw);
    let now = shown(&state);
    assert_eq!(now.items.len(), 3);
    assert_eq!(now.learned, two_of_each().learned);
    assert_eq!(prw.pages.borrow().len(), 0);
}

#[test]
fn a_save_whose_own_list_was_read_does_not_read_the_page_again() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_instruction(&text_on(1, "typed"), &prw);
    prw.answer(Ok(accepted_with(Instructions {
        learned_unread: Some(BUSY.into()),
        ..listed(&[1, 2], &[])
    })));
    state.poll(&prw);
    assert_eq!(prw.pages.borrow().len(), 0);
}

#[test]
fn an_untouched_editor_whose_saved_text_changed_leaves_nothing_unsaved() {
    let mut state = reading(two_of_each());
    state.learned_editor.open(learned_on("api", "saved"));
    state.learned_editor.open(learned_on("web", "saved"));
    assert_eq!(state.learned_editor.unsaved(&"api".to_string()), None);
    state.learned_editor.open(learned_on("api", "newer"));
    assert_eq!(
        state.learned_editor.draft(),
        Some(&learned_on("api", "newer"))
    );

    state.editor.open(text_on(1, "saved"));
    state.editor.open(text_on(2, "saved"));
    assert_eq!(state.editor.unsaved(&EditorKey::Listed(1)), None);
    state.editor.open(text_on(1, "newer"));
    assert_eq!(state.editor.draft(), Some(&text_on(1, "newer")));
}

#[test]
fn typed_text_opened_again_and_left_again_is_still_there() {
    let mut state = reading(two_of_each());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    for _ in 0..2 {
        state.editor.open(text_on(2, "saved"));
        assert_eq!(
            state.editor.unsaved(&EditorKey::Listed(1)),
            Some(&text_on(1, "typed"))
        );
        state.editor.open(text_on(1, "saved"));
    }
    assert_eq!(state.editor.draft(), Some(&text_on(1, "typed")));
}

#[test]
fn a_refused_text_opened_again_and_left_again_is_still_there() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.save_instruction(&text_on(1, "typed"), &prw);
    prw.answer(Err("the store is busy".into()));
    state.poll(&prw);
    state.editor.open(text_on(2, "saved"));
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(1)),
        Some(&text_on(1, "typed"))
    );
}

#[test]
fn typing_back_the_old_text_after_a_save_landed_is_a_change() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    state.save_instruction(&text_on(1, "typed"), &prw);
    state.editor.type_in(text_on(1, "saved"));
    prw.answer(Ok(accepted_with(two_of_each())));
    state.poll(&prw);
    state.editor.open(text_on(2, "saved"));
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(1)),
        Some(&text_on(1, "saved"))
    );
}

#[test]
fn a_switch_answered_while_the_lists_could_not_be_read_keeps_the_rows() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    state.switch("review_skills", true, &prw);
    state.poll(&prw);
    let now = shown(&state);
    assert_eq!(now.items, two_of_each().items);
    assert_eq!(now.learned, two_of_each().learned);
}

fn kept_text(id: i64, text: &str) -> Instruction {
    Instruction {
        id,
        kind: "text".into(),
        value: format!("text-{id}"),
        text: format!("{text}\n"),
        ..Default::default()
    }
}

fn listing(items: Vec<Instruction>) -> Instructions {
    Instructions {
        items,
        ..Default::default()
    }
}

fn save_open(state: &mut ClaudeState, prw: &SlowPrw) {
    let open = state.editor.draft().cloned().unwrap();
    state.save_instruction(&open, prw);
}

fn saving_new_text(before: Vec<Instruction>, prw: &SlowPrw) -> ClaudeState {
    let mut state = reading(listing(before));
    type_in(&mut state.editor, new_text(""), new_text("Be brief"));
    save_open(&mut state, prw);
    state
}

fn adds(value: &str) -> Save {
    Save::Add(InstructionAdd {
        kind: "text".into(),
        value: value.into(),
        ..Default::default()
    })
}

fn edits(id: i64, value: &str) -> Save {
    Save::Edit(InstructionEdit {
        id,
        place: String::new(),
        value: value.into(),
    })
}

fn saves_when_typed_on(before: Vec<Instruction>, after: Vec<Instruction>) -> Vec<Save> {
    let prw = SlowPrw::default();
    let mut state = saving_new_text(before, &prw);
    state.editor.type_in(new_text("Be brief and kind"));
    prw.answer(Ok(accepted_with(listing(after))));
    state.poll(&prw);
    save_open(&mut state, &prw);
    prw.saves.take()
}

#[test]
fn a_new_text_typed_on_while_it_is_saved_is_added_once_and_then_edited() {
    assert_eq!(
        saves_when_typed_on(
            vec![kept_text(1, "Old")],
            vec![kept_text(1, "Old"), kept_text(2, "Be brief")],
        ),
        [adds("Be brief"), edits(2, "Be brief and kind")]
    );
}

#[test]
fn a_new_text_typed_on_takes_the_id_of_its_own_words_beside_another_windows_new_one() {
    assert_eq!(
        saves_when_typed_on(
            vec![kept_text(1, "Old")],
            vec![
                kept_text(1, "Old"),
                kept_text(2, "Be brief"),
                kept_text(3, "From another window"),
            ],
        ),
        [adds("Be brief"), edits(2, "Be brief and kind")]
    );
}

#[test]
fn a_new_text_the_list_already_showed_before_the_answer_is_found_by_its_words() {
    let listed = vec![kept_text(1, "Old"), kept_text(2, "Be brief")];
    assert_eq!(
        saves_when_typed_on(listed.clone(), listed),
        [adds("Be brief"), edits(2, "Be brief and kind")]
    );
}

#[test]
fn a_new_text_never_takes_the_id_of_the_only_new_one_when_its_words_are_not_its_own() {
    let before = vec![kept_text(1, "Be brief")];
    let after = vec![
        kept_text(1, "Be brief"),
        kept_text(2, "From another window"),
    ];
    assert_eq!(
        saves_when_typed_on(before, after),
        [adds("Be brief"), edits(1, "Be brief and kind")]
    );
}

#[test]
fn a_new_text_that_two_new_ones_match_stays_new() {
    assert_eq!(
        saves_when_typed_on(
            vec![],
            vec![kept_text(1, "Be brief"), kept_text(2, "Be brief")],
        ),
        [adds("Be brief"), adds("Be brief and kind")]
    );
}

#[test]
fn a_refused_new_text_stays_new_and_the_next_save_adds_it() {
    let prw = SlowPrw::default();
    let mut state = saving_new_text(vec![], &prw);
    state.editor.type_in(new_text("Be brief and kind"));
    prw.answer(Ok(refusal_listing(listing(vec![kept_text(
        1,
        "From another window",
    )]))));
    state.poll(&prw);
    assert_eq!(state.editor.draft(), Some(&new_text("Be brief and kind")));
    save_open(&mut state, &prw);
    assert_eq!(
        prw.saves.take(),
        [adds("Be brief"), adds("Be brief and kind")]
    );
}

#[test]
fn a_new_text_typed_on_and_left_before_its_save_landed_waits_on_the_row_it_added() {
    let prw = SlowPrw::default();
    let mut state = saving_new_text(vec![kept_text(1, "Old")], &prw);
    state.editor.type_in(new_text("Be brief and kind"));
    state.editor.open(text_on(1, "Old"));
    prw.answer(Ok(accepted_with(listing(vec![
        kept_text(1, "Old"),
        kept_text(2, "Be brief"),
    ]))));
    state.poll(&prw);
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(2)),
        Some(&text_on(2, "Be brief and kind"))
    );
    assert_eq!(state.editor.unsaved(&new_text("").key()), None);
}

#[test]
fn a_new_text_opened_after_the_saved_one_was_left_is_an_instruction_of_its_own() {
    let leaves: [fn(&mut ClaudeState); 2] = [|_| {}, |state| state.editor.close()];
    for leave in leaves {
        let prw = SlowPrw::default();
        let mut state = saving_new_text(vec![], &prw);
        leave(&mut state);
        state.editor.open(new_text(""));
        assert_eq!(state.editor.draft(), Some(&new_text("")));
        state.editor.type_in(new_text("Use tabs"));
        prw.answer(Ok(accepted_with(listing(vec![kept_text(1, "Be brief")]))));
        state.poll(&prw);
        assert_eq!(state.editor.draft(), Some(&new_text("Use tabs")));
        save_open(&mut state, &prw);
        assert_eq!(prw.saves.take(), [adds("Be brief"), adds("Use tabs")]);
    }
}

#[test]
fn a_refused_new_text_and_the_one_opened_since_are_both_kept() {
    let prw = SlowPrw::default();
    let mut state = saving_new_text(vec![], &prw);
    state.editor.open(new_text(""));
    state.editor.type_in(new_text("Use tabs"));
    prw.answer(Err("the store is busy".into()));
    state.poll(&prw);
    assert_eq!(state.editor.draft(), Some(&new_text("Use tabs")));
    for words in ["Be brief", "Use tabs", "Be brief"] {
        state.editor.open(new_text(""));
        assert_eq!(state.editor.draft(), Some(&new_text(words)));
    }
}

#[test]
fn old_words_typed_back_and_left_while_the_save_is_on_its_way_are_kept_when_it_lands() {
    let prw = SlowPrw::default();
    let mut state = reading(two_of_each());
    type_in(&mut state.editor, text_on(1, "saved"), text_on(1, "typed"));
    save_open(&mut state, &prw);
    state.editor.type_in(text_on(1, "saved"));
    state.editor.open(text_on(2, "saved"));
    prw.answer(Ok(accepted_with(two_of_each())));
    state.poll(&prw);
    assert_eq!(
        state.editor.unsaved(&EditorKey::Listed(1)),
        Some(&text_on(1, "saved"))
    );
}

fn claude_window(name: &str) -> Harness<'static, App> {
    let (prw, _) = crate::common::watching::Watching::new();
    let mut h = crate::common::watching::window(name, prw);
    h.state_mut().close_pane(prw_window::pane::Pane::List);
    h.state_mut().close_pane(prw_window::pane::Pane::Detail);
    h.state_mut().state.settings.section = prw_window::settings::Section::Claude;
    h.state_mut().focus_pane(prw_window::pane::Pane::Settings);
    h.run_steps(8);
    h
}

fn claude<'a>(h: &'a mut Harness<'static, App>) -> &'a mut ClaudeState {
    &mut h.state_mut().state.settings.tools.claude
}

#[test]
fn a_row_says_not_saved_until_its_text_is_saved() {
    let mut h = claude_window("claude-not-saved.json");
    let prw = SlowPrw::default();
    let list = claude(&mut h).feed.answer.clone().unwrap();
    let list = &list.instructions;
    let typed = Editor {
        value: "Be brief, kind and exact.".into(),
        ..Editor::on(&list.items[0])
    };
    claude(&mut h).save_instruction(&typed, &prw);
    claude(&mut h).editor.open(Editor::on(&list.items[1]));
    h.run_steps(4);
    assert!(h.query_by_label("Not saved").is_none());

    prw.answer(Ok(refusal_listing(list.clone())));
    h.run_steps(4);
    let words = h.get_by_label("Be brief and kind.").rect();
    let not_saved = h.get_by_label("Not saved").rect();
    assert!(words.y_range().contains(not_saved.center().y));
    assert!(not_saved.left() >= words.right());

    h.get_by_label("Edit").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Edit").click();
    h.run_steps(4);
    assert!(h.query_by_label("Not saved").is_none());
    assert_eq!(claude(&mut h).editor.draft(), Some(&typed));

    claude(&mut h).save_instruction(&typed, &prw);
    prw.answer(Ok(InstructionReply {
        ok: true,
        instructions: list.clone(),
        ..Default::default()
    }));
    h.run_steps(4);
    assert_eq!(claude(&mut h).editor.draft(), None);
    assert!(h.query_by_label("Not saved").is_none());
}

#[test]
fn cancel_drops_the_text_that_was_not_saved() {
    let mut h = claude_window("claude-not-saved-cancel.json");
    let list = claude(&mut h).feed.answer.clone().unwrap();
    let list = &list.instructions;
    type_in(&mut claude(&mut h).editor, new_text(""), new_text("typed"));
    claude(&mut h).editor.open(Editor::on(&list.items[1]));
    h.run_steps(4);
    let link = h.get_by_label("Add text").rect();
    let not_saved = h.get_by_label("Not saved").rect();
    assert!(link.y_range().contains(not_saved.center().y));

    for name in ["Add text", "Cancel"] {
        h.get_by_label(name).scroll_to_me();
        h.run_steps(3);
        h.get_by_label(name).click();
        h.run_steps(4);
    }
    assert_eq!(claude(&mut h).editor.draft(), None);
    assert!(h.query_by_label("Not saved").is_none());
}

#[test]
fn while_a_new_text_is_saved_save_is_off_and_typing_goes_on_through_the_answer() {
    let mut h = claude_window("claude-typed-on.json");
    h.get_by_label("Add text").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Add text").click();
    h.run_steps(4);
    let open = |h: &mut Harness<'static, App>| claude(h).editor.draft().cloned().unwrap();
    let off = |h: &Harness<'static, App>| h.get_by_label("Save").accesskit_node().is_disabled();
    h.get_by_role_and_label(Role::MultilineTextInput, "Text")
        .click();
    h.run_steps(2);
    h.event(Event::Text("Be brief".into()));
    h.run_steps(2);
    assert!(!off(&h));

    let slow = SlowPrw::default();
    save_open(claude(&mut h), &slow);
    h.run_steps(2);
    assert!(off(&h));
    h.event(Event::Text(" and".into()));
    h.run_steps(2);
    assert_eq!(open(&mut h).value, "Be brief and");

    let mut items = shown(claude(&mut h)).items;
    items.push(kept_text(9, "Be brief"));
    slow.answer(Ok(accepted_with(listing(items))));
    h.run_steps(3);
    assert!(!off(&h));
    h.event(Event::Text(" kind".into()));
    h.run_steps(2);
    assert_eq!(open(&mut h), text_on(9, "Be brief and kind"));
}

#[test]
fn what_these_may_never_do_is_a_fold_that_opens_closes_and_keeps_state() {
    let mut h = claude_window("claude-never-fold.json");

    let never = "Never, whatever these say: merge, push to main or another branch, work in your checkout. A guard refuses those commands.";
    h.get_by_label("What these may never do").scroll_to_me();
    h.run_steps(3);
    assert!(h.query_by_label(never).is_none());
    h.get_by_label("What these may never do").click();
    h.run_steps(4);
    assert!(h.query_by_label(never).is_some());
    h.run_steps(3);
    assert!(h.query_by_label(never).is_some());
    h.get_by_label("What these may never do").click();
    h.run_steps(4);
    assert!(h.query_by_label(never).is_none());
}
