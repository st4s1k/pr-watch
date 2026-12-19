#![allow(clippy::disallowed_methods)]

use prw_core::git::Failed;
use prw_core::here::Here;
use prw_core::log;
use prw_store::store;
use serde_json::json;

use super::Apply;
use crate::appswap::AppSwap;
use crate::migration::Migration;
use crate::releases::Edition;
use crate::swapops::{Exchange, RealSwapOps, SwapOps, REAL_OPS};
use crate::system::System;
use crate::world::{tarred_linux, write_asset, zipped, World, INSIDE, NEWEST};
use crate::How;

fn apply<'a>(world: &'a World, here: &'a Here) -> Apply<'a> {
    Apply {
        state_dir: &world.state_dir,
        how: How::Update,
        here,
        git: Some(&world.git),
        feed: Some(&world.feed),
        programs: &world.programs,
        notifier: &world.notifier,
        system: System::Mac,
        ops: &REAL_OPS,
    }
}

#[test]
fn a_checkout_with_local_changes_is_not_updated() {
    let mut world = World::new("changes");
    let here = world.checkout();
    world.one_release_behind(&["file.txt"]);
    world.git.expect_merge_ff().times(0);

    let said = apply(&world, &here).run();

    assert_eq!(said["ok"], false);
    let message = said["message"].as_str().expect("a message");
    assert!(
        message.contains("Uncommitted changes: commit or stash them first."),
        "{message}"
    );
    assert!(message.contains("file.txt"), "{message}");
}

#[test]
fn a_clean_checkout_behind_is_fast_forwarded_once_to_the_newest_release() {
    let mut world = World::new("forward");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .withf(|_, target| target == NEWEST)
        .times(1)
        .returning(|_, _| Ok(()));

    let (said, lines) = log::captured(|| apply(&world, &here).run());

    assert_eq!(
        (&said["updated"], &said["to"]),
        (&true.into(), &"v1.1.0".into())
    );
    let updated = lines
        .iter()
        .filter(|line| line.contains("update v1.0.0 -> v1.1.0"));
    assert_eq!(updated.count(), 1, "{lines:?}");
}

#[test]
fn a_fast_forward_git_refuses_says_not_updated() {
    let mut world = World::new("refused");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .returning(|_, _| Err(Failed::Said("Not possible to fast-forward".into())));

    let said = apply(&world, &here).run();

    assert_eq!(said["ok"], false);
    assert_eq!(said["message"], "not updated: Not possible to fast-forward");
}

fn ran(command: &str) -> std::io::Result<std::process::Child> {
    std::process::Command::new(command).spawn()
}

#[test]
fn the_new_app_merges_the_skills_after_the_swap() {
    let mut world = World::new("new-app-skills");
    let here = world.app("github.com/acme/pr-watch");
    let state = world.state_dir.to_string_lossy().into_owned();
    world
        .programs
        .expect_prw()
        .withf(move |tool, args| {
            *tool == prw_core::session::Tool::TicketWorkflow
                && args == ["update", "skills", "--state-dir", state.as_str()]
        })
        .times(1)
        .returning(|_, _| ran("true"));

    let said = apply(&world, &here).skills_by_new_app("v1.1.0");

    assert_eq!(said, "skills: merged by v1.1.0");
}

#[test]
fn a_new_app_that_cannot_merge_the_skills_says_not_merged() {
    let mut world = World::new("new-app-skills-fail");
    let here = world.app("github.com/acme/pr-watch");
    world.programs.expect_prw().returning(|_, _| ran("false"));

    let said = apply(&world, &here).skills_by_new_app("v1.1.0");

    assert!(said.starts_with("skills: not merged by v1.1.0"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_hung_skills_merge_stops_at_its_limit() {
    use std::os::unix::process::CommandExt;
    use std::time::Duration;

    let mut world = World::new("new-app-skills-timeout");
    let here = world.app("github.com/acme/pr-watch");
    world.programs.expect_prw().returning(|_, _| {
        let mut command = std::process::Command::new("sh");
        command.args(["-c", "sleep 3600"]);
        command.process_group(0);
        command.spawn()
    });

    let said = apply(&world, &here).skills_by_new_app_with("v1.1.0", Duration::from_millis(100));

    assert!(
        said.starts_with("skills: not merged by v1.1.0")
            && said.contains(prw_core::process::STOPPED),
        "{said}"
    );
}

fn publish_release(world: &mut World, version: &str) {
    let entry = json!([{
        "tag_name": version,
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-16T00:00:00Z",
        "body": "Notes",
        "html_url": format!("https://github.com/acme/pr-watch/releases/tag/{version}"),
        "assets": [
            {"name": format!("PR-Watch-{version}.zip")},
            {"name": format!("PR-Watch-{version}.zip.sha256")},
            {"name": format!("PR-Watch-Plus-{version}.zip")},
            {"name": format!("PR-Watch-Plus-{version}.zip.sha256")}
        ]
    }])
    .to_string();
    world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(entry.clone()));
    let archive = zipped(version);
    let digest = AppSwap::sha256_hex(&archive);
    world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive, &digest);
            Ok(())
        });
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    world.programs.expect_team_of().returning(|_| None);
}

