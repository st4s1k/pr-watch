use prw_window::claudetool::{ClaudeState, Editor, InstructionReply, LearnedEditor};
use prw_window::prw::Prw;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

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
        _edit: prw_window::claudetool::InstructionEdit,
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

#[derive(Default)]
struct SlowRemovePrw {
    removes: RefCell<Vec<SyncSender<Result<InstructionReply, String>>>>,
    saves: Cell<usize>,
}

impl SlowRemovePrw {
    fn answer(&self, reply: Result<InstructionReply, String>) {
        let send = self.removes.borrow_mut().remove(0);
        assert!(send.send(reply).is_ok());
    }
}

impl Prw for SlowRemovePrw {
    fn edit_learned_instruction(
        &self,
        _scope: String,
        _text: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        self.saves.set(self.saves.get() + 1);
        ok()
    }

    fn remove_learned_instruction(
        &self,
        _scope: String,
    ) -> Receiver<Result<InstructionReply, String>> {
        let (send, receive) = sync_channel(1);
        self.removes.borrow_mut().push(send);
        receive
    }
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
        editor: Some(editor_on(2)),
        ..Default::default()
    };
    state.remove_instruction(1, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.is_some());
}

#[test]
fn removing_the_instruction_the_editor_is_on_closes_it() {
    let mut state = ClaudeState {
        editor: Some(editor_on(2)),
        removing: Some(2),
        ..Default::default()
    };
    state.remove_instruction(2, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.is_none());
}

#[test]
fn saving_the_instruction_closes_its_editor() {
    let mut state = ClaudeState::default();
    let editor = editor_on(2);
    state.editor = Some(editor.clone());
    state.save_instruction(&editor, &OkPrw);
    state.poll(&OkPrw);
    assert!(state.editor.is_none());
}

#[test]
fn removing_one_learned_file_keeps_the_editor_open_on_another() {
    let mut state = ClaudeState {
        learned_editor: Some(learned_editor_on("api")),
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.learned_editor, Some(learned_editor_on("api")));
    assert_eq!(state.removing_learned, None);
}

#[test]
fn removing_the_learned_file_the_editor_is_on_closes_it() {
    let mut state = ClaudeState {
        learned_editor: Some(learned_editor_on("web")),
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.learned_editor, None);
}

#[test]
fn saving_a_learned_file_closes_its_editor() {
    let mut state = ClaudeState {
        learned_editor: Some(learned_editor_on("api")),
        ..Default::default()
    };
    state.save_learned("api", "typed", &OkPrw);
    state.poll(&OkPrw);
    assert_eq!(state.learned_editor, None);
}

#[test]
fn a_save_pressed_while_a_remove_is_on_its_way_is_sent() {
    let prw = SlowRemovePrw::default();
    let mut state = ClaudeState::default();
    state.remove_learned("web", &prw);
    state.save_learned("api", "typed", &prw);
    assert_eq!(prw.saves.get(), 1);
}

#[test]
fn a_late_answer_to_a_remove_keeps_the_editor_and_the_question_opened_since_on_another() {
    let prw = SlowRemovePrw::default();
    let mut state = ClaudeState {
        removing_learned: Some("web".into()),
        ..Default::default()
    };
    state.remove_learned("web", &prw);
    state.removing_learned = Some("api".into());
    state.learned_editor = Some(learned_editor_on("api"));
    prw.answer(Ok(InstructionReply {
        ok: true,
        ..Default::default()
    }));
    state.poll(&prw);
    assert_eq!(state.learned_editor, Some(learned_editor_on("api")));
    assert_eq!(state.removing_learned.as_deref(), Some("api"));
}

#[test]
fn a_refused_remove_moves_nothing_opened_since_on_another() {
    for refused in [
        Ok(InstructionReply::default()),
        Err("the store is busy".to_string()),
    ] {
        let prw = SlowRemovePrw::default();
        let mut state = ClaudeState {
            removing_learned: Some("web".into()),
            ..Default::default()
        };
        state.remove_learned("web", &prw);
        state.removing_learned = Some("api".into());
        state.learned_editor = Some(learned_editor_on("api"));
        prw.answer(refused);
        state.poll(&prw);
        assert_eq!(state.learned_removal_sent, None);
        assert_eq!(state.learned_editor, Some(learned_editor_on("api")));
        assert_eq!(state.removing_learned.as_deref(), Some("api"));
    }
}

#[test]
fn what_these_may_never_do_is_a_fold_that_opens_closes_and_keeps_state() {
    use egui_kittest::kittest::Queryable;
    let (prw, _) = crate::common::watching::Watching::new();
    let mut h = crate::common::watching::window("claude-never-fold.json", prw);
    h.state_mut().close_pane(prw_window::pane::Pane::List);
    h.state_mut().close_pane(prw_window::pane::Pane::Detail);
    h.state_mut().state.settings.section = prw_window::settings::Section::Claude;
    h.state_mut().focus_pane(prw_window::pane::Pane::Settings);
    h.run_steps(8);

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
