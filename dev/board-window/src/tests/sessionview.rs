use super::*;
use crate::reader::sessions::{On, RunsOn};

fn on(on: On) -> RunnerSession {
    let runs_on = Ok(RunsOn { on, model: "Sonnet 5.5".into(), effort: String::new(), out_till: None, review: None });
    RunnerSession { label: "triage".into(), pid: "1".into(), minutes: 0, lane: "errors".into(), cost: Err(String::new()), runs_on, step: String::new(), step_words: String::new(), step_at: None }
}

#[test]
fn an_antigravity_session_greys_its_session_button_with_why() {
    assert_eq!(no_steps(&on(On::Antigravity)).as_deref(), Some("Antigravity keeps no transcript, so there are no steps to show."));
    assert_eq!(no_steps(&on(On::Claude)), None);
}
