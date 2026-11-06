//! The ticket's card shows the lines of the plan its session wrote in `$WORK/plan.md`, end to end: the repo the plan
//! names and why, what else it needs, the tests not run here, and each criterion with its status; before the plan is
//! written the card says "No plan yet.".
use crate::common;

use common::ticketworld::{post, row, serve, setup, ticket};
use serde_json::json;

#[test]
fn the_card_shows_the_repo_lines_the_untested_tests_and_the_criteria_of_the_plan() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "card");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );

    // no plan yet: the repo the start picked, and the reason for the empty list
    let card = row(&w, "API-5121")["card"].clone();
    assert_eq!(card["repo"]["name"], "orders");
    assert_eq!(card["criteria"], json!([]));
    assert_eq!(card["empty"], "No plan yet.");

    let work = w.s.state().join("tickets").join("API-5121");
    std::fs::write(
        work.join("plan.md"),
        "Repo: orders\nWhy this repo: it owns the order flag\nAlso needs: a queue topic in ops\n\
         Tests not run here: needs Kafka\n- [planned] A voided order is flagged\n  Test: flags_voided\n\
         - [test written] A cancelled order is not flagged\n- [done] The flag is in the export\n",
    )
    .unwrap();
    let card = row(&w, "API-5121")["card"].clone();
    assert_eq!(card["repo"]["why"], "it owns the order flag");
    assert_eq!(card["repo"]["needs"], "Also needs: a queue topic in ops");
    assert_eq!(card["untested"], "Tests not run here: needs Kafka");
    assert_eq!(
        card["criteria"],
        json!([
            {"text": "A voided order is flagged", "status": ""},
            {"text": "A cancelled order is not flagged", "status": "test written"},
            {"text": "The flag is in the export", "status": "done"}
        ])
    );
    assert_eq!(card["empty"], "");
    server.stop();
}
