use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_core::here::Here;
use prw_core::programs::SignatureFault;
use ring::signature::{Ed25519KeyPair, KeyPair};

use super::{download_verified, AppSwap};
use crate::checksumsig::{ChecksumKey, ChecksumTrust};
use crate::releases::{Edition, Release};
use crate::swapops::{Exchange, RealSwapOps, SwapOps, WinSwap, OLD_PREFIX, REAL_OPS};
use crate::system::{System, UpdateSystem, Verified};
use crate::world::{
    tarred_linux, tarred_linux_for, tarred_without_app, write_asset, zipped, zipped_windows,
    zipped_windows_for, World,
};

fn release() -> Release {
    Release {
        version: "v1.1.0".into(),
        date: String::new(),
        notes: String::new(),
        url: String::new(),
        archive: "PR-Watch-v1.1.0.zip".into(),
        sha: "PR-Watch-v1.1.0.zip.sha256".into(),
        sig: None,
        beta: false,
    }
}

fn install(world: &World, here: &Here) -> Result<Option<PathBuf>, &'static str> {
    AppSwap {
        state_dir: &world.state_dir,
        here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install(&release())
    .map(|swapped| swapped.old)
    .map_err(|refusal| refusal.step)
}

fn refusal(world: &World, here: &Here) -> String {
    let swap = AppSwap {
        state_dir: &world.state_dir,
        here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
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
    world
        .programs
        .expect_team_of()
        .returning(|_| Some("T".into()));
}

#[test]
fn the_download_asks_the_apps_upstream_host_and_repo() {
    let mut world = World::new("download");
    let here = world.app("git.example.com/acme/pr-watch");
    let archive = zipped("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);
    world
        .feed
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

#[cfg(unix)]
#[test]
fn a_mac_update_keeps_the_app_folder_and_swaps_only_its_contents() {
    use std::os::unix::fs::MetadataExt;

    let mut world = World::new("kept-folder");
    let here = world.app("github.com/acme/pr-watch");
    let app = here.app.clone().unwrap();
    world.publishes("v1.1.0", None);
    signed(&mut world);
    let before = fs::metadata(&app).unwrap().ino();

    let old = install(&world, &here)
        .unwrap_or_else(|step| panic!("{step}"))
        .expect("the old contents");

    assert_eq!(fs::metadata(&app).unwrap().ino(), before);
    assert_eq!(version(&here), "v1.1.0");
    assert_eq!(
        fs::read_to_string(old.join("Resources/pr-watch/VERSION")).unwrap(),
        "v1.0.0"
    );
    assert!(!app.join("Contents/Contents").exists());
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
fn an_installed_app_whose_team_cannot_be_read_refuses_the_swap() {
    let mut world = World::new("noteam");
    let here = world.app("github.com/acme/pr-watch");
    world.publishes("v1.1.0", None);
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    world.programs.expect_team_of().returning(|_| None);

    let said = refusal(&world, &here);
    assert!(said.starts_with("check: "), "{said}");
    assert!(said.contains("team cannot be read"), "{said}");
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn a_fresh_app_whose_team_cannot_be_read_refuses_the_swap() {
    let mut world = World::new("freshnoteam");
    let here = world.app("github.com/acme/pr-watch");
    world.publishes("v1.1.0", None);
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    let installed = here.app.clone().expect("an app");
    world
        .programs
        .expect_team_of()
        .returning(move |app| (app == installed).then(|| "A".into()));

    assert_eq!(install(&world, &here).map(drop), Err("check"));
    assert_eq!(version(&here), "v1.0.0");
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

#[test]
fn install_beside_verifies_and_installs_without_replacing_current_app() {
    let mut world = World::new("beside");
    let here = world.app("github.com/acme/pr-watch");
    let archive = zipped("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);
    world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive, &digest);
            Ok(())
        });
    signed(&mut world);

    let target = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install_beside(&release(), "PR Watch Plus.app")
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why))
    .path;

    assert_eq!(
        target.file_name().and_then(|n| n.to_str()),
        Some("PR Watch Plus.app")
    );
    assert_eq!(version(&here), "v1.0.0");
    assert_eq!(
        fs::read_to_string(target.join(crate::world::INSIDE).join("VERSION")).unwrap(),
        "v1.1.0"
    );

    let archive_v2 = zipped("v1.2.0");
    let digest_v2 = AppSwap::sha256_hex(&archive_v2);
    let mut world2 = World::new("beside-upgrade");
    let here2 = world2.app("github.com/acme/pr-watch");
    let existing_plus = here2
        .app
        .as_ref()
        .unwrap()
        .with_file_name("PR Watch Plus.app");
    fs::create_dir_all(existing_plus.join(crate::world::INSIDE)).unwrap();
    fs::write(
        existing_plus.join(crate::world::INSIDE).join("VERSION"),
        "v1.1.0",
    )
    .unwrap();
    world2
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive_v2, &digest_v2);
            Ok(())
        });
    signed(&mut world2);
    let mut rel_v2 = release();
    rel_v2.version = "v1.2.0".into();
    let target2 = AppSwap {
        state_dir: &world2.state_dir,
        here: &here2,
        feed: &world2.feed,
        programs: &world2.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install_beside(&rel_v2, "PR Watch Plus.app")
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why))
    .path;
    assert_eq!(
        fs::read_to_string(target2.join(crate::world::INSIDE).join("VERSION")).unwrap(),
        "v1.2.0"
    );
    assert!(!existing_plus
        .with_file_name(".PR Watch Plus.old.app")
        .exists());
}