#[test]
fn install_plus_installs_beside_without_launching_and_reports_installed_app() {
    let mut world = World::new("apply-install-plus");
    let open_log = world.folder.join("open.log");
    std::env::set_var("PRW_OPEN_LOG", &open_log);
    let here = world.app("github.com/acme/pr-watch");
    publish_release(&mut world, "v1.1.0");

    let said = apply(&world, &here).install_plus();

    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["updated"], true, "{said}");
    let installed = said["installedApp"].as_str().expect("installedApp path");
    assert!(installed.ends_with("PR Watch Plus.app"), "{installed}");
    assert_eq!(
        std::fs::read_to_string(std::path::Path::new(installed).join(INSIDE).join("VERSION"))
            .unwrap(),
        "v1.1.0"
    );
    assert_eq!(
        std::fs::read_to_string(here.dir.join("VERSION")).unwrap(),
        "v1.0.0"
    );
    assert!(
        !open_log.exists(),
        "must release lock before launching Plus"
    );
}

#[test]
fn run_for_plus_installs_beside_and_reports_installed_app() {
    let mut world = World::new("apply-run-for-plus");
    let open_log = world.folder.join("open.log");
    std::env::set_var("PRW_OPEN_LOG", &open_log);
    let here = world.app("github.com/acme/pr-watch");
    publish_release(&mut world, "v1.1.0");

    let said = apply(&world, &here).run_for(Some(Edition::Plus));

    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["updated"], true, "{said}");
    let installed = said["installedApp"].as_str().expect("installedApp path");
    assert!(installed.ends_with("PR Watch Plus.app"), "{installed}");
    assert!(
        !open_log.exists(),
        "must release lock before launching Plus"
    );
}

#[test]
fn run_for_app_swaps_in_place_and_dismisses_plus_migration() {
    let mut world = World::new("apply-run-for-app");
    let here = world.app("github.com/acme/pr-watch");
    publish_release(&mut world, "v1.1.0");
    world.programs.expect_prw().returning(|_, _| ran("true"));
    let db = store::open(&world.state_dir.db()).unwrap();
    assert!(!Migration::is_dismissed(&db));

    let said = apply(&world, &here).run_for(Some(Edition::App));

    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["updated"], true, "{said}");
    assert!(said["installedApp"].is_null(), "{said}");
    assert_eq!(
        std::fs::read_to_string(here.dir.join("VERSION")).unwrap(),
        "v1.1.0"
    );
    assert!(Migration::is_dismissed(&db));
}

struct ReadOnlySwapOps;

impl SwapOps for ReadOnlySwapOps {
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

#[test]
fn linux_install_reports_sha256_checked_without_signature() {
    let mut world = World::new("apply-linux-step");
    let here = world.linux_app("github.com/acme/pr-watch");
    let entry = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-17T00:00:00Z",
        "body": "Notes",
        "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
        "assets": [
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz"},
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz.sha256"}
        ]
    }])
    .to_string();
    world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(entry.clone()));
    let archive = tarred_linux("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);
    world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive, &digest);
            Ok(())
        });
    world.programs.expect_prw().returning(|_, _| ran("true"));

    let mut runner = apply(&world, &here);
    runner.system = System::Linux;
    let said = runner.run();

    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["steps"][0], "downloaded, SHA-256 checked");
}

#[test]
fn unwritable_folder_returns_link_and_no_retry_without_downloading() {
    let mut world = World::new("apply-unwritable");
    let here = world.linux_app("github.com/acme/pr-watch");
    let url = "https://github.com/acme/pr-watch/releases/tag/v1.1.0";
    let entry = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-17T00:00:00Z",
        "body": "Notes",
        "html_url": url,
        "assets": [
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz"},
            {"name": "PR-Watch-v1.1.0-linux-x86_64.tar.gz.sha256"}
        ]
    }])
    .to_string();
    world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(entry.clone()));
    world.feed.expect_download().times(0);

    let mut runner = apply(&world, &here);
    runner.system = System::Linux;
    runner.ops = &ReadOnlySwapOps;
    let said = runner.run();

    assert_eq!(said["ok"], false, "{said}");
    assert_eq!(said["retry"], false, "{said}");
    assert_eq!(said["link"], url, "{said}");
    assert!(
        said["message"].as_str().unwrap_or_default().contains(url),
        "{said}"
    );
}
