use prw_bundle::{
    Action, Arch, BuildEnv, BuildRequest, BuildVersion, BundleError, Edition, InfoPlist, LeakCheck,
    Outputs, ReleaseFiles,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "prw-bundle-rules-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.path.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, bytes).unwrap();
        full
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn edition_names_ids_and_features() {
    assert_eq!(Edition::Plain.name(), "PR Watch");
    assert_eq!(Edition::Plain.executable(), "PR Watch");
    assert_eq!(Edition::Plain.prefix(), "PR-Watch");
    assert_eq!(Edition::Plain.bundle_id(), "dev.prwatch.app");
    assert_eq!(
        Edition::Plain.feature_args(false),
        &["--no-default-features"]
    );
    assert_eq!(Edition::Plain.feature_args(true), &[] as &[&str]);
    assert!(Edition::Plain.ships_standalone_tools());

    assert_eq!(Edition::Plus.name(), "PR Watch Plus");
    assert_eq!(Edition::Plus.executable(), "PR Watch Plus");
    assert_eq!(Edition::Plus.prefix(), "PR-Watch-Plus");
    assert_eq!(Edition::Plus.bundle_id(), "dev.prwatch.plus");
    assert_eq!(Edition::Plus.feature_args(false), &[] as &[&str]);
    assert!(Edition::Plus.ships_standalone_tools());

    assert_eq!(Edition::Dev.name(), "PR Watch (Dev)");
    assert_eq!(Edition::Dev.executable(), "PR Watch (Dev)");
    assert_eq!(Edition::Dev.prefix(), "PR-Watch-Dev");
    assert_eq!(Edition::Dev.bundle_id(), "local.pr-watch.dev-edition");
    assert_eq!(Edition::Dev.feature_args(false), &["--features", "dev"]);
    assert!(!Edition::Dev.ships_standalone_tools());
}

#[test]
fn cli_parsing_and_errors() {
    let plain = BuildRequest::parse(Vec::<String>::new()).unwrap();
    assert_eq!(plain.edition, Edition::Plain);
    assert_eq!(plain.action, Action::Build);
    assert!(plain.wants_dmg());
    assert_eq!(
        plain.resolved_archs().unwrap(),
        vec![Arch::Arm64, Arch::X86_64]
    );

    let reviews_only = BuildRequest::parse(["--reviews-only".into()]).unwrap();
    assert_eq!(reviews_only.edition, Edition::Plain);

    let link =
        BuildRequest::parse(["--link".into(), "/Users/a/Desktop/My App.app".into()]).unwrap();
    assert_eq!(link.title(), "My App");
    assert_eq!(link.executable(), "PR Watch");
    assert_eq!(link.bundle_id(), "dev.prwatch.checkout");
    assert!(!link.wants_dmg());

    let unknown = BuildRequest::parse(["--bogus".into()]).unwrap_err();
    assert_eq!(unknown.exit_code(), 2);

    for pair in [
        ["--dev", "--plus"],
        ["--dev", "--reviews-only"],
        ["--plus", "--reviews-only"],
    ] {
        let err = BuildRequest::parse(pair.into_iter().map(String::from)).unwrap_err();
        assert_eq!(err.exit_code(), 2);
    }

    let bad_arch = BuildRequest::parse(["--arch".into(), "mips".into()]).unwrap();
    let arch_err = bad_arch.resolved_archs().unwrap_err();
    assert_eq!(arch_err.to_string(), "no Rust target for mips");
}

#[test]
fn version_on_tag_after_tag_and_without_tag() {
    let on_tag = BuildVersion::from_describe("v2.4.1");
    assert_eq!(on_tag.full, "v2.4.1");
    assert_eq!(on_tag.short, "2.4.1");

    let after_tag = BuildVersion::from_describe("v2.4.1-3-g1a2b3c4");
    assert_eq!(after_tag.full, "v2.4.1+3");
    assert_eq!(after_tag.short, "2.4.1");

    let no_tag = BuildVersion::from_describe("1a2b3c4");
    assert_eq!(no_tag.full, "1a2b3c4");
    assert_eq!(no_tag.short, "0.0.0");

    let repo = TempDir::new("version-git");
    git(repo.path(), &["init", "-q", "-b", "main"]);
    repo.write("a.txt", b"0\n");
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-q", "-m", "init"]);

    let untagged = BuildVersion::resolve(None, repo.path());
    assert_eq!(untagged.short, "0.0.0");
    assert!(!untagged.full.starts_with('v'));

    git(repo.path(), &["tag", "v1.5.0"]);
    let tagged = BuildVersion::resolve(None, repo.path());
    assert_eq!(tagged.full, "v1.5.0");
    assert_eq!(tagged.short, "1.5.0");

    for n in 1..=3 {
        repo.write("a.txt", format!("{n}\n").as_bytes());
        git(repo.path(), &["add", "."]);
        git(repo.path(), &["commit", "-q", "-m", &format!("c{n}")]);
    }
    let ahead = BuildVersion::resolve(None, repo.path());
    assert_eq!(ahead.full, "v1.5.0+3");
    assert_eq!(ahead.short, "1.5.0");
}

#[test]
fn info_plist_for_plain_and_link_with_ampersand() {
    let template = include_str!("../../window/assets/Info.plist.template");
    let repo = PathBuf::from("/work/r&d/pr-watch");
    let home = PathBuf::from("/home/dev");
    let version = BuildVersion::from_raw("v1.9.0+2");

    let plain_req = BuildRequest::parse(Vec::<String>::new()).unwrap();
    let env = BuildEnv {
        home: home.clone(),
        ..BuildEnv::default()
    };
    let plain_plist = InfoPlist::render(template, &plain_req, &version, &repo, &env).unwrap();
    assert!(plain_plist.contains("<key>CFBundleName</key><string>PR Watch</string>"));
    assert!(plain_plist.contains("<key>CFBundleDisplayName</key><string>PR Watch</string>"));
    assert!(plain_plist.contains("<key>CFBundleIdentifier</key><string>dev.prwatch.app</string>"));
    assert!(plain_plist.contains("<key>CFBundleExecutable</key><string>PR Watch</string>"));
    assert!(plain_plist.contains("<key>CFBundleShortVersionString</key><string>1.9.0</string>"));
    assert!(plain_plist.contains("<key>CFBundleVersion</key><string>1.9.0</string>"));
    assert!(!plain_plist.contains("LSEnvironment"));

    let link_req = BuildRequest::parse(["--link".into(), "/Apps/A & B <dev>.app".into()]).unwrap();
    let default_cfg_env = BuildEnv {
        home: home.clone(),
        pr_watch_config: Some(home.join(".pr-watch/config.json")),
        ..BuildEnv::default()
    };
    let link_default =
        InfoPlist::render(template, &link_req, &version, &repo, &default_cfg_env).unwrap();
    assert!(link_default.contains("<key>CFBundleName</key><string>A &amp; B &lt;dev&gt;</string>"));
    assert!(
        link_default.contains("<key>CFBundleIdentifier</key><string>dev.prwatch.checkout</string>")
    );
    assert!(link_default.contains("<key>LSEnvironment</key>"));
    assert!(
        link_default.contains("<key>PRW_RELEASE_DIR</key><string>/work/r&amp;d/pr-watch</string>")
    );
    assert!(!link_default.contains("PR_WATCH_CONFIG"));

    let custom_cfg_env = BuildEnv {
        home,
        pr_watch_config: Some(PathBuf::from("/cfg/a&b/config.json")),
        ..BuildEnv::default()
    };
    let link_custom =
        InfoPlist::render(template, &link_req, &version, &repo, &custom_cfg_env).unwrap();
    assert!(
        link_custom.contains("<key>PR_WATCH_CONFIG</key><string>/cfg/a&amp;b/config.json</string>")
    );
    let ls_pos = link_custom.find("<key>LSEnvironment</key>").unwrap();
    let last_dict = link_custom.rfind("</dict>").unwrap();
    assert!(ls_pos < last_dict);
}

#[test]
fn leak_check_finds_program_and_symbols_skips_links_and_other_users() {
    let work = TempDir::new("leak");
    let checker =
        LeakCheck::with_user_and_home(Some("alice".into()), Some("/sandbox/home/alice".into()));

    work.write(
        "PR Watch.app/Contents/MacOS/PR Watch",
        b"\x00\x01clean binary /Users/bob/project\x00",
    );
    work.write(
        "dSYM-pr-watch/arm64/pr-watch.dSYM/Contents/DWARF/pr-watch",
        b"\x00clean dwarf\x00",
    );

    #[cfg(unix)]
    {
        let outside = work.write("outside-secret.txt", b"secret /Users/alice/code");
        std::os::unix::fs::symlink(&outside, work.path().join("PR Watch.app/Contents/link.txt"))
            .unwrap();
    }

    assert_eq!(checker.scan(work.path(), "PR Watch.app").unwrap(), None);

    work.write(
        "dSYM-pr-watch/arm64/pr-watch.dSYM/Contents/DWARF/pr-watch",
        b"\x00path=/sandbox/home/alice/repo\x00",
    );
    let sym_hit = checker
        .scan(work.path(), "PR Watch.app")
        .unwrap()
        .expect("symbols hit");
    assert_eq!(
        sym_hit.message(),
        "dSYM-pr-watch/arm64/pr-watch.dSYM/Contents/DWARF/pr-watch holds a home folder path"
    );

    work.write(
        "PR Watch.app/Contents/MacOS/PR Watch",
        b"\x00/Users/alice/work/pr-watch\x00",
    );
    let prog_hit = checker
        .scan(work.path(), "PR Watch.app")
        .unwrap()
        .expect("program hit");
    assert_eq!(
        prog_hit.message(),
        "PR Watch.app/Contents/MacOS/PR Watch holds a home folder path"
    );

    let root_home = LeakCheck::with_user_and_home(Some("alice".into()), Some("/".into()));
    assert_eq!(root_home.needles(), vec!["/Users/alice"]);
    let empty_home = LeakCheck::with_user_and_home(Some("alice".into()), Some(String::new()));
    assert_eq!(empty_home.needles(), vec!["/Users/alice"]);
}

#[test]
fn output_names_and_checksum_line() {
    let repo = PathBuf::from("/repo");
    let version = BuildVersion::from_raw("v1.2.0");

    let plain_req = BuildRequest::parse(["--out".into(), "/dist".into()]).unwrap();
    let plain = Outputs::for_request(&plain_req, &version, &repo);
    assert_eq!(plain.app, PathBuf::from("/dist/PR Watch.app"));
    assert_eq!(plain.tools.len(), 2);
    assert_eq!(
        plain.tools[0].binary,
        PathBuf::from("/dist/pr-watch-v1.2.0")
    );
    assert_eq!(
        plain.tools[0].sha256,
        PathBuf::from("/dist/pr-watch-v1.2.0.sha256")
    );
    assert_eq!(
        plain.tools[0].dsym_zip,
        PathBuf::from("/dist/pr-watch-v1.2.0.dSYM.zip")
    );
    assert_eq!(
        plain.tools[1].binary,
        PathBuf::from("/dist/ticket-workflow-v1.2.0")
    );
    assert_eq!(plain.zip, Some(PathBuf::from("/dist/PR-Watch-v1.2.0.zip")));
    assert_eq!(
        plain.zip_sha256,
        Some(PathBuf::from("/dist/PR-Watch-v1.2.0.zip.sha256"))
    );
    assert_eq!(plain.dmg, Some(PathBuf::from("/dist/PR-Watch-v1.2.0.dmg")));
    assert_eq!(
        plain.dmg_sha256,
        Some(PathBuf::from("/dist/PR-Watch-v1.2.0.dmg.sha256"))
    );

    let dev_req = BuildRequest::parse([
        "--dev".into(),
        "--no-dmg".into(),
        "--out".into(),
        "/dist".into(),
    ])
    .unwrap();
    let dev = Outputs::for_request(&dev_req, &version, &repo);
    assert_eq!(dev.app, PathBuf::from("/dist/PR Watch (Dev).app"));
    assert_eq!(dev.tools, Vec::new());
    assert_eq!(
        dev.zip,
        Some(PathBuf::from("/dist/PR-Watch-Dev-v1.2.0.zip"))
    );
    assert_eq!(dev.dmg, None);
    assert_eq!(dev.dmg_sha256, None);

    assert_eq!(
        Outputs::checksum_line("deadbeef", "PR-Watch-v1.2.0.dmg"),
        "deadbeef  PR-Watch-v1.2.0.dmg\n"
    );
}

#[test]
fn release_files_filter_keeps_prw_tests_and_drops_other_tests_and_sh() {
    assert!(ReleaseFiles::is_included("skills-prw/prw-tests/SKILL.md"));
    assert!(ReleaseFiles::is_included("skills-prw/prw-tests/helper.sh"));
    assert!(!ReleaseFiles::is_included("skills-prw/other/tests/foo.md"));
    assert!(!ReleaseFiles::is_included("skills-prw/other/run.sh"));
    assert!(ReleaseFiles::is_included("LICENSE-MIT"));
}

#[test]
fn cli_binary_help_and_not_built_yet() {
    let bin = env!("CARGO_BIN_EXE_prw-bundle");

    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--list"));
    assert!(stdout.contains("--help"));

    let unbuilt = Command::new(bin).arg("--dev").output().unwrap();
    assert_eq!(unbuilt.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&unbuilt.stderr);
    assert!(
        stderr.contains("not built yet: use bin/build-app.sh"),
        "got: {stderr}"
    );

    let unknown = Command::new(bin).arg("--wat").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    let _ = BundleError::Usage(String::new());
}
