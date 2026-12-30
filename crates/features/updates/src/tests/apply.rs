#![allow(clippy::disallowed_methods)]

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_answers::updateline::UpdateApplyAnswer;
use prw_core::git::Failed;
use prw_core::here::Here;
use prw_core::log;
use prw_store::store;
use prw_store::testhelp::TestDb;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::json;

use super::Apply;
use crate::appswap::AppSwap;
use crate::checksumsig::{ChecksumKey, ChecksumTrust};
use crate::releases::Edition;
use crate::saved::Saved;
use crate::swapops::{Exchange, RealSwapOps, SwapOps, REAL_OPS};
use crate::system::{System, UpdateSystem};
use crate::world::{tarred_linux_for, write_asset, zipped, World, INSIDE, LIST_UNREAD, NEWEST};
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
        trust: ChecksumTrust::Disabled,
    }
}

#[test]
fn a_checkout_with_local_changes_is_not_updated() {
    let mut world = World::new("changes");
    let here = world.checkout();
    world.one_release_behind(&["file.txt"]);
    world.git.expect_merge_ff().times(0);

    let said = apply(&world, &here).run_typed();

    assert!(!said.ok);
    let message = &said.message;
    assert!(
        message.contains("Uncommitted changes: commit or stash them first."),
        "{message}"
    );
    assert!(message.contains("file.txt"), "{message}");
}

#[test]
fn a_refused_update_names_every_dirty_file() {
    const FILES: &[&str] = &[
        "src/dirty_1.rs",
        "src/dirty_2.rs",
        "src/dirty_3.rs",
        "src/dirty_4.rs",
        "src/dirty_5.rs",
        "src/dirty_6.rs",
        "src/dirty_7.rs",
        "src/dirty_8.rs",
        "src/dirty_9.rs",
        "src/dirty_10.rs",
        "src/dirty_11.rs",
        "src/dirty_12.rs",
    ];
    let mut world = World::new("changes-many");
    let here = world.checkout();
    world.one_release_behind(FILES);
    world.git.expect_merge_ff().times(0);

    let said = apply(&world, &here).run_typed();

    assert!(!said.ok);
    let message = &said.message;
    for file in FILES {
        assert!(message.contains(file), "{message}");
    }
    assert!(!message.contains('\u{2026}'), "{message}");
}

fn refused_for_config(said: &UpdateApplyAnswer, why: &str) {
    assert!(!said.ok, "{said:?}");
    let message = &said.message;
    assert!(
        message.starts_with(&format!("not updated: config.json {why}")),
        "{message}"
    );
    assert!(
        message.ends_with(". Correct it, or press Undo last save in Settings."),
        "{message}"
    );
}

#[test]
fn a_press_on_update_installs_nothing_while_config_json_has_a_typo() {
    let mut world = World::new("press-config-typo");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    world.config("{\"auto_update\": true,\n oops}");

    let said = apply(&world, &here).run_typed();

    refused_for_config(&said, "does not parse: line 2: ");
}

#[test]
fn a_config_json_that_holds_a_list_or_cannot_be_opened_refuses_the_press() {
    let mut world = World::new("press-config-list");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);

    world.config("[]");
    refused_for_config(&apply(&world, &here).run_typed(), "is not a JSON object");

    std::fs::remove_file(world.state_dir.config()).expect("removed");
    std::fs::create_dir(world.state_dir.config()).expect("a folder in its place");
    refused_for_config(&apply(&world, &here).run_typed(), "cannot be read: ");
}

#[test]
fn install_plus_asks_for_no_release_while_config_json_has_a_typo() {
    let mut world = World::new("plus-config-typo");
    let here = world.app("github.com/acme/pr-watch");
    world.feed.expect_list().times(0);
    world.feed.expect_download().times(0);
    world.config("{\"auto_update\": true,\n oops}");

    let said = apply(&world, &here).install_plus_typed();

    refused_for_config(&said, "does not parse: line 2: ");
    assert!(!world.folder.join("Apps/PR Watch Plus.app").exists());
}

#[test]
fn a_clean_checkout_behind_is_fast_forwarded_once_to_the_newest_release() {
    let mut world = World::new("forward");
    assert!(!world.state_dir.config().exists());
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .withf(|_, target| target == NEWEST)
        .times(1)
        .returning(|_, _| Ok(()));

    let (said, lines) = log::captured(|| apply(&world, &here).run_typed());

    assert_eq!(
        (said.updated, said.extra.get("to")),
        (true, Some(&json!("v1.1.0")))
    );
    let updated = lines
        .iter()
        .filter(|line| line.contains("update v1.0.0 -> v1.1.0"));
    assert_eq!(updated.count(), 1, "{lines:?}");
}

