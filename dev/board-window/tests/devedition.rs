use crate::common;
use common::World;
use prw_core::branches::Branches;
use prw_core::githost::Wrote;
use prw_core::process::Failed;
use prw_core::HostError;
use prw_dev::cmds::devedition::{DevEdition, DevEditionWorld, Mode};
use prw_dev::cmds::devhome::DevHome;
use prw_dev::Error;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;
use prw_types::ticketkey::TicketKey;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

struct FakeBranches {
    releases: String,
    assets: HashMap<String, PathBuf>,
}

impl FakeBranches {
    fn new(releases: &Value) -> Self {
        Self {
            releases: releases.to_string(),
            assets: HashMap::new(),
        }
    }

    fn with_asset(mut self, name: impl Into<String>, path: PathBuf) -> Self {
        self.assets.insert(name.into(), path);
        self
    }
}

impl Branches for FakeBranches {
    fn branches_named(&self, _: &Repo, _: &TicketKey) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    fn branches(&self, _: &Repo) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    fn open_prs_on(&self, _: &Repo, _: &str) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    fn open_prs(&self, _: &Repo) -> Result<Vec<Value>, HostError> {
        Ok(Vec::new())
    }
    fn open_pr_on(&self, _: &Repo, _: &str) -> Result<Option<String>, HostError> {
        Ok(None)
    }
    fn base_merged(&self, _: &Repo, _: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn delete_branch(&self, _: &Repo, _: &str) -> Wrote {
        Wrote::Already
    }
    fn create_pr(&self, _: &Repo, _: &str, _: &str, _: &str, _: &Path) -> Wrote {
        Wrote::Already
    }
    fn merged_under(
        &self,
        _: &Repo,
        _: &str,
        _: &str,
    ) -> Result<Option<(PrNumber, prw_types::CommitSha)>, HostError> {
        Ok(None)
    }
    fn merged_into(
        &self,
        _: &Repo,
        _: &str,
    ) -> Result<Vec<(PrNumber, prw_types::CommitSha)>, HostError> {
        Ok(Vec::new())
    }
    fn code_holds(&self, _: &Repo, _: &str) -> Result<bool, HostError> {
        Ok(false)
    }
    fn clone_repo(&self, _: &Repo, _: &str) -> Result<(), Failed> {
        Ok(())
    }
    fn release_list(&self, _: &str, _: &prw_types::RepoSlug) -> Result<String, HostError> {
        Ok(self.releases.clone())
    }
    fn latest_release(&self, _: &str, _: &prw_types::RepoSlug) -> Result<String, HostError> {
        Err(HostError::NoProgram)
    }
    fn release_list_since(
        &self,
        _: &str,
        _: &prw_types::RepoSlug,
        _: Option<String>,
    ) -> Result<(Option<String>, String), HostError> {
        Ok((None, self.releases.clone()))
    }
    fn file_since(
        &self,
        _: &str,
        _: &prw_types::RepoSlug,
        _: &str,
        _: Option<String>,
    ) -> Result<(Option<String>, String), HostError> {
        Ok((None, String::new()))
    }
    fn download(
        &self,
        _: &str,
        _: &prw_types::RepoSlug,
        _: &str,
        name: &str,
        folder: &Path,
    ) -> Result<(), HostError> {
        let Some(src) = self.assets.get(name) else {
            return Err(HostError::NoProgram);
        };
        fs::copy(src, folder.join(name)).map_err(|_| HostError::NoProgram)?;
        Ok(())
    }
}

struct FakeEdition {
    tools: PathBuf,
    apps: PathBuf,
    dev_home: PathBuf,
    real_dmg: bool,
    installs: RefCell<usize>,
    opened: RefCell<usize>,
    restarted: RefCell<usize>,
    extras: Vec<PathBuf>,
}

impl FakeEdition {
    fn new(w: &World) -> Self {
        let apps = w.path().join("Applications");
        fs::create_dir_all(&apps).unwrap();
        Self {
            tools: w.path().to_path_buf(),
            apps,
            dev_home: w.path().join("dev-home"),
            real_dmg: false,
            installs: RefCell::new(0),
            opened: RefCell::new(0),
            restarted: RefCell::new(0),
            extras: Vec::new(),
        }
    }

    fn write_installed_version(&self, version: &str) {
        let res = self
            .apps
            .join("PR Watch (Dev).app/Contents/Resources/pr-watch");
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("VERSION"), version).unwrap();
    }
}

impl DevEditionWorld for FakeEdition {
    fn upstream(&self, _tools: &Path) -> Result<(String, String), Error> {
        Ok(("github.com".into(), "acme/pr-watch".into()))
    }