#[cfg(unix)]
struct RecordingOps {
    calls: std::sync::Mutex<Vec<String>>,
}

#[cfg(unix)]
impl RecordingOps {
    fn new() -> Self {
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[cfg(unix)]
impl SwapOps for RecordingOps {
    fn exchange(&self, target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error> {
        self.calls.lock().unwrap().push(format!(
            "exchange({}, {})",
            target.display(),
            fresh.display()
        ));
        RealSwapOps.exchange(target, fresh)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("rename({}, {})", from.display(), to.display()));
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("remove_entry({})", path.display()));
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("check_writable({})", dir.display()));
        RealSwapOps.check_writable(dir)
    }
}

#[cfg(unix)]
#[test]
fn swap_in_exchanges_in_one_step_without_moving_the_app_away() {
    let root = std::env::temp_dir().join(format!("prw-swap-in-one-step-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app = root.join("PR Watch.app");
    let fresh = root.join("fresh.app");
    let old = root.join(".PR Watch.old.app");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("v"), "0").unwrap();
    fs::create_dir_all(&fresh).unwrap();
    fs::write(fresh.join("v"), "1").unwrap();

    let ops = RecordingOps::new();
    AppSwap::swap_in(&app, &fresh, &old, &ops).unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));

    let calls = ops.calls();
    assert_eq!(
        calls,
        vec![
            format!("remove_entry({})", old.display()),
            format!("exchange({}, {})", app.display(), fresh.display()),
            format!("rename({}, {})", fresh.display(), old.display()),
        ]
    );
    assert!(!calls
        .iter()
        .any(|c| c.starts_with(&format!("rename({},", app.display()))));
    assert_eq!(fs::read_to_string(app.join("v")).unwrap(), "1");
    assert_eq!(fs::read_to_string(old.join("v")).unwrap(), "0");
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn real_ops_exchange_swaps_two_folders_in_one_step() {
    let root = std::env::temp_dir().join(format!("prw-real-ops-exchange-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let a = root.join("a.app");
    let b = root.join("b.app");
    fs::create_dir_all(&a).unwrap();
    fs::write(a.join("from"), "a").unwrap();
    fs::create_dir_all(&b).unwrap();
    fs::write(b.join("from"), "b").unwrap();

    let outcome = REAL_OPS.exchange(&a, &b).unwrap();
    assert!(matches!(outcome, Exchange::Swapped));
    assert_eq!(fs::read_to_string(a.join("from")).unwrap(), "b");
    assert_eq!(fs::read_to_string(b.join("from")).unwrap(), "a");
    let _ = fs::remove_dir_all(&root);
}

struct UnsupportedExchange;

impl SwapOps for UnsupportedExchange {
    fn exchange(&self, _: &Path, _: &Path) -> Result<Exchange, std::io::Error> {
        Ok(Exchange::Unsupported)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.check_writable(dir)
    }
}

struct ReadOnlyOps;

impl SwapOps for ReadOnlyOps {
    fn exchange(&self, target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error> {
        RealSwapOps.exchange(target, fresh)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, _: &Path) -> Result<(), std::io::Error> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "read-only folder",
        ))
    }
}

struct FailOnRename {
    fail_at: usize,
    seen: AtomicUsize,
}

impl SwapOps for FailOnRename {
    fn exchange(&self, target: &Path, fresh: &Path) -> Result<Exchange, std::io::Error> {
        RealSwapOps.exchange(target, fresh)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        let count = self.seen.fetch_add(1, Ordering::SeqCst) + 1;
        if count == self.fail_at {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected move failure",
            ));
        }
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.check_writable(dir)
    }
}

struct NoExchangeExpected;

impl SwapOps for NoExchangeExpected {
    fn exchange(&self, _: &Path, _: &Path) -> Result<Exchange, std::io::Error> {
        panic!("exchange must not be called when target is missing")
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.rename(from, to)
    }

    fn remove_entry(&self, path: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.remove_entry(path)
    }

    fn check_writable(&self, dir: &Path) -> Result<(), std::io::Error> {
        RealSwapOps.check_writable(dir)
    }
}

#[test]
fn fallback_swap_replaces_app_and_restores_old_if_second_step_fails() {
    let root = std::env::temp_dir().join(format!("prw-swap-fallback-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app = root.join("PR Watch.app");
    let fresh = root.join("fresh.app");
    let old = root.join(".PR Watch.old.app");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&fresh).unwrap();
    fs::write(app.join("v"), "old").unwrap();
    fs::write(fresh.join("v"), "new").unwrap();

    AppSwap::swap_in(&app, &fresh, &old, &UnsupportedExchange)
        .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));
    assert_eq!(fs::read_to_string(app.join("v")).unwrap(), "new");
    assert_eq!(fs::read_to_string(old.join("v")).unwrap(), "old");

    let missing_fresh = root.join("gone.app");
    let err = AppSwap::swap_in(&app, &missing_fresh, &old, &UnsupportedExchange).unwrap_err();
    assert_eq!(err.step, "swap");
    assert_eq!(fs::read_to_string(app.join("v")).unwrap(), "new");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn swap_into_missing_target_moves_fresh_without_exchange() {
    let root = std::env::temp_dir().join(format!("prw-swap-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let target = root.join("PR Watch Plus.app");
    let fresh = root.join("fresh.app");
    let old = root.join(".PR Watch Plus.old.app");
    fs::create_dir_all(&fresh).unwrap();
    fs::write(fresh.join("v"), "plus").unwrap();

    AppSwap::swap_in(&target, &fresh, &old, &NoExchangeExpected)
        .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));
    assert_eq!(fs::read_to_string(target.join("v")).unwrap(), "plus");
    let _ = fs::remove_dir_all(&root);
}

