use super::State;
use serde_json::json;

#[test]
fn each_switch_says_how_it_stands_and_which_skills_have_a_how_it_works() {
    let state = State {
        review_skills: true,
        waiting_prs: false,
        ticket_workflow: true,
    };
    let listed = serde_json::to_value(state.words_typed(vec!["prw-pr-review".into()])).unwrap();
    assert_eq!(
        listed[0],
        json!({"which": "review_skills", "on": true, "status": "Installed as your copy: your edits stay.", "how": ["prw-pr-review"]})
    );
    assert_eq!(
        listed[1],
        json!({"which": "waiting_prs", "on": false, "status": "Off.", "how": []})
    );
    assert_eq!(listed[2]["how"], json!(["prw-ticket-workflow"]));
    assert_eq!(
        listed[2]["status"],
        "Installed. Your own ticket-workflow skill holds the team rules (TEAM.md)."
    );
}