#[test]
fn a_checkout_that_cannot_read_the_release_list_does_not_install_a_known_beta() {
    let mut world = World::new("known-beta");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    Saved(&world.state_dir).remember(json!({"betas": ["v1.1.0"], "fullReleases": ["v1.0.0"]}));

    let said = apply(&world, &here).run_typed();

    assert!(said.ok, "{said:?}");
    assert_eq!(said.message, LIST_UNREAD);
}

#[test]
fn a_checkout_whose_kept_marks_know_no_full_release_says_the_list_could_not_be_read() {
    let mut world = World::new("only-betas-known");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    Saved(&world.state_dir).remember(json!({"betas": ["v1.1.0", "v1.0.0"], "fullReleases": []}));

    let said = apply(&world, &here).run_typed();

    assert!(said.ok, "{said:?}");
    assert_eq!(said.message, LIST_UNREAD);
}

#[test]
fn an_update_that_reads_the_release_list_forgets_that_a_look_could_not() {
    let mut world = World::new("apply-reads-again");
    let here = world.checkout();
    world.feed.expect_list().returning(|_, _| {
        Ok(json!([{"tag_name": "v1.0.0", "draft": false, "prerelease": false}]).to_string())
    });
    world.one_release_behind(&[]);
    Saved(&world.state_dir)
        .remember(json!({"betas": [], "fullReleases": ["v1.0.0"], "listUnread": "no answer"}));

    let said = apply(&world, &here).run_typed();

    assert_eq!(said.message, "already up to date at v1.0.0");
    assert!(Saved(&world.state_dir).read()["listUnread"].is_null());
}

#[test]
fn an_update_that_cannot_read_the_release_list_leaves_what_the_last_look_saved() {
    let mut world = World::new("apply-unread-kept");
    let here = world.checkout();
    world.one_release_behind(&[]);
    let kept = json!({"betas": [], "fullReleases": ["v1.0.0"], "etag": "W/\"abc\""});
    Saved(&world.state_dir).write(&kept);

    apply(&world, &here).run_typed();

    assert_eq!(Saved(&world.state_dir).read(), kept);
}

