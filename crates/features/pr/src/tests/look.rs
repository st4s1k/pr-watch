use super::*;
use crate::cutread::CutRead;
use crate::engine::{Ctx, APP_DRAFT};
use crate::event::PrEvent;
use crate::picture::{Checks, Thread};
use crate::request::PullRequest;
use prw_types::fresh_dir;
use serde_json::json;

struct Shown {
    conn: prw_store::store::Db,
    reg: Registry,
    state_dir: StateDir,
    settings: Settings,
    path: std::path::PathBuf,
}

impl Shown {
    fn new(name: &str, pictures: &[Picture]) -> Self {
        let path = fresh_dir(name);
        let state_dir = StateDir::new(path.clone());
        std::fs::write(
            state_dir.config(),
            json!({"me": "me", "auto_fix": {"on": true}, "auto_push": {"on": true}}).to_string(),
        )
        .unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        let settings = Settings::of(&state_dir);
        for stored in pictures {
            keep::Keep::on(&conn)
                .put_picture(
                    PR,
                    &stored.key,
                    1_000_000,
                    &serde_json::to_string(stored).unwrap(),
                )
                .unwrap();
            PullRequest::first_seen(
                &mut Ctx::new(&mut conn, &reg, &state_dir, &settings),
                &stored.key,
                PrEvent::SeenOpen,
                Pr::InReview,
            )
            .unwrap();
        }
        Self {
            conn,
            reg,
            state_dir,
            settings,
            path,
        }
    }

    fn look(&self, shelf: &PictureShelf) -> Look<'_> {
        Look::new(
            &self.conn,
            &self.reg,
            &self.state_dir,
            &self.settings,
            1_000_000,
        )
        .with_pictures(shelf.clone())
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn picture(key: &str, head: &str) -> Picture {
    Picture {
        key: key.into(),
        mine: true,
        head: head.parse().ok(),
        ..Picture::default()
    }
}

fn thread(id: &str) -> Thread {
    Thread {
        id: id.into(),
        by: "ann".into(),
        ..Thread::default()
    }
}

#[test]
fn building_one_picture_takes_the_read_lock_once() {
    let key = "orders#5";
    let stored = Picture {
        threads: vec![thread("t1"), thread("t2")],
        ..picture(key, "aaaa001")
    };
    let shown = Shown::new("prw-look-lock", &[stored]);
    let look = shown.look(&PictureShelf::new());

    let before = shown.conn.read_locks();
    let seen = look.picture(key).unwrap();

    assert_eq!(seen.threads.len(), 2);
    assert_eq!(shown.conn.read_locks() - before, 1);
}

#[test]
fn building_twenty_pictures_on_one_look_takes_no_settings_stats() {
    let key = "orders#6";
    let shown = Shown::new("prw-look-stats", &[picture(key, "aaaa002")]);
    let look = shown.look(&PictureShelf::new());

    let before = prw_core::configkept::ConfigKept::stats();
    for _ in 0..20 {
        let _ = look.picture(key).unwrap();
    }
    assert_eq!(prw_core::configkept::ConfigKept::stats() - before, 0);
}

#[test]
fn a_write_to_one_pr_rebuilds_only_that_pr_on_a_shared_shelf() {
    let key_a = "orders#10";
    let key_b = "orders#11";
    let shown = Shown::new(
        "prw-look-write",
        &[picture(key_a, "aaaa010"), picture(key_b, "aaaa011")],
    );
    let shelf = PictureShelf::new();
    let look = shown.look(&shelf);

    let pic_a = look.picture(key_a).unwrap();
    let pic_b = look.picture(key_b).unwrap();
    assert!(!pic_a.staged.unread);
    assert!(pic_a.staged.hold_push);
    assert!(!pic_b.staged.unread);
    assert_eq!(shelf.builds(), 2);

    let _ = look.picture(key_a).unwrap();
    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 2);

    let staged = keep::Staged {
        folder: "/tmp/staged".into(),
        head: "aaaa010".parse().ok(),
        read: None,
    };
    keep::Keep::on(&shown.conn)
        .put_staged(key_a, &staged, 1_000_000)
        .unwrap();
    keep::Keep::on(&shown.conn)
        .note_put(STAGED_UNREAD, key_a, "1")
        .unwrap();
    let pic_a = look.picture(key_a).unwrap();
    assert!(pic_a.staged.fixes);
    assert!(pic_a.staged.unread);
    assert_eq!(shelf.builds(), 3);

    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 3);

    keep::Keep::on(&shown.conn)
        .put_switch(key_a, "auto_push", true)
        .unwrap();
    let pic_a = look.picture(key_a).unwrap();
    assert!(!pic_a.staged.hold_push);
    assert_eq!(shelf.builds(), 4);

    let _ = look.picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 4);

    let _ = look.fresh_picture(key_b).unwrap();
    assert_eq!(shelf.builds(), 5);
}

