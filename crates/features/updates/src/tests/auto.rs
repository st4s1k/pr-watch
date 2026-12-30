use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_answers::updateline::Show;
use prw_core::config::Settings;
use prw_core::here::Here;
use prw_core::log;
use prw_errors::Record;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::{clock, uncounted};
use serde_json::json;

use super::Auto;
use crate::checksumsig::ChecksumTrust;
use crate::line::Line;
use crate::releases::Edition;
use crate::saved::Saved;
use crate::swapops::{Exchange, RealSwapOps, SwapOps, REAL_OPS};
use crate::system::{System, UpdateSystem};
use crate::world::{World, LIST_UNREAD};
use crate::{apply::Apply, How};

fn auto<'a>(world: &'a World, here: &'a Here) -> Auto<'a> {
    Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    }
}

const TYPO: &str = "{\"auto_update\": true,\n oops}";

fn behind_with_a_typo(name: &str) -> World {
    let mut world = World::new(name);
    world.config(r#"{"auto_update": true}"#);
    world.one_release_behind(&[]);
    assert_eq!(Settings::of(&world.state_dir).setting("auto_update"), true);
    world.config(TYPO);
    world
}

#[test]
fn an_automatic_update_waits_while_config_json_is_broken_and_installs_once_it_reads() {
    let mut world = behind_with_a_typo("auto-config-typo");
    let here = world.checkout();
    world.git.expect_merge_ff().times(0);
    world.notifier.expect_send().times(0);

    let waits = auto(&world, &here).run();

    assert_eq!(waits["action"], "deferred", "{waits}");
    let message = waits["message"].as_str().unwrap_or_default();
    assert!(
        message.starts_with("the update waits: config.json does not parse: line 2: "),
        "{message}"
    );
    let kept = Saved(&world.state_dir).read();
    assert!(kept["autoTried"].is_null(), "{kept}");
    assert!(kept["autoRetry"].is_null(), "{kept}");
    let conn = store::open(&world.state_dir.db()).unwrap();
    assert!(Record::list(&conn, false).unwrap().is_empty());

    world.git.checkpoint();
    world.notifier.checkpoint();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world.notifier.expect_send().times(1).return_const(());
    world.config(r#"{"auto_update": true}"#);
    let installs = auto(&world, &here).run();

    assert_eq!(installs["action"], "updated", "{installs}");
    assert!(Saved(&world.state_dir).read()["autoWait"].is_null());
}

#[test]
fn an_update_that_waits_for_config_json_says_so_on_the_update_page_and_once_in_the_log() {
    let mut world = behind_with_a_typo("auto-config-shown");
    let here = world.checkout();
    world.git.expect_merge_ff().times(0);
    let auto = auto(&world, &here);

    let ((), lines) = log::captured(|| {
        assert!(!auto.tick());
        assert!(!auto.tick());
    });

    let kept = Saved(&world.state_dir).read();
    assert_eq!(kept["autoWait"]["release"], "v1.1.0", "{kept}");
    let line = Line(&auto.look().status()).answer_typed();
    assert_eq!(line.show, Show::Line);
    let why = line.why.unwrap_or_default();
    assert!(
        why.starts_with("config.json does not parse: line 2: "),
        "{why}"
    );
    let told = lines
        .iter()
        .filter(|line| line.contains("auto-update of v1.1.0 not now: config.json does not parse"));
    assert_eq!(told.count(), 1, "{lines:?}");
}

#[test]
fn a_release_that_waits_for_its_next_try_keeps_its_own_reason_while_config_json_is_broken() {
    let world = behind_with_a_typo("auto-config-retry");
    let here = world.checkout();
    let auto = auto(&world, &here);
    auto.wait("v1.1.0", "the download failed", crate::time::RETRY);
    Saved(&world.state_dir)
        .remember(json!({"autoRetry": {"release": "v1.1.0", "at": clock::stamp(clock::now())}}));

    let answer = auto.run();

    assert_eq!(answer["action"], "deferred", "{answer}");
    let kept = Saved(&world.state_dir).read();
    assert_eq!(kept["autoWait"]["why"], "the download failed", "{kept}");
}

#[test]
fn with_no_newer_release_a_broken_config_json_makes_no_update_wait() {
    let mut world = World::new("auto-config-newest");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.git.expect_count().returning(|_, _, _| Ok(0));
    world.one_release_behind(&[]);
    assert_eq!(Settings::of(&world.state_dir).setting("auto_update"), true);
    world.config(TYPO);

    let answer = auto(&world, &here).run();

    assert_eq!(answer["action"], "none", "{answer}");
    assert!(Saved(&world.state_dir).read()["autoWait"].is_null());
}

fn asked_for_the_list(world: &mut World) -> Arc<AtomicUsize> {
    let asked = Arc::new(AtomicUsize::new(0));
    let full = Arc::clone(&asked);
    world.feed.expect_list().returning(move |_, _| {
        full.fetch_add(1, Ordering::SeqCst);
        Ok("[]".into())
    });
    let quick = Arc::clone(&asked);
    world.feed.expect_list_since().returning(move |_, _, _| {
        quick.fetch_add(1, Ordering::SeqCst);
        Err(prw_core::HostError::NotModified("304".into()))
    });
    asked
}

fn waits_for_the_network(name: &str, saved: &serde_json::Value) {
    uncounted::reset();
    let mut world = World::new(name);
    world.config(r#"{"auto_update": false}"#);
    let here = world.app("github.com/acme/pr-watch");
    let asked = asked_for_the_list(&mut world);
    Saved(&world.state_dir).write(saved);
    let before = Saved(&world.state_dir).read();
    let auto = auto(&world, &here);

    uncounted::paused(true, clock::now());
    let ticked = auto.tick();

    assert_eq!((ticked, asked.load(Ordering::SeqCst)), (false, 0));
    assert_eq!(Saved(&world.state_dir).read(), before);
    let conn = store::open(&world.state_dir.db()).unwrap();
    assert!(Record::list(&conn, false).unwrap().is_empty());

    uncounted::paused(false, clock::now());
    auto.tick();

    assert_eq!(asked.load(Ordering::SeqCst), 1);
    uncounted::reset();
}

#[test]
fn a_due_look_waits_while_the_network_is_gone_and_runs_at_the_first_tick_after() {
    waits_for_the_network("pause-due", &json!({}));
}

#[test]
fn a_quick_look_waits_while_the_network_is_gone_and_runs_at_the_first_tick_after() {
    let looked = json!({"checkedAt": clock::stamp(clock::now())});
    waits_for_the_network("pause-quick", &looked);
}

#[test]
fn an_automatic_update_waits_while_the_network_is_gone_and_installs_after() {
    uncounted::reset();
    let mut world = World::new("pause-install");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    world.notifier.expect_send().times(0);

    uncounted::paused(true, clock::now());
    auto(&world, &here).tick();

    world.git.checkpoint();
    world.notifier.checkpoint();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world.notifier.expect_send().times(1).return_const(());
    uncounted::paused(false, clock::now());
    auto(&world, &here).tick();

    let saved = Saved(&world.state_dir).read();
    assert_eq!(saved["autoResult"]["ok"], true, "{saved}");
    uncounted::reset();
}

#[test]
fn a_look_pressed_by_hand_still_asks_while_the_network_is_gone() {
    uncounted::reset();
    let mut world = World::new("pause-by-hand");
    let here = world.app("github.com/acme/pr-watch");
    let asked = asked_for_the_list(&mut world);

    uncounted::paused(true, clock::now());
    auto(&world, &here).look().check(true);

    assert_eq!(asked.load(Ordering::SeqCst), 1);
    uncounted::reset();
}

#[test]
fn an_installed_update_is_told_once_and_not_tried_again() {
    let mut world = World::new("told");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|_, notice| notice.message.starts_with("PR Watch updated to v1.1.0"))
        .times(1)
        .return_const(());
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };

    let (first, lines) = log::captured(|| auto.run());
    let second = auto.run();

    assert_eq!(first["action"], "updated", "{first}");
    assert_eq!(second["action"], "none", "{second}");
    let installed = lines
        .iter()
        .filter(|line| line.contains("auto-update v1.0.0 -> v1.1.0"));
    assert_eq!(installed.count(), 1, "{lines:?}");
}

#[test]
fn a_release_already_tried_is_not_tried_or_told_again_after_a_moment_without_the_saved_state() {
    let mut world = World::new("auto-unread");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    world.notifier.expect_send().times(0);
    Saved(&world.state_dir).write(&json!({"autoTried": "v1.1.0", "notified": "v1.1.0"}));
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };

    let conn = store::open(&world.state_dir.db()).unwrap();
    TestDb::hide_serve(&conn, "update").unwrap();
    let unread = auto.run();
    auto.look().check(false);
    TestDb::show_serve(&conn, "update").unwrap();
    let after = auto.run();

    assert_eq!(unread["action"], "deferred", "{unread}");
    assert_eq!(after["message"], "already tried v1.1.0", "{after}");
}

