use super::*;
use crate::checkspass::ChecksPass;
use crate::conflictpass::ConflictPass;
use crate::sessionworld::{World, KEY};
use prw_core::account::MockAccount;
use prw_core::githost::Wrote;
use prw_core::prwrites::MockPrWrites;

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

fn logged_in(login: &'static str) -> MockAccount {
    let mut account = MockAccount::new();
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

fn replace(
    world: &mut World,
    key: &str,
    account: Option<&MockAccount>,
    writes: &MockPrWrites,
) -> Result<String, Failure> {
    let pr: PrKey = KEY.parse().unwrap();
    world.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(
            state_dir,
            account.map(|account| account as &dyn Account),
            Some(writes),
            &close,
        );
        post.replace(kind(key), ctx, &repo(), &pr, BODY)
    })
}

fn replaces_the_one_before(key: &str, noun: &str) {
    let mut world = World::new(&format!("replace-{key}"));
    earlier(&world, key, r#"{"id":"7001","run":1}"#);
    let mut writes = MockPrWrites::new();
    writes
        .expect_note()
        .withf(|_, number, body| *number == prw_types::PrNumber::new(301) && body == BODY)
        .times(1)
        .returning(|_, _, _| Wrote::Done("7002".into()));
    writes
        .expect_delete_comment()
        .withf(|_, id| id == "7001")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let said = replace(&mut world, key, Some(&logged_in("me")), &writes).unwrap();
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
    let writes = MockPrWrites::new();
    let pr: PrKey = KEY.parse().unwrap();
    let refused = world.ctx(|state_dir, sessions, programs, ctx| {
        let close = Close::of(state_dir, sessions, programs);
        let post = ShortPost::of(state_dir, None, Some(&writes), &close);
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
    let said = replace(
        &mut world,
        "conflict",
        Some(&logged_in("me")),
        &MockPrWrites::new(),
    )
    .unwrap();
    assert!(said.contains("is already posted (7001)"), "{said}");
}

#[test]
fn gh_that_does_not_post_as_you_posts_nothing() {
    let mut world = World::new("replace-other-login");
    let writes = MockPrWrites::new();
    for account in [None, Some(logged_in("someone"))] {
        let refused = replace(&mut world, "conflict", account.as_ref(), &writes).unwrap_err();
        assert_eq!(
            refused.line,
            "not posted: gh does not post as you on this host"
        );
    }
}