fn linux_release(version: &str) -> Release {
    Release {
        version: version.into(),
        date: String::new(),
        notes: String::new(),
        url: format!("https://github.com/acme/pr-watch/releases/tag/{version}"),
        archive: format!("PR-Watch-{version}-linux-x86_64.tar.gz"),
        sha: format!("PR-Watch-{version}-linux-x86_64.tar.gz.sha256"),
        sig: None,
        beta: false,
    }
}

fn windows_release(version: &str) -> Release {
    Release {
        version: version.into(),
        date: String::new(),
        notes: String::new(),
        url: format!("https://github.com/acme/pr-watch/releases/tag/{version}"),
        archive: format!("PR-Watch-{version}-windows-x86_64.zip"),
        sha: format!("PR-Watch-{version}-windows-x86_64.zip.sha256"),
        sig: None,
        beta: false,
    }
}

fn installed(world: &World, here: &Here, system: System, release: &Release) -> Option<PathBuf> {
    AppSwap {
        state_dir: &world.state_dir,
        here,
        feed: &world.feed,
        programs: &world.programs,
        system,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install(release)
    .unwrap_or_else(|r| panic!("{} to {}: {}", r.step, release.version, r.why))
    .old
}

fn licence_files_stay_through_two_updates(
    world: &World,
    here: &Here,
    system: System,
    release_of: fn(&str) -> Release,
) {
    for tag in ["v1.1.0", "v1.2.0"] {
        installed(world, here, system, &release_of(tag));
        assert_eq!(version(here), tag);
        for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
            assert!(here.dir.join(licence).exists(), "{tag} lacks {licence}");
        }
    }
}

#[test]
fn a_linux_folder_with_the_licence_files_takes_the_next_update() {
    let mut world = World::new("linux-licences");
    let here = world.linux_app("github.com/acme/pr-watch");
    world.serves(tarred_linux);

    licence_files_stay_through_two_updates(&world, &here, System::Linux, linux_release);
}

#[test]
fn a_windows_folder_with_the_licence_files_takes_the_next_update() {
    let mut world = World::new("win-licences");
    let here = world.windows_app("github.com/acme/pr-watch");
    world.serves(zipped_windows);

    licence_files_stay_through_two_updates(&world, &here, System::Windows, windows_release);
}