#[test]
fn an_automatic_update_after_a_look_without_the_release_list_says_so_and_installs_nothing() {
    let mut world = World::new("auto-list-unread");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    Saved(&world.state_dir).write(&json!({"betas": [], "fullReleases": ["v1.0.0"]}));
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };

    auto.look().check(false);
    let answer = auto.run();

    assert_eq!(answer["action"], "none", "{answer}");
    assert_eq!(answer["message"], LIST_UNREAD);
}

fn installed_with(name: &str, config: &str, sends: usize) {
    let mut world = World::new(name);
    world.config(config);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world.notifier.expect_send().times(sends).return_const(());
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };

    let answer = auto.run();

    assert_eq!(answer["action"], "updated", "{answer}");
}

#[test]
fn with_notifications_off_an_update_installs_and_sends_nothing() {
    installed_with("off", r#"{"auto_update": true, "notifications": false}"#, 0);
}

#[test]
fn outside_the_working_hours_an_update_installs_and_sends_nothing() {
    let now = clock::local_minutes(clock::now());
    let time = |after: u32| {
        let at = (now + after) % (24 * 60);
        format!("{:02}:{:02}", at / 60, at % 60)
    };
    let config = json!({"auto_update": true,
        "working_hours": {"on": true, "from": time(120), "to": time(180)}});
    installed_with("outside", &config.to_string(), 0);
}

#[test]
fn the_automatic_update_installs_while_a_session_works_and_says_so() {
    let mut world = World::new("auto-with-session");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|_, notice| notice.message.contains("v1.1.0"))
        .times(1)
        .return_const(());
    let looked =
        crate::look::Look::of(&world.state_dir, &here, Some(&world.git), Some(&world.feed))
            .look_now();
    assert_eq!(looked["update"]["behind"], 1, "{looked}");
    assert_eq!(looked["install"], true, "{looked}");
    assert!(looked["notNow"].is_null(), "{looked}");

    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };
    let (installed, lines) = log::captured(|| auto.run());

    assert_eq!(installed["action"], "updated", "{installed}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("auto-update v1.0.0 -> v1.1.0")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("not now")),
        "{lines:?}"
    );
    assert_eq!(auto.run()["action"], "none");
}

