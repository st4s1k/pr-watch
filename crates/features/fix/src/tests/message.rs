use super::*;

fn thread(id: &str, answered: bool) -> Thread {
    Thread {
        id: id.into(),
        answered,
        ..Thread::default()
    }
}

#[test]
fn a_thread_our_reply_ends_is_not_work_for_a_new_session() {
    let threads = [thread("a", true), thread("b", false)];
    let ids: Vec<String> = Open::unanswered(&threads)
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, ["b"]);
}