#[test]
fn linux_archive_installs_new_version_and_keeps_exec_bits() {
    let mut world = World::new("linux-install");
    let here = world.linux_app("github.com/acme/pr-watch");
    world.serves(tarred_linux);

    let old = installed(&world, &here, System::Linux, &linux_release("v1.1.0"));

    assert!(old.is_some());
    assert_eq!(version(&here), "v1.1.0");
    assert_eq!(
        fs::read(here.dir.join("pr-watch-app")).unwrap(),
        b"new-linux-app"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(here.dir.join("pr-watch-app"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "pr-watch-app must stay executable");
        let bin_mode = fs::metadata(here.dir.join("bin/pr-watch"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(bin_mode & 0o111, 0, "bin/pr-watch must stay executable");
    }
}

#[test]
fn windows_archive_installs_new_version_in_same_folder() {
    let mut world = World::new("win-install");
    let here = world.windows_app("github.com/acme/pr-watch");
    world.serves(zipped_windows);

    let old = installed(&world, &here, System::Windows, &windows_release("v1.1.0"));

    assert!(old.is_none());
    assert_eq!(version(&here), "v1.1.0");
    assert_eq!(
        fs::read(here.dir.join("pr-watch-app.exe")).unwrap(),
        b"new-win-app"
    );
    assert_eq!(
        fs::read(here.dir.join("bin/pr-watch.exe")).unwrap(),
        b"new-win-prw"
    );
}

fn edition_release(system: System, edition: Edition, version: &str) -> Release {
    let archive = system.archive_name(edition, version);
    let sha = format!("{archive}.sha256");
    Release {
        version: version.into(),
        date: String::new(),
        notes: String::new(),
        url: format!("https://github.com/acme/pr-watch/releases/tag/{version}"),
        archive,
        sha,
        sig: None,
        beta: false,
    }
}

#[test]
fn plus_linux_and_windows_archives_install_new_version() {
    let mut linux_world = World::new("linux-plus-install");
    let linux_here = linux_world.linux_app("github.com/acme/pr-watch");
    linux_world.serves(|tag| tarred_linux_for(Edition::Plus, tag));
    let linux_rel = edition_release(System::Linux, Edition::Plus, "v1.1.0");
    assert_eq!(
        linux_rel.archive,
        "PR-Watch-Plus-v1.1.0-linux-x86_64.tar.gz"
    );
    let old = installed(&linux_world, &linux_here, System::Linux, &linux_rel);
    assert!(old.is_some());
    assert_eq!(version(&linux_here), "v1.1.0");

    let mut win_world = World::new("win-plus-install");
    let win_here = win_world.windows_app("github.com/acme/pr-watch");
    win_world.serves(|tag| zipped_windows_for(Edition::Plus, tag));
    let win_rel = edition_release(System::Windows, Edition::Plus, "v1.1.0");
    assert_eq!(win_rel.archive, "PR-Watch-Plus-v1.1.0-windows-x86_64.zip");
    let old = installed(&win_world, &win_here, System::Windows, &win_rel);
    assert!(old.is_none());
    assert_eq!(version(&win_here), "v1.1.0");
}

#[test]
fn wrong_version_inside_or_missing_folder_refuses_and_keeps_files() {
    for (name, archive) in [
        ("wrong-version", tarred_linux("v9.9.9")),
        ("missing-folder", tarred_without_app()),
    ] {
        let mut world = World::new(name);
        let here = world.linux_app("github.com/acme/pr-watch");
        let digest = AppSwap::sha256_hex(&archive);
        world
            .feed
            .expect_download()
            .returning(move |_, _, _, asset, folder| {
                write_asset(folder, asset, &archive, &digest);
                Ok(())
            });

        let err = AppSwap {
            state_dir: &world.state_dir,
            here: &here,
            feed: &world.feed,
            programs: &world.programs,
            system: System::Linux,
            ops: &REAL_OPS,
            trust: ChecksumTrust::Disabled,
        }
        .install(&linux_release("v1.1.0"))
        .err()
        .expect("refusal");

        assert_eq!(err.step, "check", "{name}: {}", err.why);
        assert_eq!(version(&here), "v1.0.0", "{name}");
        assert_eq!(fs::read(here.dir.join("pr-watch-app")).unwrap(), b"old-app");
    }
}

#[test]
fn unwritable_folder_refuses_before_download_without_retry() {
    let mut world = World::new("unwritable");
    let here = world.linux_app("github.com/acme/pr-watch");
    world.feed.expect_download().times(0);

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Linux,
        ops: &ReadOnlyOps,
        trust: ChecksumTrust::Disabled,
    }
    .install(&linux_release("v1.1.0"))
    .err()
    .expect("refusal");

    assert_eq!(err.step, "writable");
    assert!(!err.retry);
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn foreign_top_entry_refuses_before_download_and_keeps_file() {
    let mut world = World::new("foreign");
    let here = world.windows_app("github.com/acme/pr-watch");
    let foreign = here.dir.join("my-notes.txt");
    fs::write(&foreign, "keep me").unwrap();
    world.feed.expect_download().times(0);

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Windows,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install(&windows_release("v1.1.0"))
    .err()
    .expect("refusal");

    assert_eq!(err.step, "foreign");
    assert!(!err.retry);
    assert!(err.why.contains("my-notes.txt"), "{}", err.why);
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "keep me");
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn windows_entry_swap_rolls_back_all_moves_when_third_move_fails() {
    let root = std::env::temp_dir().join(format!("prw-winswap-rollback-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let target = root.join("app");
    let fresh = root.join("fresh");
    fs::create_dir_all(target.join("bin")).unwrap();
    fs::create_dir_all(fresh.join("bin")).unwrap();
    fs::write(target.join("CHANGELOG.md"), "old-log").unwrap();
    fs::write(target.join("UPSTREAM"), "old-up").unwrap();
    fs::write(target.join("bin/pr-watch.exe"), "old-bin").unwrap();
    fs::write(target.join("pr-watch-app.exe"), "old-exe").unwrap();
    fs::write(target.join("VERSION"), "v1.0.0").unwrap();
    fs::write(fresh.join("CHANGELOG.md"), "new-log").unwrap();
    fs::write(fresh.join("UPSTREAM"), "new-up").unwrap();
    fs::write(fresh.join("bin/pr-watch.exe"), "new-bin").unwrap();
    fs::write(fresh.join("pr-watch-app.exe"), "new-exe").unwrap();
    fs::write(fresh.join("VERSION"), "v1.1.0").unwrap();

    let ops = FailOnRename {
        fail_at: 3,
        seen: AtomicUsize::new(0),
    };
    let err = WinSwap {
        ops: &ops,
        stamp: 100,
    }
    .swap(&target, &fresh)
    .unwrap_err();

    assert_eq!(err.step, "swap");
    assert_eq!(
        fs::read_to_string(target.join("CHANGELOG.md")).unwrap(),
        "old-log"
    );
    assert_eq!(
        fs::read_to_string(target.join("UPSTREAM")).unwrap(),
        "old-up"
    );
    assert_eq!(
        fs::read_to_string(target.join("bin/pr-watch.exe")).unwrap(),
        "old-bin"
    );
    assert_eq!(
        fs::read_to_string(target.join("pr-watch-app.exe")).unwrap(),
        "old-exe"
    );
    assert_eq!(
        fs::read_to_string(target.join("VERSION")).unwrap(),
        "v1.0.0"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn windows_cut_swap_before_version_keeps_old_version_and_next_update_repairs_it() {
    let mut world = World::new("win-cut-repair");
    let here = world.windows_app("github.com/acme/pr-watch");
    fs::write(here.dir.join("pr-watch-app.exe"), b"new-win-app").unwrap();
    fs::write(
        here.dir.join(format!("{OLD_PREFIX}100-pr-watch-app.exe")),
        b"old-app",
    )
    .unwrap();
    fs::write(here.dir.join("LICENSE-MIT"), b"mit").unwrap();
    assert_eq!(version(&here), "v1.0.0");

    world.serves(zipped_windows);

    installed(&world, &here, System::Windows, &windows_release("v1.1.0"));

    assert_eq!(version(&here), "v1.1.0");
    assert!(!here
        .dir
        .join(format!("{OLD_PREFIX}100-pr-watch-app.exe"))
        .exists());
}

#[test]
fn sweep_old_removes_leftover_files_at_next_start() {
    let root = std::env::temp_dir().join(format!("prw-sweep-old-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("bin")).unwrap();
    let old_exe = root.join(format!("{OLD_PREFIX}1-pr-watch-app.exe"));
    let old_bin = root
        .join("bin")
        .join(format!("{OLD_PREFIX}1-pr-watch-session.exe"));
    let live_exe = root.join("pr-watch-app.exe");
    fs::write(&old_exe, b"old").unwrap();
    fs::write(&old_bin, b"old-session").unwrap();
    fs::write(&live_exe, b"live").unwrap();

    AppSwap::sweep_old(&root);

    assert!(!old_exe.exists());
    assert!(!old_bin.exists());
    assert!(live_exe.exists());
    let _ = fs::remove_dir_all(&root);
}

#[cfg(windows)]
#[allow(clippy::disallowed_methods)]
#[test]
fn windows_swaps_while_a_program_runs_from_the_folder_and_cleans_up_after() {
    use std::process::{Command, Stdio};

    let mut world = World::new("win-live-swap");
    let here = world.windows_app("github.com/acme/pr-watch");
    let comspec =
        std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
    let live_exe = here.dir.join("pr-watch-app.exe");
    fs::copy(&comspec, &live_exe).expect("copy cmd.exe");

    let mut child = Command::new(&live_exe)
        .args(["/C", "set /p _="])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn running exe");
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        child.try_wait().expect("try_wait").is_none(),
        "child must stay running before swap"
    );

    let probe_old = here.dir.with_file_name("PR-Watch-probe-rename");
    if fs::rename(&here.dir, &probe_old).is_ok() {
        fs::rename(&probe_old, &here.dir).expect("restore folder");
    }

    let archive = zipped_windows("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);
    world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            write_asset(folder, name, &archive, &digest);
            Ok(())
        });

    AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Windows,
        ops: &REAL_OPS,
        trust: ChecksumTrust::Disabled,
    }
    .install(&windows_release("v1.1.0"))
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));

    assert!(
        child.try_wait().expect("try_wait").is_none(),
        "child must still be running after swap"
    );
    assert_eq!(version(&here), "v1.1.0");
    assert_eq!(fs::read(&live_exe).unwrap(), b"new-win-app");
    let leftover = || {
        fs::read_dir(&here.dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(OLD_PREFIX))
    };
    assert!(leftover(), "running old exe stays aside while alive");

    drop(child.stdin.take());
    let _ = child.kill();
    let _ = child.wait();
    AppSwap::sweep_old(&here.dir);
    assert!(!leftover(), "old exe deleted at next start");
}

fn keypair(seed: u8) -> (Ed25519KeyPair, ChecksumTrust) {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).expect("test seed");
    let bytes: [u8; 32] = pair.public_key().as_ref().try_into().expect("32-byte key");
    (
        pair,
        ChecksumTrust::Required(ChecksumKey::from_bytes(bytes)),
    )
}

fn signed_release(base: Release) -> Release {
    let sig = format!("{}.sig", base.sha);
    Release {
        sig: Some(sig),
        ..base
    }
}

fn serve_signed(world: &mut World, archive: Vec<u8>, sha_body: Vec<u8>, sig_body: Vec<u8>) {
    world
        .feed
        .expect_download()
        .returning(move |_, _, _, name, folder| {
            let bytes = if name.ends_with(".sha256.sig") {
                sig_body.as_slice()
            } else if name.ends_with(".sha256") {
                sha_body.as_slice()
            } else {
                archive.as_slice()
            };
            fs::write(folder.join(name), bytes).expect("write asset");
            Ok(())
        });
}

#[test]
fn valid_ed25519_signature_accepts_adhoc_mac_and_linux_updates() {
    let (pair, trust) = keypair(21);
    let mac_archive = zipped("v1.1.0");
    let mac_sha = format!(
        "{}  PR-Watch-v1.1.0.zip\n",
        AppSwap::sha256_hex(&mac_archive)
    )
    .into_bytes();
    let mac_sig = format!("{}\n", STANDARD.encode(pair.sign(&mac_sha).as_ref())).into_bytes();

    let mut mac_world = World::new("ed25519-mac-adhoc");
    let mac_here = mac_world.app("github.com/acme/pr-watch");
    serve_signed(&mut mac_world, mac_archive, mac_sha, mac_sig);
    mac_world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    mac_world.programs.expect_team_of().returning(|_| None);

    let mac_done = AppSwap {
        state_dir: &mac_world.state_dir,
        here: &mac_here,
        feed: &mac_world.feed,
        programs: &mac_world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: trust.clone(),
    }
    .install(&signed_release(release()))
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));
    assert_eq!(version(&mac_here), "v1.1.0");
    assert_eq!(
        mac_done.verified,
        Verified {
            checksum_sig: true,
            app_team: false,
        }
    );

    let linux_archive = tarred_linux("v1.1.0");
    let linux_sha = format!(
        "{}  PR-Watch-v1.1.0-linux-x86_64.tar.gz\n",
        AppSwap::sha256_hex(&linux_archive)
    )
    .into_bytes();
    let linux_sig = format!("{}\n", STANDARD.encode(pair.sign(&linux_sha).as_ref())).into_bytes();

    let mut linux_world = World::new("ed25519-linux");
    let linux_here = linux_world.linux_app("github.com/acme/pr-watch");
    serve_signed(&mut linux_world, linux_archive, linux_sha, linux_sig);

    let linux_done = AppSwap {
        state_dir: &linux_world.state_dir,
        here: &linux_here,
        feed: &linux_world.feed,
        programs: &linux_world.programs,
        system: System::Linux,
        ops: &REAL_OPS,
        trust,
    }
    .install(&signed_release(linux_release("v1.1.0")))
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));
    assert_eq!(version(&linux_here), "v1.1.0");
    assert_eq!(
        linux_done.verified,
        Verified {
            checksum_sig: true,
            app_team: false,
        }
    );
}