#[test]
fn an_app_named_pr_watch_with_jira_updates_its_own_folder_and_adds_no_plus_app() {
    let mut world = World::new("auto-own-folder");
    world.config(r#"{"auto_update": true, "jira_site": "https://acme.atlassian.net"}"#);
    let here = world.app("github.com/acme/pr-watch");
    world.publishes_editions("v1.1.0", Edition::App);
    world
        .programs
        .expect_prw()
        .returning(|_, _| Err(std::io::Error::other("no program")));
    world.notifier.expect_send().return_const(());

    let mut look = crate::look::Look::of(&world.state_dir, &here, None, Some(&world.feed));
    look.system = System::Mac;
    look.check(false);
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: None,
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        },
    };
    let result = auto.run();

    assert_eq!(result["action"], "updated", "{result}");
    assert_eq!(
        std::fs::read_to_string(here.dir.join("VERSION")).unwrap(),
        "v1.1.0"
    );
    assert!(!world.folder.join("Apps/PR Watch Plus.app").exists());
}

struct ReadOnlyAutoOps;

impl SwapOps for ReadOnlyAutoOps {
    fn exchange(
        &self,
        target: &std::path::Path,
        fresh: &std::path::Path,
    ) -> Result<Exchange, std::io::Error> {
        RealSwapOps.exchange(target, fresh)
    }

    fn rename(&self, from: &std::path::Path, to: &std::path::Path) -> Result<(), std::io::Error> {
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &std::path::Path) -> Result<(), std::io::Error> {
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, _: &std::path::Path) -> Result<(), std::io::Error> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "permission denied",
        ))
    }
}

fn refused_with(name: &str, config: &str, sends: usize) {
    let mut world = World::new(name);
    world.config(config);
    let here = world.linux_app("github.com/acme/pr-watch");
    let archive_name = System::Linux.archive_name(Edition::for_app(here.app.as_deref()), "v1.1.0");
    let sha_name = format!("{archive_name}.sha256");
    let entry = serde_json::json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-17T00:00:00Z",
        "body": "Notes",
        "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
        "assets": [
            {"name": archive_name},
            {"name": sha_name}
        ]
    }])
    .to_string();
    world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(entry.clone()));
    world.feed.expect_download().times(0);
    world
        .notifier
        .expect_send()
        .withf(|_, notice| notice.message.starts_with("Update not installed: "))
        .times(sends)
        .return_const(());

    let mut look = crate::look::Look::of(&world.state_dir, &here, None, Some(&world.feed));
    look.system = System::Linux;
    look.check(false);

    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: None,
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Linux,
            ops: &ReadOnlyAutoOps,
            trust: ChecksumTrust::Disabled,
        },
    };
    let first = auto.run();
    let second = auto.run();

    assert_eq!(first["action"], "refused", "{first}");
    assert_eq!(second["action"], "none", "{second}");
    assert!(
        second["message"]
            .as_str()
            .unwrap_or_default()
            .contains("already tried v1.1.0"),
        "{second}"
    );
    let conn = store::open(&world.state_dir.db()).unwrap();
    let errors = Record::list(&conn, false).unwrap();
    let kept = errors
        .iter()
        .find(|error| {
            error
                .message
                .starts_with("Automatic update not installed: ")
        })
        .expect("the refusal stays in Errors");
    assert!(
        kept.message.contains("permission denied"),
        "{}",
        kept.message
    );
    assert!(
        errors.iter().all(|error| error.notice.is_none()),
        "no report notifies by itself"
    );
}

#[test]
fn unwritable_folder_is_tried_once_per_release_and_told_once() {
    refused_with("auto-unwritable-once", r#"{"auto_update": true}"#, 1);
}

#[test]
fn with_notifications_off_a_refused_update_is_kept_in_errors_and_sends_nothing() {
    refused_with(
        "auto-unwritable-off",
        r#"{"auto_update": true, "notifications": false}"#,
        0,
    );
}
