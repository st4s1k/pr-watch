use super::*;

#[test]
fn new_pr_push_and_check_done_lines_get_their_own_kinds() {
    let repos = Vec::new();
    let new_pr = event("2026-11-23T14:41:00Z web #81: new PR by Lena Kim", &repos);
    let pushed = event("2026-11-23T14:41:00Z web #81: pushed abc1234", &repos);
    let new_push = event(
        "2026-11-23T14:41:00Z web #81: new push by James Okafor",
        &repos,
    );
    let check_done = event(
        "2026-11-23T14:41:00Z check done: 2 repos, 15 open, 1 new",
        &repos,
    );
    assert_eq!(new_pr.kind, "new");
    assert_eq!(pushed.kind, "push");
    assert_eq!(new_push.kind, "push");
    assert_eq!(check_done.kind, "check");
}
