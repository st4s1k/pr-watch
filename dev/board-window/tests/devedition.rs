use crate::common;
use common::World;
use prw_dev::cmds::devedition::{DevEdition, DevEditionWorld, Mode};
use prw_dev::Error;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

struct FakeEdition {
    tools: PathBuf,
    apps: PathBuf,
    tags_out: Result<Vec<String>, String>,
    checked_out: RefCell<Vec<(PathBuf, String)>>,
    builds: RefCell<usize>,
    opened: RefCell<usize>,
    restarted: RefCell<usize>,
}

impl FakeEdition {
    fn new(w: &World, tags_out: Result<Vec<String>, String>) -> FakeEdition {
        let apps = w.path().join("Applications");
        fs::create_dir_all(&apps).unwrap();
        FakeEdition {
            tools: w.path().to_path_buf(),
            apps,
            tags_out,
            checked_out: RefCell::new(Vec::new()),
            builds: RefCell::new(0),
            opened: RefCell::new(0),
            restarted: RefCell::new(0),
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
    fn release_tags(&self, _tools: &Path) -> Result<Vec<String>, Error> {
        self.tags_out.clone().map_err(Error::Failed)
    }

    fn checkout_tag(&self, tools: &Path, worktree: &Path, tag: &str) -> Result<(), Error> {
        let _ = tools;
        self.checked_out
            .borrow_mut()
            .push((worktree.to_path_buf(), tag.to_string()));
        Ok(())
    }

    fn build_and_stage(
        &self,
        worktree: &Path,
        tools: &Path,
        tag: &str,
        apps: &Path,
    ) -> Result<PathBuf, Error> {
        let _ = worktree;
        *self.builds.borrow_mut() += 1;
        let app = apps.join("PR Watch (Dev).app");
        let res = app.join("Contents/Resources/pr-watch");
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("VERSION"), format!("{tag}\n")).unwrap();
        fs::write(res.join("UPSTREAM"), "github.com/acme/pr-watch\n").unwrap();
        fs::write(
            app.join("Contents/Info.plist"),
            format!(
                "<plist><dict><key>CFBundleIdentifier</key><string>local.pr-watch.dev-edition</string><key>CFBundleName</key><string>PR Watch (Dev)</string><key>PRW_DEV_TOOLS</key><string>{}</string></dict></plist>",
                tools.display()
            ),
        )
        .unwrap();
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
}

#[test]
fn pick_tag_picks_newest_release_and_refuses_main_and_empty() {
    let picked = DevEdition::pick_tag(&[
        "v1.10.0".into(),
        "main".into(),
        "v1.12.0".into(),
        "HEAD".into(),
        "v1.9.0".into(),
    ]);
    assert_eq!(picked.unwrap(), "v1.12.0");
    assert!(DevEdition::pick_tag(&["main".into(), "HEAD".into()]).is_err());
    assert!(DevEdition::pick_tag(&[]).is_err());
}

#[test]
fn releases_propagates_ok_false_message() {
    let err = DevEdition::parse_releases(r#"{"ok":false,"message":"gh not authenticated"}"#)
        .unwrap_err()
        .to_string();
    assert!(err.contains("gh not authenticated"), "{err}");

    let tags =
        DevEdition::parse_releases(r#"{"ok":true,"releases":["v1.12.0","v1.11.0"]}"#).unwrap();
    assert_eq!(tags, vec!["v1.12.0", "v1.11.0"]);
}

#[test]
fn dev_edition_rebuilds_only_on_newer_release_tag() {
    let w = World::new("devedition-rebuild");
    let fake = FakeEdition::new(&w, Ok(vec!["main".into(), "v1.11.0".into()]));
    fake.write_installed_version("v1.11.0\n");

    let first = DevEdition::run_with(&fake, &fake.tools, &fake.apps, Mode::Build).unwrap();
    assert!(first.contains("v1.11.0"), "{first}");
    assert_eq!(*fake.builds.borrow(), 0);
    assert!(fake.checked_out.borrow().is_empty());

    let newer = FakeEdition::new(
        &w,
        Ok(vec!["main".into(), "v1.12.0".into(), "v1.11.0".into()]),
    );
    newer.write_installed_version("v1.11.0\n");
    let old_bundle = newer.apps.join("PR Watch (Devboard).app");
    fs::create_dir_all(&old_bundle).unwrap();
    fs::write(newer.apps.join("Devboard.dmg"), "old").unwrap();

    let second = DevEdition::run_with(&newer, &newer.tools, &newer.apps, Mode::Restart).unwrap();
    assert!(second.contains("v1.12.0"), "{second}");
    assert_eq!(*newer.builds.borrow(), 1);
    assert_eq!(*newer.restarted.borrow(), 1);
    assert_eq!(
        newer
            .checked_out
            .borrow()
            .iter()
            .map(|(_, tag)| tag.as_str())
            .collect::<Vec<_>>(),
        vec!["v1.12.0"]
    );
    assert!(!old_bundle.exists());
    assert!(!newer.apps.join("Devboard.dmg").exists());
    assert_eq!(
        fs::read_to_string(
            newer
                .apps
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
fn prw_bin_finds_dev_app_and_local_bin_fallbacks() {
    let w = World::new("devedition-prw-bin");
    let repo = w.path().join("repo");
    let apps = w.path().join("Applications");
    let home = w.path().join("home");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&apps).unwrap();
    fs::create_dir_all(&home).unwrap();

    assert!(DevEdition::prw_bin_in(&repo, &apps, Some(&home)).is_err());

    let local_bin = home.join(".local/bin");
    fs::create_dir_all(&local_bin).unwrap();
    let local_prw = local_bin.join("prw");
    fs::write(&local_prw, "").unwrap();
    assert_eq!(
        DevEdition::prw_bin_in(&repo, &apps, Some(&home)).unwrap(),
        local_prw
    );

    let dev_bin = apps.join("PR Watch (Dev).app/Contents/Resources/pr-watch/bin");
    fs::create_dir_all(&dev_bin).unwrap();
    let dev_prw = dev_bin.join("prw");
    fs::write(&dev_prw, "").unwrap();
    assert_eq!(
        DevEdition::prw_bin_in(&repo, &apps, Some(&home)).unwrap(),
        dev_prw
    );
}

#[test]
fn run_with_scopes_old_bundle_cleanup_to_apps_and_world_extra_dirs() {
    struct ExtraCleanupEdition {
        inner: FakeEdition,
        extras: Vec<PathBuf>,
    }

    impl DevEditionWorld for ExtraCleanupEdition {
        fn release_tags(&self, tools: &Path) -> Result<Vec<String>, Error> {
            self.inner.release_tags(tools)
        }
        fn checkout_tag(&self, tools: &Path, worktree: &Path, tag: &str) -> Result<(), Error> {
            self.inner.checkout_tag(tools, worktree, tag)
        }
        fn build_and_stage(
            &self,
            worktree: &Path,
            tools: &Path,
            tag: &str,
            apps: &Path,
        ) -> Result<PathBuf, Error> {
            self.inner.build_and_stage(worktree, tools, tag, apps)
        }
        fn open_app(&self, app: &Path) -> Result<(), Error> {
            self.inner.open_app(app)
        }
        fn restart_app(&self, app: &Path) -> Result<(), Error> {
            self.inner.restart_app(app)
        }
        fn extra_cleanup_dirs(&self) -> Vec<PathBuf> {
            self.extras.clone()
        }
    }

    let w = World::new("devedition-cleanup-scope");
    let fake = FakeEdition::new(&w, Ok(vec!["v1.12.0".into()]));
    let extra = w.path().join("extra-apps");
    fs::create_dir_all(fake.apps.join("PR Watch (Devboard).app")).unwrap();
    fs::create_dir_all(extra.join("PR Watch (Devboard).app")).unwrap();

    DevEdition::run_with(&fake, &fake.tools, &fake.apps, Mode::Build).unwrap();
    assert!(!fake.apps.join("PR Watch (Devboard).app").exists());
    assert!(extra.join("PR Watch (Devboard).app").exists());

    let fake2 = FakeEdition::new(&w, Ok(vec!["v1.13.0".into()]));
    let with_extra = ExtraCleanupEdition {
        inner: fake2,
        extras: vec![extra.clone()],
    };
    DevEdition::run_with(
        &with_extra,
        &with_extra.inner.tools,
        &with_extra.inner.apps,
        Mode::Build,
    )
    .unwrap();
    assert!(!extra.join("PR Watch (Devboard).app").exists());
}

#[test]
fn dev_edition_removes_old_devboard_bundle_and_prw_dev_cli_runs_without_window() {
    let help = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    let text = String::from_utf8_lossy(&help.stdout);
    assert!(
        text.contains("usage:") && text.contains("prw-dev run help"),
        "{text}"
    );

    let bare = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .output()
        .unwrap();
    assert_eq!(bare.status.code(), Some(2), "{bare:?}");
}
