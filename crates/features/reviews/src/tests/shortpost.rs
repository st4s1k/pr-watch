use super::*;
use crate::checkspass::ChecksPass;
use crate::conflictpass::ConflictPass;
use crate::sessionworld::{World, KEY};
use prw_core::githost::MockGitHost;
use prw_core::githost::{HostComment, Why, Wrote};
use prw_types::footer::Footer;

const BODY: &str = "<!-- marker -->\nthe suggestions";

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn kind(key: &str) -> &'static Kind {
    Kind::find(key).expect("the kind")
}

fn logged_in(login: &'static str) -> MockGitHost {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .returning(move |_| Ok(login.parse().unwrap()));
    account
}

fn earlier(world: &World, key: &str, left: &str) {
    keep::Keep::on(&world.conn)
        .note_put(COMMENT, &format!("{key}/{KEY}"), left)
        .unwrap();
}

fn replace(world: &mut World, key: &str, host: Option<&MockGitHost>) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    world.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(state_dir, host.map(|host| host as &dyn GitHost), &close);
        post.replace(kind(key), ctx, &repo(), &pr, BODY)
    })
}

fn replaces_the_one_before(key: &str, noun: &str) {
    let mut world = World::new(&format!("replace-{key}"));
    earlier(&world, key, r#"{"id":"7001","run":1}"#);
    let mut host = logged_in("me");
    host.expect_note()
        .withf(|_, number, body| *number == prw_types::PrNumber::new(301) && body == BODY)
        .times(1)
        .returning(|_, _, _| Wrote::Done("7002".into()));
    host.expect_delete_comment()
        .withf(|_, id| id == "7001")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let said = replace(&mut world, key, Some(&host)).unwrap();
    assert_eq!(
        said,
        format!("{KEY}: the {noun} posted as one PR comment (7002), the earlier one deleted\n")
    );
    let kept = keep::Keep::on(&world.conn)
        .note_get(COMMENT, &format!("{key}/{KEY}"))
        .unwrap()
        .map(|raw| Left::read(&raw).id);
    assert_eq!(kept.as_deref(), Some("7002"));
}

type End = fn(&mut Ctx, &ShortPost, &Repo, &PrKey, &str, bool) -> Result<String, Failure>;

fn a_stopped_pass_posts_nothing(key: &str, end: End, noun: &str) {
    let mut world = World::new(&format!("stopped-{key}"));
    let host = MockGitHost::new();
    let pr: PrKey = KEY.parse().unwrap();
    let refused = world.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(state_dir, Some(&host), &close);
        end(ctx, &post, &repo(), &pr, "a-session", true).unwrap_err()
    });
    assert!(
        refused.line.starts_with(&format!("no {noun} runs on")),
        "{}",
        refused.line
    );
}

#[test]
fn the_conflict_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
    replaces_the_one_before("conflict", "conflict pass");
    a_stopped_pass_posts_nothing("conflict", ConflictPass::end, "conflict pass");
}

#[test]
fn the_failing_check_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
    replaces_the_one_before("checks", "failing-check pass");
    a_stopped_pass_posts_nothing("checks", ChecksPass::end, "failing-check pass");
}