#[test]
fn tampered_sha256_is_rejected_when_checksum_signing_is_enabled() {
    let (pair, trust) = keypair(22);
    let archive = tarred_linux("v1.1.0");
    let real_sha = format!(
        "{}  PR-Watch-v1.1.0-linux-x86_64.tar.gz\n",
        AppSwap::sha256_hex(&archive)
    )
    .into_bytes();
    let sig = format!("{}\n", STANDARD.encode(pair.sign(&real_sha).as_ref())).into_bytes();
    let tampered_sha =
        format!("{}  PR-Watch-v1.1.0-linux-x86_64.tar.gz\n", "f".repeat(64)).into_bytes();

    let mut world = World::new("ed25519-tampered");
    let here = world.linux_app("github.com/acme/pr-watch");
    serve_signed(&mut world, archive, tampered_sha, sig);

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Linux,
        ops: &REAL_OPS,
        trust,
    }
    .install(&signed_release(linux_release("v1.1.0")))
    .err()
    .expect("tampered checksum must fail");

    assert_eq!(err.step, "check");
    assert!(err.why.contains("checksum signature"), "{}", err.why);
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn wrong_key_signature_is_rejected_when_checksum_signing_is_enabled() {
    let (other_pair, _) = keypair(23);
    let (_, trusted) = keypair(24);
    let archive = tarred_linux("v1.1.0");
    let sha = format!(
        "{}  PR-Watch-v1.1.0-linux-x86_64.tar.gz\n",
        AppSwap::sha256_hex(&archive)
    )
    .into_bytes();
    let wrong_sig = format!("{}\n", STANDARD.encode(other_pair.sign(&sha).as_ref())).into_bytes();

    let mut world = World::new("ed25519-wrong-key");
    let here = world.linux_app("github.com/acme/pr-watch");
    serve_signed(&mut world, archive, sha, wrong_sig);

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Linux,
        ops: &REAL_OPS,
        trust: trusted,
    }
    .install(&signed_release(linux_release("v1.1.0")))
    .err()
    .expect("wrong key must fail");

    assert_eq!(err.step, "check");
    assert!(err.why.contains("checksum signature"), "{}", err.why);
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn missing_signature_or_misconfigured_key_fails_closed_before_downloading() {
    let (_, trust) = keypair(25);
    for (name, policy) in [
        ("missing-sig", trust),
        (
            "misconfigured-key",
            ChecksumTrust::Misconfigured("not valid hex or base64".into()),
        ),
    ] {
        let mut world = World::new(name);
        let here = world.linux_app("github.com/acme/pr-watch");
        world.feed.expect_download().times(0);

        let err = AppSwap {
            state_dir: &world.state_dir,
            here: &here,
            feed: &world.feed,
            programs: &world.programs,
            system: System::Linux,
            ops: &REAL_OPS,
            trust: policy,
        }
        .install(&linux_release("v1.1.0"))
        .err()
        .expect("must fail closed");

        assert_eq!(err.step, "check", "{name}: {}", err.why);
        assert_eq!(version(&here), "v1.0.0", "{name}");
    }
}

