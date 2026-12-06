use std::fs;
use std::path::PathBuf;

use prw_core::here::Here;
use prw_core::programs::SignatureFault;

use super::AppSwap;
use crate::releases::Release;
use crate::world::{write_asset, zipped, World};

fn release() -> Release {
    Release {
        version: "v1.1.0".into(),
        date: String::new(),
        notes: String::new(),
        url: String::new(),
        archive: "PR-Watch-v1.1.0.zip".into(),
        sha: "PR-Watch-v1.1.0.zip.sha256".into(),
        beta: false,
    }
}

fn install(world: &World, here: &Here) -> Result<PathBuf, &'static str> {
    AppSwap {
        state_dir: &world.state_dir,
        here,
        branches: &world.branches,
        programs: &world.programs,
    }
    .install(&release())
    .map_err(|refusal| refusal.step)
}

fn refusal(world: &World, here: &Here) -> String {
    let swap = AppSwap {
        state_dir: &world.state_dir,
        here,
        branches: &world.branches,
        programs: &world.programs,
    };
    swap.install(&release())
        .err()
        .map(|refusal| format!("{}: {}", refusal.step, refusal.why))
        .expect("a refusal")
}

fn unverified(name: &str, fault: fn() -> SignatureFault) -> String {
    let mut world = World::new(name);
    let here = world.app("github.com/acme/pr-watch");
    world.publishes("v1.1.0", None);
    world
        .programs
        .expect_verify_signature()
        .returning(move |_| Err(fault()));
    let said = refusal(&world, &here);
    assert_eq!(version(&here), "v1.0.0");
    said
}

fn version(here: &Here) -> String {
    fs::read_to_string(here.dir.join("VERSION")).expect("a version")
}

fn signed(world: &mut World) {
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    world.programs.expect_team_of().returning(|_| None);
}

#[test]
fn the_download_asks_the_apps_upstream_host_and_repo() {
    let mut world = World::new("download");
    let here = world.app("git.example.com/acme/pr-watch");
    let archive = zipped("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);
    world
        .branches
        .expect_download()
        .withf(|host, repo, tag, _, _| {
            host == "git.example.com" && repo.as_str() == "acme/pr-watch" && tag == "v1.1.0"
        })
        .times(2)
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive, &digest);
            Ok(())
        });
    signed(&mut world);

    assert!(install(&world, &here).is_ok());
    assert_eq!(version(&here), "v1.1.0");
}

#[test]
fn an_archive_whose_sha_differs_changes_nothing() {
    let mut world = World::new("sha");
    let here = world.app("github.com/acme/pr-watch");
    world.publishes("v1.1.0", Some(&"0".repeat(64)));
    signed(&mut world);

    assert_eq!(install(&world, &here).map(drop), Err("check"));
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn a_signature_that_does_not_verify_refuses_the_swap() {
    let said = unverified("signature", || {
        SignatureFault::Unverified(Some("no".into()))
    });
    assert_eq!(
        said,
        "check: the app in the archive of v1.1.0: its signature does not verify (no); nothing was changed"
    );
    let silent = unverified("silent", || SignatureFault::Unverified(None));
    assert!(
        silent.contains("its signature does not verify (no reason)"),
        "{silent}"
    );
}

#[test]
fn a_codesign_that_cannot_run_refuses_the_swap_with_its_reason() {
    let said = unverified("no-codesign", || SignatureFault::NotRun("gone".into()));
    assert_eq!(
        said,
        "check: the app in the archive of v1.1.0: codesign cannot run: gone; nothing was changed"
    );
}

#[test]
fn a_fresh_app_signed_by_another_team_is_refused_at_check() {
    let mut world = World::new("team");
    let here = world.app("github.com/acme/pr-watch");
    world.publishes("v1.1.0", None);
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    let installed = here.app.clone().expect("an app");
    world.programs.expect_team_of().returning(move |app| {
        let team = if app == installed { "A" } else { "B" };
        Some(team.into())
    });

    assert_eq!(install(&world, &here).map(drop), Err("check"));
    assert_eq!(version(&here), "v1.0.0");
}
