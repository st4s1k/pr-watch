use prw_dev::ship::queueby::QueueBy;

#[test]
fn a_session_in_this_process_is_no_runner_and_the_name_comes_back() {
    std::env::set_var("QUEUE_BY", QueueBy::BY_RUNNER);
    assert_eq!(
        QueueBy::as_no_runner(|| std::env::var("QUEUE_BY").ok()),
        None
    );
    assert!(
        QueueBy::runner_named(),
        "the ship's own queue moves after the replay are the runner's again"
    );
    std::env::set_var("QUEUE_BY", "the groom");
    assert_eq!(
        QueueBy::as_no_runner(|| std::env::var("QUEUE_BY").ok()).as_deref(),
        Some("the groom")
    );
}
