//! `Github`, the one owner of GitHub's reads and writes: the fake gh sees the arguments each method has always sent, and
//! each write answers one `Wrote`: a killed `gh` is `Unsure`, one that cannot start is `Unreached`, GitHub's no is
//! `Refused`. In this process the sandbox's PATH puts the fake gh first (nextest runs each test in its own process).
use std::path::Path;

use prw_core::github::{Edit, Github, Wrote};
use prw_core::settings::Repo;
use serde_json::json;
use testkit::Sandbox;

use crate::common::PRW;

pub(crate) fn repo() -> Repo {
    Repo {
        repo: "acme/orders".into(),
        name: "orders".into(),
        host: String::new(),
        me: "me".into(),
        folder: String::new(),
    }
}

/// A sandbox whose environment is this process's: the fake gh first on PATH, its world and its log.
pub(crate) fn sandbox(answers: serde_json::Value) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.world(&json!({ "answers": answers }).to_string());
    for (name, value) in s.command(Path::new("gh")).get_envs() {
        if let Some(value) = value {
            std::env::set_var(name, value);
        }
    }
    s
}

pub(crate) fn seen(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .into_iter()
        .map(|call| call.join(" "))
        .collect()
}

#[test]
fn a_comment_is_one_post_that_answers_its_id() {
    let s = sandbox(json!([{"args": ["api"], "stdout": "7001\n"}]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).comment("the words");
    assert_eq!(wrote, Wrote::Done("7001".into()));
    assert_eq!(
        seen(&s),
        ["api repos/acme/orders/issues/167/comments --jq .id -f body=the words"]
    );
}

#[test]
fn a_reply_in_a_thread_is_one_graphql_mutation_with_the_footer() {
    let s = sandbox(json!([{"args": ["api", "graphql"], "stdout": "{}"}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).reply("PRRT_1", "agreed"),
        Wrote::Done(_)
    ));
    let call = seen(&s).remove(0);
    assert!(call.starts_with("api graphql -f query=mutation($thread: ID!, $body: String!)"));
    assert!(call.contains("-f thread=PRRT_1 -f body=agreed"), "{call}");
}

#[test]
fn a_base_change_is_one_pr_edit() {
    let s = sandbox(json!([{"args": ["pr", "edit"], "stdout": ""}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 168).set_base("main"),
        Wrote::Done(_)
    ));
    assert_eq!(seen(&s), ["pr edit 168 -R acme/orders --base main"]);
}

#[test]
fn an_edit_is_one_pr_edit_with_only_the_flags_named() {
    let s = sandbox(json!([{"args": ["pr", "edit"], "stdout": ""}]));
    let github = Github::find().expect("the fake gh");
    let edit = Edit {
        title: Some("ORD-5 New"),
        body_file: Some("body.md"),
        ..Edit::default()
    };
    assert!(matches!(
        github.pr(&repo(), 168).edit(&edit),
        Wrote::Done(_)
    ));
    assert_eq!(
        seen(&s),
        ["pr edit 168 -R acme/orders --title ORD-5 New --body-file body.md"]
    );
}

#[test]
fn a_fold_is_one_graphql_mutation_on_the_node() {
    let s = sandbox(json!([{"args": ["api", "graphql"], "stdout": "{}"}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(github.minimize(&repo(), "IC_9"), Wrote::Done(_)));
    let call = seen(&s).remove(0);
    assert!(
        call.contains("minimizeComment") && call.ends_with("-f id=IC_9"),
        "{call}"
    );
}

#[test]
fn the_commits_of_a_pr_are_who_made_them() {
    let listed = json!([{"author": {"login": "ann"}, "commit": {"author": {"email": "a@x"}}},
        {"author": null, "commit": {"author": {"email": "b@x"}}}]);
    let s = sandbox(json!([{"args": ["api"], "stdout": listed.to_string()}]));
    let github = Github::find().expect("the fake gh");
    let commits = github.pr(&repo(), 167).commits().expect("the commits");
    assert_eq!(
        commits,
        [
            ("ann".to_string(), "a@x".to_string()),
            (String::new(), "b@x".to_string())
        ]
    );
    assert_eq!(
        seen(&s),
        ["api repos/acme/orders/pulls/167/commits?per_page=100"]
    );
}

#[test]
fn the_merged_pr_under_a_branch_is_one_pr_list() {
    let listed = json!([{"number": 160, "state": "MERGED", "baseRefName": "main", "headRefOid": "abc",
        "author": {"login": "me"}, "isCrossRepository": false}]);
    let s = sandbox(json!([{"args": ["pr", "list"], "stdout": listed.to_string()}]));
    let github = Github::find().expect("the fake gh");
    let found = github.merged_under(&repo(), "feature/x", "main");
    assert_eq!(found, Ok(Some((160, "abc".into()))));
    assert!(seen(&s)[0]
        .starts_with("pr list -R acme/orders --head feature/x --state all --limit 10 --json"));
}

#[test]
fn githubs_no_is_a_refusal() {
    let _s =
        sandbox(json!([{"args": ["api"], "stderr": "HTTP 422: Validation Failed", "code": 1}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).comment("x"),
        Wrote::Refused(_)
    ));
}

#[test]
fn a_gh_that_is_killed_may_have_landed() {
    let _s = sandbox(json!([{"args": ["api"], "sleep_ms": 5000}]));
    std::env::set_var("PRW_GH_LIMIT_MS", "300");
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).comment("x"),
        Wrote::Unsure(_)
    ));
}

#[cfg(unix)]
#[test]
fn a_gh_that_cannot_start_never_left_this_mac() {
    use std::os::unix::fs::PermissionsExt;
    let s = sandbox(json!([]));
    let gh = s.bin().join("gh");
    std::fs::remove_file(&gh).expect("the fake gh's link");
    std::fs::write(&gh, "#!/no/such/interpreter\n").expect("a gh that cannot start");
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let github = Github::find().expect("a gh on PATH");
    assert!(matches!(
        github.pr(&repo(), 167).comment("x"),
        Wrote::Unreached(_)
    ));
}
