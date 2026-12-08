use std::path::Path;

use prw_core::programs::MockPrograms;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, KEY};

use super::*;

#[test]
fn a_branch_with_someone_elses_commits_is_not_rebased() {
    let world = World::new("foreign");
    let mut mocks = Mocks::default();
    mocks.reads.expect_commits().returning(|_, _| {
        Ok(vec![
            prw_core::githost::CommitAuthor {
                login: "me".parse().ok(),
                email: "me@example.test".into(),
            },
            prw_core::githost::CommitAuthor {
                login: "bob".parse().ok(),
                email: "bob@example.test".into(),
            },
        ])
    });
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let picture = picture("old");
    let rebase = Rebase {
        rebases: mocks.rebases(&world.state_dir),
        repo: &repo,
        pr: &pr,
        folder: &world.folder,
        picture: &picture,
    };
    let skip = Skip::before(&rebase).unwrap().unwrap();
    assert_eq!(
        (skip.why, skip.text.as_str()),
        ("foreign", "the branch has commits by bob")
    );
}

fn checking(ran: Result<(bool, String), Failed>) -> Option<Skip> {
    let mut programs = MockPrograms::new();
    let mut ran = Some(ran);
    programs
        .expect_run_check()
        .times(1)
        .returning(move |_, _, _| ran.take().unwrap());
    Skip::check(&programs, "make test", Path::new("acme-orders"))
}

#[test]
fn a_failing_check_keeps_its_last_lines() {
    let output: Vec<String> = (1..=25).map(|line| format!("line {line}")).collect();
    let skip = checking(Ok((false, output.join("\n")))).unwrap();
    assert_eq!(skip.text, "the check failed (make test)");
    assert!(skip.detail.starts_with("line 6\n"), "{}", skip.detail);
    assert!(skip.detail.ends_with("line 25"), "{}", skip.detail);
}