#[test]
fn team_signed_mac_app_still_refuses_different_team_even_with_valid_checksum_signature() {
    let (pair, trust) = keypair(26);
    let archive = zipped("v1.1.0");
    let sha = format!("{}  PR-Watch-v1.1.0.zip\n", AppSwap::sha256_hex(&archive)).into_bytes();
    let sig = format!("{}\n", STANDARD.encode(pair.sign(&sha).as_ref())).into_bytes();

    let mut world = World::new("ed25519-team-mismatch");
    let here = world.app("github.com/acme/pr-watch");
    let installed = here.app.clone().expect("an app");
    serve_signed(&mut world, archive, sha, sig);
    world
        .programs
        .expect_verify_signature()
        .returning(|_| Ok(()));
    world.programs.expect_team_of().returning(move |app| {
        let team = if app == installed { "TEAM1" } else { "TEAM2" };
        Some(team.into())
    });

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust,
    }
    .install(&signed_release(release()))
    .err()
    .expect("team mismatch must fail");

    assert_eq!(err.step, "check");
    assert!(err.why.contains("TEAM1"), "{}", err.why);
    assert_eq!(version(&here), "v1.0.0");
}

struct EnvRestore {
    key: &'static str,
    previous: Option<String>,
}

impl EnvRestore {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = std::env::var(key).ok();
        std::env::set_var(key, value);
        Self { key, previous }
    }
}