#[test]
fn two_shared_reads_of_one_pr_hand_out_the_same_picture() {
    let key = "orders#13";
    let stored = Picture {
        threads: vec![thread("t1")],
        ..picture(key, "aaaa013")
    };
    let shown = Shown::new("prw-look-shared", &[stored]);
    let shelf = PictureShelf::new();
    let look = shown.look(&shelf);

    let first = look.shared_picture(key).unwrap();
    let second = look.shared_picture(key).unwrap();

    assert!(Rc::ptr_eq(&first, &second));
    assert_eq!(shelf.builds(), 1);
}

#[test]
fn a_write_hands_out_another_shared_picture_and_leaves_the_one_taken_before() {
    let key = "orders#14";
    let stored = Picture {
        threads: vec![thread("t1")],
        ..picture(key, "aaaa014")
    };
    let shown = Shown::new("prw-look-shared-write", &[stored]);
    let shelf = PictureShelf::new();
    let look = shown.look(&shelf);

    let before = look.shared_picture(key).unwrap();
    let staged = keep::Staged {
        folder: "/tmp/staged".into(),
        head: "aaaa014".parse().ok(),
        read: None,
    };
    keep::Keep::on(&shown.conn)
        .put_staged(key, &staged, 1_000_000)
        .unwrap();
    let after = look.shared_picture(key).unwrap();

    assert!(!Rc::ptr_eq(&before, &after));
    assert!(after.staged.fixes);
    assert!(!before.staged.fixes);
}

#[test]
fn a_write_from_another_connection_invalidates_the_built_look() {
    let key = "orders#12";
    let shown = Shown::new("prw-look-other-conn", &[picture(key, "aaaa012")]);
    let shelf = PictureShelf::new();
    let look = shown.look(&shelf);

    assert!(look.picture(key).unwrap().staged.hold_push);
    assert_eq!(shelf.builds(), 1);

    let other = prw_store::store::open(&shown.state_dir.db()).unwrap();
    keep::Keep::on(&other)
        .put_switch(key, "auto_push", true)
        .unwrap();
    drop(other);

    assert!(!look.picture(key).unwrap().staged.hold_push);
    assert_eq!(shelf.builds(), 2);
}

#[test]
fn a_cut_read_holds_a_merging_pr_and_its_your_call_and_no_other_state() {
    let mut shown = Shown::new("prw-look-cut", &[]);
    let key = "orders#5";
    let cut = CutRead {
        pr: key.parse().unwrap(),
        why: "HTTP 502".into(),
    };
    let mut ctx = Ctx::at(&mut shown.conn, &shown.reg, &shown.state_dir, 1_000_000);
    PullRequest::first_seen(&mut ctx, key, PrEvent::SeenOpen, Pr::WaitsForApproval).unwrap();
    cut.keep(ctx.conn).unwrap();
    let never = format!("{}HTTP 502", call::NEVER_WHOLE);
    let mut seen = vec![ctx.picture(key).unwrap()];
    for to in [Pr::Merging, Pr::YourCall] {
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, to, prw_core::table::Who::App, &never)
            .unwrap();
        seen.push(ctx.picture(key).unwrap());
    }
    let whole = Picture {
        key: key.into(),
        ..Picture::default()
    };
    CutRead::forget_read_whole(ctx.conn, &[whole]).unwrap();
    seen.push(ctx.picture(key).unwrap());

    let holds: Vec<CutHold> = seen.into_iter().map(|one| one.cut_hold).collect();
    let waits = CutHold::Merge("HTTP 502".into());
    assert_eq!(
        holds,
        [CutHold::Nothing, waits, CutHold::Nothing, CutHold::CallOver]
    );
}

#[test]
fn rerun_due_is_set_for_app_created_draft_and_clear_for_user_opened_draft() {
    let app_key = "orders#20";
    let user_key = "orders#21";
    let failing_draft = |key: &str, head: &str| {
        let mut pic = Picture {
            checks: Checks {
                failing: 1,
                ..Checks::default()
            },
            ..picture(key, head)
        };
        pic.flags.draft = true;
        pic
    };
    let shown = Shown::new(
        "prw-look-draft-rerun",
        &[
            failing_draft(app_key, "aaaa020"),
            failing_draft(user_key, "aaaa021"),
        ],
    );
    keep::Keep::on(&shown.conn)
        .note_put(APP_DRAFT, app_key, "1")
        .unwrap();

    let look = shown.look(&PictureShelf::new());
    let app_pic = look.picture(app_key).unwrap();
    let user_pic = look.picture(user_key).unwrap();

    assert!(app_pic.flags.draft);
    assert!(!app_pic.your_draft());
    assert!(app_pic.check_flags.rerun_due);

    assert!(user_pic.flags.draft);
    assert!(user_pic.your_draft());
    assert!(!user_pic.check_flags.rerun_due);
}