#[test]
fn a_checkout_that_reads_neither_the_release_list_nor_the_kept_marks_installs_nothing_yet() {
    let mut world = World::new("marks-unread");
    let here = world.checkout();
    world.one_release_behind(&[]);
    world.git.expect_merge_ff().times(0);
    Saved(&world.state_dir).remember(json!({"betas": ["v1.1.0"], "fullReleases": ["v1.0.0"]}));

    let conn = store::open(&world.state_dir.db()).unwrap();
    TestDb::hide_serve(&conn, "update").unwrap();
    let said = apply(&world, &here).run_typed();

    assert!(!said.ok, "{said:?}");
    assert_eq!(said.extra.get("retry"), Some(&json!(true)), "{said:?}");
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

    let said = apply(&world, &here).run_typed();

    assert!(!said.ok);
    assert_eq!(said.message, "not updated: Not possible to fast-forward");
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

#[test]
fn install_plus_installs_beside_without_launching_and_reports_installed_app() {
    let mut world = World::new("apply-install-plus");
    let open_log = world.folder.join("open.log");
    std::env::set_var("PRW_OPEN_LOG", &open_log);
    let here = world.app("github.com/acme/pr-watch");
    world.publishes_editions("v1.1.0", Edition::Plus);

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
    let edition = Edition::for_app(here.app.as_deref());
    let archive_name = System::Linux.archive_name(edition, "v1.1.0");
    let sha_name = format!("{archive_name}.sha256");
    let entry = json!([{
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
    let archive = tarred_linux_for(edition, "v1.1.0");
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
    let said = runner.run_typed();

    assert!(said.ok, "{said:?}");
    assert_eq!(
        said.extra.get("steps").and_then(|steps| steps.get(0)),
        Some(&json!("downloaded, SHA-256 checked"))
    );
}

#[test]
fn unwritable_folder_returns_link_and_no_retry_without_downloading() {
    let mut world = World::new("apply-unwritable");
    let here = world.linux_app("github.com/acme/pr-watch");
    let url = "https://github.com/acme/pr-watch/releases/tag/v1.1.0";
    let archive_name = System::Linux.archive_name(Edition::for_app(here.app.as_deref()), "v1.1.0");
    let sha_name = format!("{archive_name}.sha256");
    let entry = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-17T00:00:00Z",
        "body": "Notes",
        "html_url": url,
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

    let mut runner = apply(&world, &here);
    runner.system = System::Linux;
    runner.ops = &ReadOnlySwapOps;
    let said = runner.run_typed();

    assert!(!said.ok, "{said:?}");
    assert_eq!(said.extra.get("retry"), Some(&json!(false)), "{said:?}");
    assert_eq!(said.extra.get("link"), Some(&json!(url)), "{said:?}");
    assert!(said.message.contains(url), "{said:?}");
    assert_eq!(said.link().as_deref(), Some(url));
}

#[test]
fn install_plus_is_refused_on_non_macos_systems() {
    for system in [System::Linux, System::Windows] {
        let world = World::new("apply-plus-non-mac");
        let here = world.linux_app("github.com/acme/pr-watch");
        let mut runner = apply(&world, &here);
        runner.system = system;

        let said = runner.install_plus_typed();

        assert!(!said.ok, "{system:?}: {said:?}");
        assert!(
            said.message.contains("macOS app bundle"),
            "{system:?}: {}",
            said.message
        );
    }
}

#[test]
fn signed_adhoc_mac_and_linux_installs_report_exact_verification_status() {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[33u8; 32]).expect("test seed");
    let bytes: [u8; 32] = pair.public_key().as_ref().try_into().expect("32-byte key");
    let trust = ChecksumTrust::Required(ChecksumKey::from_bytes(bytes));

    let mac_archive = zipped("v1.1.0");
    let mac_sha = format!(
        "{}  PR-Watch-v1.1.0.zip\n",
        AppSwap::sha256_hex(&mac_archive)
    )
    .into_bytes();
    let mac_sig = format!("{}\n", STANDARD.encode(pair.sign(&mac_sha).as_ref())).into_bytes();
    let mac_entry = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-27T00:00:00Z",
        "body": "Notes",
        "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
        "assets": [
            {"name": "PR-Watch-v1.1.0.zip"},
            {"name": "PR-Watch-v1.1.0.zip.sha256"},
            {"name": "PR-Watch-v1.1.0.zip.sha256.sig"}
        ]
    }])
    .to_string();

    let mut mac_world = World::new("apply-mac-signed-adhoc");
    let mac_here = mac_world.app("github.com/acme/pr-watch");
    mac_world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(mac_entry.clone()));
    mac_world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            let body = if name.ends_with(".sha256.sig") {
                mac_sig.as_slice()
            } else if name.ends_with(".sha256") {
                mac_sha.as_slice()
            } else {
                mac_archive.as_slice()
            };
            std::fs::write(folder.join(name), body).expect("write asset");
            Ok(())
        });
    mac_world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    mac_world.programs.expect_team_of().returning(|_| None);
    mac_world
        .programs
        .expect_prw()
        .returning(|_, _| ran("true"));

    let mut mac_runner = apply(&mac_world, &mac_here);
    mac_runner.trust = trust.clone();
    let mac_said = mac_runner.run_typed();
    assert!(mac_said.ok, "{mac_said:?}");
    assert_eq!(
        mac_said.extra.get("steps").and_then(|steps| steps.get(0)),
        Some(&json!(
            "downloaded, SHA-256, checksum signature, and ad-hoc code signature checked"
        ))
    );

    let mut linux_world = World::new("apply-linux-signed");
    let linux_here = linux_world.linux_app("github.com/acme/pr-watch");
    let linux_edition = Edition::for_app(linux_here.app.as_deref());
    let linux_archive_name = System::Linux.archive_name(linux_edition, "v1.1.0");
    let linux_sha_name = format!("{linux_archive_name}.sha256");
    let linux_sig_name = format!("{linux_sha_name}.sig");
    let linux_archive = tarred_linux_for(linux_edition, "v1.1.0");
    let linux_sha = format!(
        "{}  {linux_archive_name}\n",
        AppSwap::sha256_hex(&linux_archive)
    )
    .into_bytes();
    let linux_sig = format!("{}\n", STANDARD.encode(pair.sign(&linux_sha).as_ref())).into_bytes();
    let linux_entry = json!([{
        "tag_name": "v1.1.0",
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-27T00:00:00Z",
        "body": "Notes",
        "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
        "assets": [
            {"name": linux_archive_name},
            {"name": linux_sha_name},
            {"name": linux_sig_name}
        ]
    }])
    .to_string();
    linux_world
        .feed
        .expect_list()
        .returning(move |_, _| Ok(linux_entry.clone()));
    linux_world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            let body = if name.ends_with(".sha256.sig") {
                linux_sig.as_slice()
            } else if name.ends_with(".sha256") {
                linux_sha.as_slice()
            } else {
                linux_archive.as_slice()
            };
            std::fs::write(folder.join(name), body).expect("write asset");
            Ok(())
        });
    linux_world
        .programs
        .expect_prw()
        .returning(|_, _| ran("true"));

    let mut linux_runner = apply(&linux_world, &linux_here);
    linux_runner.system = System::Linux;
    linux_runner.trust = trust;
    let linux_said = linux_runner.run_typed();
    assert!(linux_said.ok, "{linux_said:?}");
    assert_eq!(
        linux_said.extra.get("steps").and_then(|steps| steps.get(0)),
        Some(&json!("downloaded, SHA-256 and checksum signature checked"))
    );
}
