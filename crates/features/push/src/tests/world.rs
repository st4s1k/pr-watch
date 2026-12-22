use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::reread;

use crate::pushworld::{picture, Mocks, World, KEY, NOW};

use super::*;

fn session(kind: Kind, key: &str, pr: &str) -> Record {
    Record {
        kind,
        key: prw_sessions::SessionKey::parse(key),
        pr: pr.into(),
        ..Record::new(format!("{}-1", kind.word()).parse().unwrap())
    }
}

#[test]
fn a_build_session_started_with_no_pr_is_the_owner_through_its_ticket() {
    let tickets = vec!["ORD-7".parse().unwrap()];
    let build = session(Kind::Build, "ORD-7", "");
    assert!(WorldOf::works(&build, Some(Kind::Build), "o#1", &tickets));
    let other = session(Kind::Build, "ORD-9", "");
    assert!(!WorldOf::works(&other, Some(Kind::Build), "o#1", &tickets));
}

#[test]
fn a_world_whose_picture_cannot_be_read_is_an_error_not_a_missing_owner() {
    let mut world = World::new("world-unread-picture");
    let card = Picture {
        ticket: "ORD-7".parse().ok(),
        ..picture("head")
    };
    world.pr(KEY, Pr::Fixing, card);
    let build = session(Kind::Build, "ORD-7", "");
    Record::claim(&mut world.conn, &build, false).unwrap();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE pictures SET facts = 'unread' WHERE tbl = 'pr' AND key = ?1",
                [KEY],
            )
        })
        .unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let of = WorldOf {
        pr: &pr,
        git: &mocks.git,
        checkouts: Checkouts::new(&state_dir, &mocks.git, &mocks.host),
    };
    assert!(of.read(&world.ctx(NOW), Some(Kind::Build), NOW).is_err());
}

#[test]
fn a_pr_with_no_picture_reads_ok_with_no_ticket_owner() {
    let mut world = World::new("world-no-picture");
    let build = session(Kind::Build, "ORD-7", "");
    Record::claim(&mut world.conn, &build, false).unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let of = WorldOf {
        pr: &pr,
        git: &mocks.git,
        checkouts: Checkouts::new(&state_dir, &mocks.git, &mocks.host),
    };
    let found = of.read(&world.ctx(NOW), Some(Kind::Build), NOW).unwrap();
    assert!(!found.owner_alive);
}

#[test]
fn a_build_session_that_began_before_the_stay_still_began_but_a_fix_session_must_begin_in_it() {
    let build = Record {
        began: 10,
        ..session(Kind::Build, "ORD-7", "")
    };
    assert!(WorldOf::began_for(&build, 50));
    let fix = Record {
        began: 10,
        ..session(Kind::Fix, "", "o#1")
    };
    assert!(!WorldOf::began_for(&fix, 50));
    assert!(WorldOf::began_for(&fix, 5));
}

#[test]
fn the_other_owners_are_found_by_their_pr() {
    let fix = session(Kind::Fix, "", "o#1");
    assert!(WorldOf::works(&fix, Some(Kind::Fix), "o#1", &[]));
    assert!(!WorldOf::works(&fix, Some(Kind::Fix), "o#2", &[]));
    assert!(!WorldOf::works(&fix, None, "o#1", &[]));
}

#[test]
fn the_world_reads_the_folders_head_stop_and_leftovers() {
    let mut world = World::new("world");
    world.pr(KEY, Pr::InReview, picture("head"));
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    std::fs::create_dir_all(place.join(".git")).unwrap();
    let mut git = MockGit::new();
    git.expect_rebasing_from()
        .withf(move |dir| dir == place)
        .returning(|_| Some("before".into()));
    git.expect_head()
        .returning(|_| Ok("aaaa222".parse().unwrap()));
    git.expect_files()
        .returning(|_, _| Ok(vec!["a.txt".into(), "b.txt".into()]));
    let branches = MockGitHost::new();
    let state_dir = world.state_dir.clone();
    let of = WorldOf {
        pr: &pr,
        git: &git,
        checkouts: Checkouts::new(&state_dir, &git, &branches),
    };
    let found = of.read(&world.ctx(NOW), None, NOW).unwrap();
    assert_eq!(found.stopped_from.as_deref(), Some("before"));
    assert_eq!(found.folder_head.as_deref(), Some("aaaa222"));
    assert_eq!(found.unsaved, 2);
}

#[test]
fn a_world_whose_sessions_cannot_be_read_is_an_error_not_an_empty_folder() {
    let mut world = World::new("world-unread");
    world.pr(KEY, Pr::InReview, picture("head"));
    world.sessions_unreadable();
    let pr: PrKey = KEY.parse().unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let of = WorldOf {
        pr: &pr,
        git: &mocks.git,
        checkouts: Checkouts::new(&state_dir, &mocks.git, &mocks.host),
    };
    let why = of.read(&world.ctx(NOW), None, NOW).unwrap_err();
    assert!(why.line.contains("sessions"), "{why}");
}

fn read_beside_a_damaged_ended(name: &str, damaged: &Record) -> Result<reread::World, Failure> {
    let mut world = World::new(name);
    let card = Picture {
        ticket: "ORD-5".parse().ok(),
        ..picture("head")
    };
    world.pr(KEY, Pr::Fixing, card);
    world.session("fix-1", Kind::Fix);
    world.end("fix-1");
    Record::claim(&mut world.conn, damaged, false).unwrap();
    world.end(damaged.id.as_str());
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET kind = 'unread' WHERE id = ?1",
                [&damaged.id],
            )
        })
        .unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    WorldOf {
        pr: &pr,
        git: &mocks.git,
        checkouts: Checkouts::new(&state_dir, &mocks.git, &mocks.host),
    }
    .read(&world.ctx(NOW), Some(Kind::Fix), 0)
}

#[test]
fn a_damaged_session_that_ended_on_another_pr_stops_no_push() {
    for (name, damaged) in [
        ("other-pr", session(Kind::Build, "", "shop#9")),
        ("other-ticket", session(Kind::Build, "ORD-9", "")),
    ] {
        let found = read_beside_a_damaged_ended(name, &damaged).unwrap();
        assert!(found.owner_began, "{name}");
        assert!(!found.owner_alive, "{name}");
    }
}

#[test]
fn a_damaged_session_that_ended_and_may_be_the_owner_of_the_pr_refuses_its_push() {
    for (name, damaged) in [
        ("own-pr", session(Kind::Build, "", KEY)),
        ("own-ticket", session(Kind::Build, "ORD-5", "")),
        ("names-nothing", session(Kind::Build, "", "")),
    ] {
        let why = read_beside_a_damaged_ended(name, &damaged)
            .err()
            .unwrap()
            .line;
        assert!(why.contains("unread"), "{name}: {why}");
    }
}
