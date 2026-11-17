// The dev guard's hold (src/held.rs): a quiz or a session message is held once, with the DECISIONS lines and the
// session guard's refusals. Made-up world: a temp decisions/ folder, held folder and sessions list.
use prw_dev::held::World;
use serde_json::{json, Value};

// the temp folder goes when the test ends, a failed one included
struct Temp(World, std::path::PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}
impl std::ops::Deref for Temp {
    type Target = World;
    fn deref(&self) -> &World {
        &self.0
    }
}

fn world(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("dev-guard-held-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(dir.join("decisions")).unwrap();
    for (name, title, body) in [
        ("draft-pr", "A ticket's PR opens as a draft.", "Not ready.\nThen (2026-10-01): a plain line about colours."),
        ("prw-repo", "prw repo asks for a yes first.", "A yes."),
        ("colours", "Colours.", "Grey."),
    ] {
        let file = format!("---\nname: {name}\ndate: 2026-10-01\nsection: product\nstate: in force\n---\n\n# {title}\n\n{body}\n");
        std::fs::write(dir.join("decisions").join(format!("{name}.md")), file).unwrap();
    }
    // a fake guard: refuses any path with $TMPDIR in it, or a Bash command starting with `prw repo`
    let guard = "grep -q 'TMPDIR\\|prw repo' && { echo 'outside its folders' >&2; exit 2; }; exit 0 # guard ";
    let settings = json!({"hooks": {"PreToolUse": [{"hooks": [{"command": guard}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-API-4843", "command": ["claude", "--settings", settings]}]}).to_string();
    Temp(World { decisions: dir.join("decisions"), held_dir: dir.join("held"), sessions }, dir)
}

fn quiz(q: &str) -> Value {
    json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": q, "options": [{"label": "Yes", "description": ""}]}]}})
}

fn message(m: &str) -> Value {
    json!({"tool_name": "SendMessage", "tool_input": {"to": "uds:plan-API-4843", "message": m}})
}

#[test]
fn a_quiz_with_a_draft_pr_is_held_once_with_the_decisions_line() {
    let w = world("quiz");
    let held = w.hold(&quiz("Open it as a draft PR?")).expect("held");
    assert!(held.contains("decisions/draft-pr.md:8"), "{held}");
    assert!(!held.contains("decisions/colours.md:8"), "{held}");
    assert!(w.hold(&quiz("Open it as a draft PR?")).is_none(), "the second send passes");
}

#[test]
fn a_quiz_with_no_matching_words_passes() {
    assert!(world("plain").hold(&quiz("Which colour for the button?")).is_none());
}

#[test]
fn a_message_to_run_prw_repo_is_held_with_the_decisions_line() {
    let w = world("repo");
    let held = w.hold(&message("run `prw repo API-4843 team-repo` now")).expect("held");
    assert!(held.contains("decisions/prw-repo.md:8"), "{held}");
    assert!(held.contains("session guard: outside its folders"), "{held}");
    assert!(w.hold(&message("run `prw repo API-4843 team-repo` now")).is_none());
}

#[test]
fn a_message_naming_a_path_the_session_guard_refuses_is_held_with_its_words() {
    let w = world("path");
    let held = w.hold(&message("work in $TMPDIR/prw-API-4843 please")).expect("held");
    assert!(held.contains("session guard: outside its folders"), "{held}");
    assert!(w.hold(&message("work in $TMPDIR/prw-API-4843 please")).is_none());
}

#[test]
fn a_message_to_no_session_or_a_clean_one_passes() {
    let w = world("clean");
    assert!(w.hold(&message("thanks, carry on")).is_none());
    let other = json!({"tool_name": "SendMessage", "tool_input": {"to": "uds:someone-else", "message": "a draft `prw repo`"}});
    assert!(w.hold(&other).is_none());
}

// The maintainer, 2026-11-09 12:28, to options "A+D (Recommended)", "B: hide button", "D: words only": "I don't know
// what A B C D means". A dig's option letters never reach a quiz.
#[test]
fn a_quiz_with_a_digs_option_letters_is_held_once() {
    let w = world("letters");
    let q = |label: &str| json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": "Fix?", "options": [{"label": label, "description": ""}, {"label": "Leave it", "description": ""}]}]}});
    for label in ["A+D (Recommended)", "B: hide button", "D: words only", "Option C"] {
        let held = w.hold(&q(label)).unwrap_or_else(|| panic!("{label} not held"));
        assert!(held.contains("letter"), "{held}");
    }
    for label in ["Rebase it (Recommended)", "Hide the button", "A teammate approves"] {
        assert!(w.hold(&q(label)).is_none(), "{label} held");
    }
}

// 2026-11-10 00:20: a quiz on `prw settled <repo> <pr> <id>` was held three times with six unrelated "repo" lines
#[test]
fn a_quiz_that_only_names_a_repo_passes() {
    let w = world("repo-word");
    std::fs::write(w.decisions.join("repo-check.md"), "# Each repo has its own check.\n").unwrap();
    assert!(w.hold(&quiz("Can a session leave out <repo> <pr>?")).is_none());
}

fn quiz_in(q: &str, session: &str) -> Value {
    let mut v = quiz(q);
    v["session_id"] = json!(session);
    v
}

// 2026-11-10: three different quizzes saying "rebase" were held on the same lines
#[test]
fn a_second_quiz_on_lines_already_shown_in_the_session_passes() {
    let w = world("seen");
    assert!(w.hold(&quiz_in("Open it as a draft PR?", "s1")).is_some());
    assert!(w.hold(&quiz_in("Is a draft right here?", "s1")).is_none(), "same line, different quiz");
}

#[test]
fn a_second_quiz_with_a_new_line_is_held_with_only_the_new_line() {
    let w = world("new-line");
    assert!(w.hold(&quiz_in("Open it as a draft PR?", "s1")).is_some());
    let held = w.hold(&quiz_in("A draft, and prw repo too?", "s1")).expect("held");
    assert!(held.contains("decisions/prw-repo.md:8"), "{held}");
    assert!(!held.contains("decisions/draft-pr.md:8"), "{held}");
}

#[test]
fn another_session_is_held_again() {
    let w = world("other-session");
    assert!(w.hold(&quiz_in("Open it as a draft PR?", "s1")).is_some());
    assert!(w.hold(&quiz_in("Is a draft right here?", "s2")).is_some());
}

// A trial of the session's guard leaves no record in the state folder, and a `<path>` blank is not tried.
#[test]
fn a_trial_leaves_no_errors_record_and_a_placeholder_is_not_tried() {
    let state = std::env::temp_dir().join(format!("dev-guard-held-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    std::fs::create_dir_all(&state).unwrap();
    let w = world("record");
    // a made-up guard that, like the real one, writes a record where PRW_STATE_DIR points before it refuses
    let guard = "in=$(cat); echo r >> \"$PRW_STATE_DIR/errors.log\"; case \"$in\" in *'prw repo'*|*'<path>'*) echo no >&2; exit 2;; esac; exit 0 # guard ";
    let settings = json!({"hooks": {"PreToolUse": [{"hooks": [{"command": guard}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-API-4843", "command": ["claude", "--settings", settings]}]}).to_string();
    let w = World { decisions: w.decisions.clone(), held_dir: w.held_dir.clone(), sessions };
    std::env::set_var("PRW_STATE_DIR", &state);
    assert!(w.hold(&message("run `prw repo API-4843 team-repo` now")).is_some());
    assert!(w.hold(&message("read `git show origin/main:<path>` please")).is_none());
    assert!(!state.join("errors.log").exists());
    let _ = std::fs::remove_dir_all(&state);
}

fn quiz_with(question: &str, label: &str, description: &str) -> Value {
    json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": question, "options": [{"label": label, "description": description}, {"label": "Leave it", "description": ""}]}]}})
}

// 2026-11-16: an option "Ship the fix, then judge it with `reader/done.rs` timing". The maintainer sees the screen, not the code.
#[test]
fn a_quiz_with_code_words_is_held_once_and_the_same_call_passes() {
    let w = world("code-words");
    for label in ["Option A", "`kept_git` stamped on MAIN", "Judge it with `reader/done.rs` timing", "Edit board.toml", "Call do_it()", "Make it a fn"] {
        let held = w.hold(&quiz_with("Fix?", label, "")).unwrap_or_else(|| panic!("{label} not held"));
        assert!(held.contains("held once") && held.contains("quiz-words: say what the maintainer will see, not code words"), "{held}");
        assert!(w.hold(&quiz_with("Fix?", label, "")).is_none(), "{label}: the second send passes");
    }
}

#[test]
fn code_words_in_a_description_or_the_question_are_held() {
    let w = world("code-words-places");
    assert!(w.hold(&quiz_with("Fix?", "Ship it", "Change `reader/done.rs`")).is_some_and(|h| h.contains("quiz-words")));
    assert!(w.hold(&quiz_with("Does read_done::wait matter?", "Ship it", "")).is_some_and(|h| h.contains("quiz-words")));
    assert!(w.hold(&quiz_with("Rename a.json or b.ts or c.js?", "Ship it", "")).is_some_and(|h| h.contains("quiz-words")));
}

#[test]
fn plain_words_in_a_quiz_pass() {
    let w = world("plain-words");
    for label in ["Queue after refactor", "0.3 s is enough", "Rebuild the window (Recommended)", "Ship it, v1.2 or later"] {
        assert!(w.hold(&quiz_with("Is a 3-second wait fine?", label, "Hide the button, keep the rest.")).is_none(), "{label} held");
    }
}
