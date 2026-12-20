use prw_window::claudetool::{ClaudeState, Editor, InstructionReply};
use prw_window::prw::Prw;
use std::sync::mpsc::{sync_channel, Receiver};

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
}

fn editor_on(id: i64) -> Editor {
    Editor {
        id: Some(id),
        ..Default::default()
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