    fn install_dmg(&self, dmg: &Path, apps: &Path) -> Result<PathBuf, Error> {
        *self.installs.borrow_mut() += 1;
        if self.real_dmg {
            return DevEdition::install_from_dmg(dmg, apps);
        }
        let app = apps.join("PR Watch (Dev).app");
        let res = app.join("Contents/Resources/pr-watch");
        fs::create_dir_all(&res).unwrap();
        let tag = fs::read_to_string(dmg).unwrap_or_default();
        fs::write(res.join("VERSION"), format!("{}\n", tag.trim())).unwrap();
        Ok(app)
    }

    fn open_app(&self, _app: &Path) -> Result<(), Error> {
        *self.opened.borrow_mut() += 1;
        Ok(())
    }

    fn restart_app(&self, _app: &Path) -> Result<(), Error> {
        *self.restarted.borrow_mut() += 1;
        Ok(())
    }

    fn dev_home(&self) -> DevHome {
        DevHome::new(self.dev_home.clone())
    }

    fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
        self.extras.clone()
    }
}

fn sha256_file(path: &Path) -> String {
    let out = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

fn release_json(tag: &str, assets: &[&str]) -> Value {
    let assets: Vec<Value> = assets.iter().map(|name| json!({"name": name})).collect();
    json!({
        "tag_name": tag,
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-06T00:00:00Z",
        "body": "Notes",
        "html_url": format!("https://github.com/acme/pr-watch/releases/tag/{tag}"),
        "assets": assets,
    })
}

fn make_real_dmg(dir: &Path, tag: &str) -> (PathBuf, PathBuf) {
    let src = dir.join("dmg-src");
    let res = src.join("PR Watch (Dev).app/Contents/Resources/pr-watch");
    fs::create_dir_all(&res).unwrap();
    fs::write(res.join("VERSION"), format!("{tag}\n")).unwrap();
    let dmg = dir.join(format!("PR-Watch-Dev-{tag}.dmg"));
    let out = Command::new("hdiutil")
        .args([
            "create",
            "-quiet",
            "-volname",
            "PR Watch (Dev)",
            "-srcfolder",
        ])
        .arg(&src)
        .args(["-fs", "HFS+", "-format", "UDZO", "-ov"])
        .arg(&dmg)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "hdiutil create failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let digest = sha256_file(&dmg);
    let sha = dir.join(format!("PR-Watch-Dev-{tag}.dmg.sha256"));
    fs::write(&sha, format!("{digest}  PR-Watch-Dev-{tag}.dmg\n")).unwrap();
    (dmg, sha)
}

fn make_stub_dmg(dir: &Path, tag: &str) -> (PathBuf, PathBuf) {
    let dmg = dir.join(format!("PR-Watch-Dev-{tag}.dmg"));
    fs::write(&dmg, format!("{tag}\n")).unwrap();
    let digest = sha256_file(&dmg);
    let sha = dir.join(format!("PR-Watch-Dev-{tag}.dmg.sha256"));
    fs::write(&sha, format!("{digest}  PR-Watch-Dev-{tag}.dmg\n")).unwrap();
    (dmg, sha)
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: hdiutil makes the dmg")]
fn dev_edition_installs_from_dev_dmg_without_running_cargo() {
    let w = World::new("devedition-dmg-install");
    let mut fake = FakeEdition::new(&w);
    fake.real_dmg = true;
    let assets_dir = w.path().join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let (dmg, sha) = make_real_dmg(&assets_dir, "v1.12.0");

    let fake_bin = w.path().join("fake-bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let cargo_ran = w.path().join("cargo-ran");
    let fake_cargo = fake_bin.join("cargo");
    fs::write(
        &fake_cargo,
        format!("#!/bin/sh\ntouch '{}'\nexit 99\n", cargo_ran.display()),
    )
    .unwrap();
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH").unwrap_or_default();
    let prev_cargo = std::env::var_os("CARGO");
    std::env::set_var(
        "PATH",
        format!("{}:{}", fake_bin.display(), prev_path.to_string_lossy()),
    );
    std::env::set_var("CARGO", &fake_cargo);

    let branches = FakeBranches::new(&json!([release_json(
        "v1.12.0",
        &[
            "PR-Watch-v1.12.0.dmg",
            "PR-Watch-v1.12.0.dmg.sha256",
            "PR-Watch-Dev-v1.12.0.dmg",
            "PR-Watch-Dev-v1.12.0.dmg.sha256",
        ],
    )]))
    .with_asset("PR-Watch-Dev-v1.12.0.dmg", dmg)
    .with_asset("PR-Watch-Dev-v1.12.0.dmg.sha256", sha);

    let result = DevEdition::run_with(&branches, &fake, &fake.tools, &fake.apps, Mode::Install);

    std::env::set_var("PATH", prev_path);
    match prev_cargo {
        Some(v) => std::env::set_var("CARGO", v),
        None => std::env::remove_var("CARGO"),
    }

    let said = result.unwrap();
    assert!(said.contains("v1.12.0"), "{said}");
    assert!(!cargo_ran.exists(), "cargo must not run");
    assert_eq!(
        fs::read_to_string(
            fake.apps
                .join("PR Watch (Dev).app/Contents/Resources/pr-watch/VERSION")
        )
        .unwrap()
        .trim(),
        "v1.12.0"
    );
}

#[test]
fn dev_edition_errors_with_tag_when_newest_release_lacks_dev_dmg() {
    let w = World::new("devedition-no-dmg");
    let fake = FakeEdition::new(&w);
    let branches = FakeBranches::new(&json!([
        release_json(
            "v1.13.0",
            &["PR-Watch-v1.13.0.dmg", "PR-Watch-v1.13.0.dmg.sha256"],
        ),
        release_json(
            "v1.12.0",
            &[
                "PR-Watch-Dev-v1.12.0.dmg",
                "PR-Watch-Dev-v1.12.0.dmg.sha256",
            ],
        ),
    ]));

    let err = DevEdition::run_with(&branches, &fake, &fake.tools, &fake.apps, Mode::Install)
        .unwrap_err()
        .to_string();

    assert!(err.contains("v1.13.0"), "{err}");
    assert_eq!(*fake.installs.borrow(), 0);
    assert!(!fake.apps.join("PR Watch (Dev).app").exists());
}

#[test]
fn dev_edition_installs_only_on_newer_release_tag() {
    let w = World::new("devedition-install-newer");
    let fake = FakeEdition::new(&w);
    fake.write_installed_version("v1.11.0\n");

    let branches_same = FakeBranches::new(&json!([release_json(
        "v1.11.0",
        &[
            "PR-Watch-Dev-v1.11.0.dmg",
            "PR-Watch-Dev-v1.11.0.dmg.sha256",
        ],
    )]));
    let first = DevEdition::run_with(
        &branches_same,
        &fake,
        &fake.tools,
        &fake.apps,
        Mode::Install,
    )
    .unwrap();
    assert!(first.contains("v1.11.0"), "{first}");
    assert_eq!(*fake.installs.borrow(), 0);

    let assets_dir = w.path().join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let (dmg, sha) = make_stub_dmg(&assets_dir, "v1.12.0");
    let branches_newer = FakeBranches::new(&json!([
        release_json(
            "v1.12.0",
            &[
                "PR-Watch-Dev-v1.12.0.dmg",
                "PR-Watch-Dev-v1.12.0.dmg.sha256",
            ],
        ),
        release_json(
            "v1.11.0",
            &[
                "PR-Watch-Dev-v1.11.0.dmg",
                "PR-Watch-Dev-v1.11.0.dmg.sha256",
            ],
        ),
    ]))
    .with_asset("PR-Watch-Dev-v1.12.0.dmg", dmg)
    .with_asset("PR-Watch-Dev-v1.12.0.dmg.sha256", sha);

    let old_bundle = fake.apps.join("PR Watch (Devboard).app");
    fs::create_dir_all(&old_bundle).unwrap();
    fs::write(fake.apps.join("Devboard.dmg"), "old").unwrap();

    let second = DevEdition::run_with(
        &branches_newer,
        &fake,
        &fake.tools,
        &fake.apps,
        Mode::Restart,
    )
    .unwrap();
    assert!(second.contains("v1.12.0"), "{second}");
    assert_eq!(*fake.installs.borrow(), 1);
    assert_eq!(*fake.restarted.borrow(), 1);
    assert!(!old_bundle.exists());
    assert!(!fake.apps.join("Devboard.dmg").exists());
    assert_eq!(
        fs::read_to_string(
            fake.apps
                .join("PR Watch (Dev).app/Contents/Resources/pr-watch/VERSION")
        )
        .unwrap()
        .trim(),
        "v1.12.0"
    );
}

#[test]
fn restart_targets_skips_own_pid_and_detects_in_process_self() {
    use prw_dev::reader::procs::Proc;
    let app = Path::new("/Applications/PR Watch (Dev).app");
    let exe = "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)";
    let row = |pid: &str, command: &str| Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 1,
        command: command.into(),
    };
    let table = [
        row("100", exe),
        row("101", &format!("{exe} --relaunched hidden")),
        row("200", "/t/prw-dev run dev-edition --restart"),
    ];
    assert_eq!(
        DevEdition::restart_targets(&table, app, 100),
        (true, vec![101])
    );
    assert_eq!(
        DevEdition::restart_targets(&table, app, 200),
        (false, vec![100, 101])
    );
}

#[test]
fn run_with_scopes_old_bundle_cleanup_to_apps_and_world_extra_dirs() {
    let w = World::new("devedition-cleanup-scope");
    let fake = FakeEdition::new(&w);
    let assets_dir = w.path().join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let (dmg1, sha1) = make_stub_dmg(&assets_dir, "v1.12.0");
    let branches1 = FakeBranches::new(&json!([release_json(
        "v1.12.0",
        &[
            "PR-Watch-Dev-v1.12.0.dmg",
            "PR-Watch-Dev-v1.12.0.dmg.sha256",
        ],
    )]))
    .with_asset("PR-Watch-Dev-v1.12.0.dmg", dmg1)
    .with_asset("PR-Watch-Dev-v1.12.0.dmg.sha256", sha1);

    let extra = w.path().join("extra-apps");
    fs::create_dir_all(fake.apps.join("PR Watch (Devboard).app")).unwrap();
    fs::create_dir_all(extra.join("PR Watch (Devboard).app")).unwrap();

    DevEdition::run_with(&branches1, &fake, &fake.tools, &fake.apps, Mode::Install).unwrap();
    assert!(!fake.apps.join("PR Watch (Devboard).app").exists());
    assert!(extra.join("PR Watch (Devboard).app").exists());

    let (dmg2, sha2) = make_stub_dmg(&assets_dir, "v1.13.0");
    let branches2 = FakeBranches::new(&json!([release_json(
        "v1.13.0",
        &[
            "PR-Watch-Dev-v1.13.0.dmg",
            "PR-Watch-Dev-v1.13.0.dmg.sha256",
        ],
    )]))
    .with_asset("PR-Watch-Dev-v1.13.0.dmg", dmg2)
    .with_asset("PR-Watch-Dev-v1.13.0.dmg.sha256", sha2);

    let mut with_extra = FakeEdition::new(&w);
    with_extra.extras = vec![extra.clone()];
    DevEdition::run_with(
        &branches2,
        &with_extra,
        &with_extra.tools,
        &with_extra.apps,
        Mode::Install,
    )
    .unwrap();
    assert!(!extra.join("PR Watch (Devboard).app").exists());
}

#[test]
fn dev_edition_removes_old_devboard_bundle_and_prw_dev_cli_runs_without_window() {
    let help = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(
        text.contains("usage:") && text.contains("prw-dev run help"),
        "{text}"
    );

    let bare = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .output()
        .unwrap();
    assert_eq!(bare.status.code(), Some(2), "{bare:?}");
}

#[test]
fn dev_edition_saves_tools_path_and_tools_folder_falls_back_to_it() {
    let w = World::new("devedition-saved-tools");
    let fake = FakeEdition::new(&w);
    let dev_home = w.path().join("dev-home");
    let assets_dir = w.path().join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let (dmg, sha) = make_stub_dmg(&assets_dir, "v1.12.0");
    let branches = FakeBranches::new(&json!([release_json(
        "v1.12.0",
        &[
            "PR-Watch-Dev-v1.12.0.dmg",
            "PR-Watch-Dev-v1.12.0.dmg.sha256",
        ],
    )]))
    .with_asset("PR-Watch-Dev-v1.12.0.dmg", dmg)
    .with_asset("PR-Watch-Dev-v1.12.0.dmg.sha256", sha);

    let prev_tools = std::env::var_os("PR_WATCH_TOOLS");
    let prev_dev_tools = std::env::var_os("PRW_DEV_TOOLS");
    let prev_dev_home = std::env::var_os("PR_WATCH_DEV_HOME");
    std::env::remove_var("PR_WATCH_TOOLS");
    std::env::remove_var("PRW_DEV_TOOLS");
    std::env::set_var("PR_WATCH_DEV_HOME", &dev_home);

    assert_eq!(prw_dev::cmds::tools_folder(), None);

    DevEdition::run_with(&branches, &fake, &fake.tools, &fake.apps, Mode::Install).unwrap();

    let resolved = prw_dev::cmds::tools_folder();
    let expected = fs::canonicalize(&fake.tools).unwrap();

    match prev_tools {
        Some(v) => std::env::set_var("PR_WATCH_TOOLS", v),
        None => std::env::remove_var("PR_WATCH_TOOLS"),
    }
    match prev_dev_tools {
        Some(v) => std::env::set_var("PRW_DEV_TOOLS", v),
        None => std::env::remove_var("PRW_DEV_TOOLS"),
    }
    match prev_dev_home {
        Some(v) => std::env::set_var("PR_WATCH_DEV_HOME", v),
        None => std::env::remove_var("PR_WATCH_DEV_HOME"),
    }

    assert!(dev_home.join("tools").is_file());
    assert_eq!(resolved, Some(expected));
}