impl Drop for EnvRestore {
    fn drop(&mut self) {
        if let Some(prev) = &self.previous {
            std::env::set_var(self.key, prev);
        } else {
            std::env::remove_var(self.key);
        }
    }
}

#[test]
fn download_verified_verifies_checksum_signature_and_returns_archive() {
    let (pair, _) = keypair(27);
    let _guard = EnvRestore::set(
        "PRW_UPDATE_PUBLIC_KEY",
        &STANDARD.encode(pair.public_key().as_ref()),
    );
    let archive = zipped("v1.1.0");
    let sha = format!("{}  PR-Watch-v1.1.0.zip\n", AppSwap::sha256_hex(&archive)).into_bytes();
    let sig = format!("{}\n", STANDARD.encode(pair.sign(&sha).as_ref())).into_bytes();

    let mut world = World::new("download-verified-signed");
    let folder = world.state_dir.join("dl");
    fs::create_dir_all(&folder).unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen_cb = std::sync::Arc::clone(&seen);
    let expected = archive.clone();
    world
        .feed
        .expect_download()
        .times(3)
        .returning(move |host, repo, tag, name, dir| {
            assert_eq!(host, "github.com");
            assert_eq!(repo.as_str(), "acme/pr-watch");
            assert_eq!(tag, "v1.1.0");
            seen_cb.lock().unwrap().push(name.to_string());
            let bytes = match name {
                "PR-Watch-v1.1.0.zip.sha256" => sha.as_slice(),
                "PR-Watch-v1.1.0.zip.sha256.sig" => sig.as_slice(),
                "PR-Watch-v1.1.0.zip" => archive.as_slice(),
                other => panic!("unexpected asset {other}"),
            };
            fs::write(dir.join(name), bytes).unwrap();
            Ok(())
        });

    let got = download_verified(
        &world.feed,
        "github.com",
        "acme/pr-watch",
        "v1.1.0",
        "PR-Watch-v1.1.0.zip",
        "PR-Watch-v1.1.0.zip.sha256",
        &folder,
    )
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));

    assert_eq!(got, expected);
    assert_eq!(
        *seen.lock().unwrap(),
        vec![
            "PR-Watch-v1.1.0.zip.sha256",
            "PR-Watch-v1.1.0.zip.sha256.sig",
            "PR-Watch-v1.1.0.zip",
        ]
    );
}

#[test]
fn download_verified_rejects_missing_or_invalid_checksum_signature() {
    let archive = zipped("v1.1.0");
    let sha = format!("{}  PR-Watch-v1.1.0.zip\n", AppSwap::sha256_hex(&archive)).into_bytes();

    let mut missing_world = World::new("download-verified-missing-sig");
    let missing_dir = missing_world.state_dir.join("dl");
    fs::create_dir_all(&missing_dir).unwrap();
    let sha_missing = sha.clone();
    missing_world
        .feed
        .expect_download()
        .times(2)
        .returning(move |_, _, _, name, dir| match name {
            "PR-Watch-v1.1.0.zip.sha256" => {
                fs::write(dir.join(name), &sha_missing).unwrap();
                Ok(())
            }
            "PR-Watch-v1.1.0.zip.sha256.sig" => Err(prw_core::HostError::Gone("not found".into())),
            other => panic!("unexpected asset {other}"),
        });

    let missing_err = download_verified(
        &missing_world.feed,
        "github.com",
        "acme/pr-watch",
        "v1.1.0",
        "PR-Watch-v1.1.0.zip",
        "PR-Watch-v1.1.0.zip.sha256",
        &missing_dir,
    )
    .expect_err("missing signature must fail");
    assert_eq!(missing_err.step, "download");
    assert!(
        missing_err.why.contains("PR-Watch-v1.1.0.zip.sha256.sig"),
        "{}",
        missing_err.why
    );

    let (wrong_pair, _) = keypair(28);
    let wrong_sig = format!("{}\n", STANDARD.encode(wrong_pair.sign(&sha).as_ref())).into_bytes();
    let mut invalid_world = World::new("download-verified-invalid-sig");
    let invalid_dir = invalid_world.state_dir.join("dl");
    fs::create_dir_all(&invalid_dir).unwrap();
    invalid_world
        .feed
        .expect_download()
        .times(2)
        .returning(move |_, _, _, name, dir| match name {
            "PR-Watch-v1.1.0.zip.sha256" => {
                fs::write(dir.join(name), &sha).unwrap();
                Ok(())
            }
            "PR-Watch-v1.1.0.zip.sha256.sig" => {
                fs::write(dir.join(name), &wrong_sig).unwrap();
                Ok(())
            }
            other => panic!("unexpected asset {other}"),
        });

    let invalid_err = download_verified(
        &invalid_world.feed,
        "github.com",
        "acme/pr-watch",
        "v1.1.0",
        "PR-Watch-v1.1.0.zip",
        "PR-Watch-v1.1.0.zip.sha256",
        &invalid_dir,
    )
    .expect_err("invalid signature must fail");
    assert_eq!(invalid_err.step, "check");
    assert!(
        invalid_err
            .why
            .contains("checksum signature of v1.1.0 failed"),
        "{}",
        invalid_err.why
    );
}

