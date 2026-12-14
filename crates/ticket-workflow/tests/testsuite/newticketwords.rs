use crate::common;
use crate::common::session_id;
use crate::newticket::{setup_new, titled_draft};
use prw_core::session::Kind;

use common::chatworld::{get, open_started, serve_at};
use common::ticketworld::T0;
use serde_json::json;

fn session_of(id: &str) -> &'static str {
    session_id(Kind::Chat, id, "", "")
}

#[test]
fn a_draft_made_in_a_ticket_chat_a_clean_chat_and_a_pr_chat_reads_in_each() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);

    for (args, session) in [
        (
            json!({"key": "PRJ-2121"}),
            session_id(Kind::Chat, "PRJ-2121", "", ""),
        ),
        (json!({}), ""),
        (
            json!({"pr": "orders#169"}),
            session_id(Kind::Chat, "", "orders", "169"),
        ),
    ] {
        let id = open_started(&server, "Chat", &args.clone());
        let session = if session.is_empty() {
            session_of(&id)
        } else {
            session
        };
        assert!(
            common::wait(|| w.session(session).is_some()),
            "chat session did not start"
        );
        titled_draft(&w, &id, session);

        let read = get(&server, &format!("/api/newticket/draft?chat={id}"));
        assert_eq!(read["summary"], "A task", "{args}: {read}");
        assert_eq!(read["ready"], true, "{args}: {read}");
    }
    server.stop();
}