#[test]
fn a_comment_of_this_run_is_already_posted_and_nothing_goes_to_github() {
    let mut world = World::new("replace-same-run");
    world.running("rev-1");
    let run = door::Kept::read(&world.conn, PASS, KEY)
        .unwrap()
        .expect("the pass")
        .since;
    earlier(
        &world,
        "conflict",
        &format!(r#"{{"id":"7001","run":{run}}}"#),
    );
    let said = replace(&mut world, "conflict", Some(&logged_in("me"))).unwrap();
    assert!(said.contains("is already posted (7001)"), "{said}");
}

#[test]
fn gh_that_does_not_post_as_you_posts_nothing() {
    let mut world = World::new("replace-other-login");
    for account in [None, Some(logged_in("someone"))] {
        let refused = replace(&mut world, "conflict", account.as_ref()).unwrap_err();
        assert_eq!(
            refused.line,
            "not posted: GitHub token does not post as you on this host"
        );
    }
}

fn kept_id(world: &World, key: &str) -> Option<String> {
    keep::Keep::on(&world.conn)
        .note_get(COMMENT, &format!("{key}/{KEY}"))
        .unwrap()
        .map(|raw| Left::read(&raw).id)
}

fn comment(id: u64, by: &str, body: &str) -> HostComment {
    HostComment {
        id,
        by: Some(by.into()),
        body: Footer::Short.add(body),
    }
}

#[test]
fn a_comment_github_did_not_answer_that_landed_is_kept_and_not_posted_again() {
    let mut world = World::new("replace-unsure-landed");
    world.running("rev-1");
    earlier(&world, "conflict", r#"{"id":"7001","run":1}"#);
    let mut host = logged_in("me");
    host.expect_note()
        .times(1)
        .returning(|_, _, _| Wrote::Unsure(Why("timed out".into())));
    host.expect_conversation()
        .withf(|_, number| *number == prw_types::PrNumber::new(301))
        .times(1)
        .returning(|_, _| {
            Ok(vec![
                comment(7001, "me", BODY),
                comment(7002, "them", BODY),
                comment(7003, "me", BODY),
            ])
        });
    host.expect_delete_comment()
        .withf(|_, id| id == "7001")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));

    let said = replace(&mut world, "conflict", Some(&host)).unwrap();

    assert_eq!(
        said,
        format!(
            "{KEY}: the conflict pass posted as one PR comment (7003), the earlier one deleted\n"
        )
    );
    assert_eq!(kept_id(&world, "conflict").as_deref(), Some("7003"));
    let again = replace(&mut world, "conflict", Some(&host)).unwrap();
    assert!(again.contains("is already posted (7003)"), "{again}");
}

#[test]
fn a_comment_github_did_not_answer_that_is_not_on_the_pr_keeps_the_earlier_one() {
    let mut world = World::new("replace-unsure-missing");
    earlier(&world, "conflict", r#"{"id":"7001","run":1}"#);
    let mut host = logged_in("me");
    host.expect_note()
        .times(1)
        .returning(|_, _, _| Wrote::Unsure(Why("timed out".into())));
    host.expect_conversation()
        .times(1)
        .returning(|_, _| Ok(vec![comment(7001, "me", BODY)]));
    host.expect_delete_comment().times(0);

    let refused = replace(&mut world, "conflict", Some(&host)).unwrap_err();

    assert!(
        refused.line.contains("nothing of it is on the PR"),
        "{}",
        refused.line
    );
    assert_eq!(kept_id(&world, "conflict").as_deref(), Some("7001"));
}

#[test]
fn a_comment_that_never_left_is_refused_as_before_and_reads_nothing() {
    let mut world = World::new("replace-unreached");
    let mut host = logged_in("me");
    host.expect_note()
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(Why("cannot reach GitHub".into())));
    host.expect_conversation().times(0);

    let refused = replace(&mut world, "conflict", Some(&host)).unwrap_err();

    assert_eq!(refused.line, "not posted: cannot reach GitHub");
    assert_eq!(kept_id(&world, "conflict"), None);
}

#[test]
fn a_comment_github_did_not_answer_and_a_failed_read_says_to_check_the_pr_first() {
    let mut world = World::new("replace-unsure-unread");
    let mut host = logged_in("me");
    host.expect_note()
        .times(1)
        .returning(|_, _, _| Wrote::Unsure(Why("timed out".into())));
    host.expect_conversation()
        .times(1)
        .returning(|_, _| Err(prw_core::HostError::TimedOut));

    let refused = replace(&mut world, "conflict", Some(&host)).unwrap_err();

    assert!(
        refused
            .line
            .contains("GitHub did not answer; check the PR before posting again"),
        "{}",
        refused.line
    );
    assert_eq!(kept_id(&world, "conflict"), None);
}