#[test]
fn signed_checksum_for_another_asset_name_is_refused() {
    let (pair, trust) = keypair(29);
    let archive = zipped("v1.1.0");
    let sha = format!("{}  PR-Watch-v1.0.0.zip\n", AppSwap::sha256_hex(&archive)).into_bytes();
    let sig = format!("{}\n", STANDARD.encode(pair.sign(&sha).as_ref())).into_bytes();

    let mut world = World::new("ed25519-wrong-asset");
    let here = world.app("github.com/acme/pr-watch");
    serve_signed(&mut world, archive, sha, sig);
    signed(&mut world);

    let err = AppSwap {
        state_dir: &world.state_dir,
        here: &here,
        feed: &world.feed,
        programs: &world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust,
    }
    .install(&signed_release(release()))
    .err()
    .expect("checksum naming another asset must fail");

    assert_eq!(err.step, "check");
    assert_eq!(version(&here), "v1.0.0");
}

#[test]
fn checksum_line_checks_asset_name_and_format() {
    let (pair, trust) = keypair(30);
    let archive = zipped("v1.1.0");
    let digest = AppSwap::sha256_hex(&archive);

    let star_sha = format!("{digest} *PR-Watch-v1.1.0.zip\n").into_bytes();
    let star_sig = format!("{}\n", STANDARD.encode(pair.sign(&star_sha).as_ref())).into_bytes();
    let mut star_world = World::new("checksum-star-prefix");
    let star_here = star_world.app("github.com/acme/pr-watch");
    serve_signed(&mut star_world, archive.clone(), star_sha, star_sig);
    signed(&mut star_world);
    AppSwap {
        state_dir: &star_world.state_dir,
        here: &star_here,
        feed: &star_world.feed,
        programs: &star_world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: trust.clone(),
    }
    .install(&signed_release(release()))
    .unwrap_or_else(|r| panic!("{}: {}", r.step, r.why));
    assert_eq!(version(&star_here), "v1.1.0");

    let bare_sha = format!("{digest}\n").into_bytes();
    let bare_sig = format!("{}\n", STANDARD.encode(pair.sign(&bare_sha).as_ref())).into_bytes();
    let mut bare_req_world = World::new("checksum-bare-required");
    let bare_req_here = bare_req_world.app("github.com/acme/pr-watch");
    serve_signed(
        &mut bare_req_world,
        archive.clone(),
        bare_sha.clone(),
        bare_sig,
    );
    let err = AppSwap {
        state_dir: &bare_req_world.state_dir,
        here: &bare_req_here,
        feed: &bare_req_world.feed,
        programs: &bare_req_world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust: trust.clone(),
    }
    .install(&signed_release(release()))
    .err()
    .expect("missing asset name must fail under Required");
    assert_eq!(err.step, "check");
    assert_eq!(version(&bare_req_here), "v1.0.0");

    let multi_sha =
        format!("{digest}  PR-Watch-v1.1.0.zip\n{digest}  PR-Watch-v1.0.0.zip\n").into_bytes();
    let multi_sig = format!("{}\n", STANDARD.encode(pair.sign(&multi_sha).as_ref())).into_bytes();
    let mut multi_world = World::new("checksum-multiline");
    let multi_here = multi_world.app("github.com/acme/pr-watch");
    serve_signed(&mut multi_world, archive.clone(), multi_sha, multi_sig);
    let err = AppSwap {
        state_dir: &multi_world.state_dir,
        here: &multi_here,
        feed: &multi_world.feed,
        programs: &multi_world.programs,
        system: System::Mac,
        ops: &REAL_OPS,
        trust,
    }
    .install(&signed_release(release()))
    .err()
    .expect("multi-line checksum must fail");
    assert_eq!(err.step, "check");
    assert_eq!(version(&multi_here), "v1.0.0");

    let mut bare_dis_world = World::new("checksum-bare-disabled");
    let bare_dis_here = bare_dis_world.app("github.com/acme/pr-watch");
    serve_signed(&mut bare_dis_world, archive.clone(), bare_sha, Vec::new());
    signed(&mut bare_dis_world);
    assert!(install(&bare_dis_world, &bare_dis_here).is_ok());
    assert_eq!(version(&bare_dis_here), "v1.1.0");

    let wrong_sha = format!("{digest}  PR-Watch-v1.0.0.zip\n").into_bytes();
    let mut wrong_dis_world = World::new("checksum-wrong-disabled");
    let wrong_dis_here = wrong_dis_world.app("github.com/acme/pr-watch");
    serve_signed(&mut wrong_dis_world, archive, wrong_sha, Vec::new());
    assert_eq!(
        install(&wrong_dis_world, &wrong_dis_here).map(drop),
        Err("check")
    );
    assert_eq!(version(&wrong_dis_here), "v1.0.0");
}
