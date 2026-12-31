use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_bundle::{
    Action, Arch, BuildEnv, BuildRequest, BuildVersion, BundleError, BundleTools, Bundler,
    CargoCall, CargoPlan, ChecksumSigner, Edition, InfoPlist, LeakCheck, Outputs, RealTools,
    ReleaseFiles, System, Upstream, SIGN_KEY_ENV,
};
use ring::signature::{self, UnparsedPublicKey};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn parse_mac(args: impl IntoIterator<Item = String>) -> Result<BuildRequest, BundleError> {
    BuildRequest::parse_for(args, System::Mac)
}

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
}

#[test]
fn cli_parsing_and_errors() {
    let plain = parse_mac(Vec::<String>::new()).unwrap();
    assert_eq!(plain.edition, Edition::Plain);
    assert_eq!(plain.action, Action::Build);
    assert!(plain.wants_dmg());
    assert_eq!(
        plain.resolved_archs().unwrap(),
        vec![Arch::Arm64, Arch::X86_64]
    );

    let reviews_only = parse_mac(["--reviews-only".into()]).unwrap();
    assert_eq!(reviews_only.edition, Edition::Plain);

    let link = parse_mac(["--link".into(), "/Users/a/Desktop/My App.app".into()]).unwrap();
    assert_eq!(link.title(), "My App");
    assert_eq!(link.executable(), "PR Watch");
    assert_eq!(link.bundle_id(), "dev.prwatch.checkout");
    assert!(!link.wants_dmg());

    let unknown = parse_mac(["--bogus".into()]).unwrap_err();
    assert_eq!(unknown.exit_code(), 2);

    let err = parse_mac(["--plus".into(), "--reviews-only".into()]).unwrap_err();
    assert_eq!(err.exit_code(), 2);

    let bad_arch = parse_mac(["--arch".into(), "mips".into()]).unwrap();
    let arch_err = bad_arch.resolved_archs().unwrap_err();
    assert_eq!(arch_err.to_string(), "no Rust target for mips");

    for system in [System::Linux, System::Windows] {
        let req = BuildRequest::parse_for(Vec::<String>::new(), system).unwrap();
        assert_eq!(req.resolved_archs().unwrap(), vec![Arch::X86_64]);
        assert!(!req.wants_dmg());

        let two_archs =
            BuildRequest::parse_for(["--arch".into(), "arm64 x86_64".into()], system).unwrap();
        assert_eq!(two_archs.resolved_archs().unwrap_err().exit_code(), 2);

        let link_err =
            BuildRequest::parse_for(["--link".into(), "/tmp/App.app".into()], system).unwrap_err();
        assert_eq!(link_err.exit_code(), 2);
    }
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

    let plain_req = parse_mac(Vec::<String>::new()).unwrap();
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

    let link_req = parse_mac(["--link".into(), "/Apps/A & B <dev>.app".into()]).unwrap();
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

    let plain_req = parse_mac(["--out".into(), "/dist".into()]).unwrap();
    let plain = Outputs::for_request(&plain_req, &version, &repo);
    assert_eq!(plain.app, Some(PathBuf::from("/dist/PR Watch.app")));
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
        Some(PathBuf::from("/dist/pr-watch-v1.2.0.dSYM.zip"))
    );
    assert_eq!(
        plain.tools[1].binary,
        PathBuf::from("/dist/ticket-workflow-v1.2.0")
    );
    assert_eq!(
        plain.archive,
        Some(PathBuf::from("/dist/PR-Watch-v1.2.0.zip"))
    );
    assert_eq!(
        plain.archive_sha256,
        Some(PathBuf::from("/dist/PR-Watch-v1.2.0.zip.sha256"))
    );
    assert_eq!(plain.dmg, Some(PathBuf::from("/dist/PR-Watch-v1.2.0.dmg")));
    assert_eq!(
        plain.dmg_sha256,
        Some(PathBuf::from("/dist/PR-Watch-v1.2.0.dmg.sha256"))
    );

    let plus_req = parse_mac([
        "--plus".into(),
        "--no-dmg".into(),
        "--out".into(),
        "/dist".into(),
    ])
    .unwrap();
    let plus = Outputs::for_request(&plus_req, &version, &repo);
    assert_eq!(plus.app, Some(PathBuf::from("/dist/PR Watch Plus.app")));
    assert_eq!(plus.tools.len(), 2);
    assert_eq!(
        plus.archive,
        Some(PathBuf::from("/dist/PR-Watch-Plus-v1.2.0.zip"))
    );
    assert_eq!(plus.dmg, None);
    assert_eq!(plus.dmg_sha256, None);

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
fn cli_binary_help_and_unknown_flag() {
    let bin = env!("CARGO_BIN_EXE_prw-bundle");

    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("--list"));
    assert!(stdout.contains("--help"));

    let unknown = Command::new(bin).arg("--wat").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    let _ = BundleError::Usage(String::new());
}

#[test]
fn cargo_plan_remaps_and_edition_feature_flags() {
    let repo = PathBuf::from("/work/pr-watch");
    let env = BuildEnv {
        home: PathBuf::from("/Users/alice"),
        cargo_home: Some(PathBuf::from("/opt/cargo")),
        rustup_home: Some(PathBuf::from("/opt/rustup")),
        cargo_target_dir: Some(PathBuf::from("/tmp/target")),
        rustflags: Some("-D warnings".into()),
        cflags: Some("-O2".into()),
        cxxflags: Some("-std=c++17".into()),
        cargo_encoded_rustflags: Some("-C\x1fdebuginfo=1".into()),
        pr_watch_config: None,
        pr_watch_upstream: None,
    };

    for (args, expected_flag, forbidden_flag) in [
        (vec![], Some("--no-default-features"), Some("--features")),
        (
            vec!["--reviews-only".into()],
            Some("--no-default-features"),
            Some("--features"),
        ),
        (vec!["--plus".into()], None, Some("--no-default-features")),
        (
            vec!["--link".into(), "/Apps/PR Watch.app".into()],
            None,
            Some("--no-default-features"),
        ),
    ] {
        let req = parse_mac(args.clone()).unwrap();
        let plan = CargoPlan::for_request(&req, &repo, &env, "v1.2.3").unwrap();
        let expected_calls = if req.link.is_some() { 1 } else { 2 };
        assert_eq!(plan.calls.len(), expected_calls);
        for call in &plan.calls {
            assert_eq!(
                call.rustflags,
                "-D warnings --remap-path-prefix=/work/pr-watch=/pr-watch --remap-path-prefix=/opt/cargo=/cargo --remap-path-prefix=/opt/rustup=/rustup"
            );
            assert_eq!(
                call.cflags,
                "-O2 -ffile-prefix-map=/work/pr-watch=/pr-watch -ffile-prefix-map=/opt/cargo=/cargo"
            );
            assert_eq!(
                call.cxxflags,
                "-std=c++17 -ffile-prefix-map=/work/pr-watch=/pr-watch -ffile-prefix-map=/opt/cargo=/cargo"
            );
            assert_eq!(
                call.cargo_encoded_rustflags.as_deref(),
                Some(
                    "-C\x1fdebuginfo=1\x1f--remap-path-prefix=/work/pr-watch=/pr-watch\x1f--remap-path-prefix=/opt/cargo=/cargo\x1f--remap-path-prefix=/opt/rustup=/rustup"
                )
            );
            assert_eq!(call.prw_built_for, "v1.2.3");
            assert_eq!(call.cargo_target_dir, PathBuf::from("/tmp/target"));
            if let Some(flag) = expected_flag {
                assert!(
                    call.args.iter().any(|a| a == flag),
                    "{args:?} missing {flag}: {:?}",
                    call.args
                );
            }
            if let Some(flag) = forbidden_flag {
                assert!(
                    !call.args.iter().any(|a| a == flag),
                    "{args:?} unexpectedly has {flag}: {:?}",
                    call.args
                );
            }
        }
    }
}

#[test]
fn upstream_parses_ssh_https_and_rejects_local_paths() {
    assert_eq!(
        Upstream::parse_remote("git@github.com:st4s1k/pr-watch.git"),
        Some("github.com/st4s1k/pr-watch".into())
    );
    assert_eq!(
        Upstream::parse_remote("ssh://git@github.com/st4s1k/pr-watch.git"),
        Some("github.com/st4s1k/pr-watch".into())
    );
    assert_eq!(
        Upstream::parse_remote("https://github.com/st4s1k/pr-watch.git"),
        Some("github.com/st4s1k/pr-watch".into())
    );
    assert_eq!(
        Upstream::parse_remote("https://github.com/st4s1k/pr-watch"),
        Some("github.com/st4s1k/pr-watch".into())
    );
    assert_eq!(Upstream::parse_remote("/local/repo"), None);
    assert_eq!(Upstream::parse_remote("file:///local/repo"), None);
    assert_eq!(Upstream::parse_remote(""), None);
}

fn copy_tree(src: &Path, dst: &Path) {
    if src.is_dir() {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            copy_tree(&entry.path(), &dst.join(entry.file_name()));
        }
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::copy(src, dst).unwrap();
    }
}

struct MockTools {
    temp_dir: Option<PathBuf>,
    linted_plists: Vec<PathBuf>,
    cargo_calls: Vec<CargoCall>,
    events: Vec<String>,
    said: Vec<String>,
    release_files: Vec<String>,
    origin_url: Option<String>,
    leak_check: LeakCheck,
    fail_verify_dmg: bool,
    leak_into_binary: Option<String>,
    strip_debug_removes: Option<String>,
    create_dsym: bool,
}

impl Default for MockTools {
    fn default() -> Self {
        Self {
            temp_dir: None,
            linted_plists: Vec::new(),
            cargo_calls: Vec::new(),
            events: Vec::new(),
            said: Vec::new(),
            release_files: vec![
                "CHANGELOG.md".into(),
                "skills-prw/prw-tests/SKILL.md".into(),
            ],
            origin_url: Some("git@github.com:example/pr-watch.git".into()),
            leak_check: LeakCheck::with_user_and_home(
                Some("alice".into()),
                Some("/Users/alice".into()),
            ),
            fail_verify_dmg: false,
            leak_into_binary: None,
            strip_debug_removes: None,
            create_dsym: true,
        }
    }
}

impl BundleTools for MockTools {
    fn temp_dir(&self) -> PathBuf {
        self.temp_dir.clone().unwrap_or_else(std::env::temp_dir)
    }

    fn find_cargo(&self, _env: &BuildEnv) -> Result<PathBuf, BundleError> {
        Ok(PathBuf::from("/fake/cargo"))
    }

    fn run_cargo(&mut self, _cargo: &Path, call: &CargoCall) -> Result<(), BundleError> {
        self.cargo_calls.push(call.clone());
        self.events.push(format!("cargo:{}", call.arch.name()));
        let rel = call.cargo_target_dir.join(call.triple()).join("release");
        fs::create_dir_all(&rel).unwrap();
        let ext = if call.system == System::Windows {
            ".exe"
        } else {
            ""
        };
        for name in [
            "pr-watch-app",
            "pr-watch",
            "ticket-workflow",
            "pr-watch-session",
        ] {
            let mut body = format!("bin:{name}:{}", call.arch.name());
            if name == "ticket-workflow" {
                if let Some(leak) = &self.leak_into_binary {
                    body.push_str(leak);
                }
            }
            fs::write(rel.join(format!("{name}{ext}")), body.as_bytes()).unwrap();
            if call.system == System::Mac
                && self.create_dsym
                && (name == "pr-watch" || name == "ticket-workflow")
            {
                let dwarf = rel.join(format!("{name}.dSYM/Contents/Resources/DWARF"));
                fs::create_dir_all(&dwarf).unwrap();
                fs::write(dwarf.join(name), b"clean-dwarf").unwrap();
                let reloc = rel.join(format!(
                    "{name}.dSYM/Contents/Resources/Relocations/aarch64"
                ));
                fs::create_dir_all(&reloc).unwrap();
                fs::write(reloc.join(format!("{name}.yml")), b"/Users/alice/target").unwrap();
            }
        }
        Ok(())
    }

    fn ensure_macos(&self) -> Result<(), BundleError> {
        Ok(())
    }

    fn resolve_version(&self, explicit: Option<&str>, _repo_dir: &Path) -> BuildVersion {
        BuildVersion::from_raw(explicit.unwrap_or("v2.0.0"))
    }

    fn built_for(&self, _repo_dir: &Path, linked: bool) -> String {
        if linked {
            "v2.0.0".into()
        } else {
            String::new()
        }
    }

    fn release_files(&self, repo_dir: &Path) -> Result<ReleaseFiles, BundleError> {
        Ok(ReleaseFiles::filter(repo_dir, self.release_files.clone()))
    }

    fn origin_url(&self, _repo_dir: &Path) -> Option<String> {
        self.origin_url.clone()
    }

    fn leak_check(&self) -> LeakCheck {
        self.leak_check.clone()
    }

    fn lipo(&mut self, inputs: &[PathBuf], output: &Path) -> Result<(), BundleError> {
        self.events.push(format!(
            "lipo:{}",
            output.file_name().unwrap().to_string_lossy()
        ));
        let mut combined = Vec::new();
        for input in inputs {
            combined.extend_from_slice(&fs::read(input).unwrap());
        }
        fs::write(output, combined).unwrap();
        Ok(())
    }

    fn strip_debug(&mut self, path: &Path) -> Result<(), BundleError> {
        self.events.push(format!(
            "strip_debug:{}",
            path.file_name().unwrap().to_string_lossy()
        ));
        if let Some(pattern) = &self.strip_debug_removes {
            let text = String::from_utf8_lossy(&fs::read(path).unwrap()).replace(pattern, "");
            fs::write(path, text.as_bytes()).unwrap();
        }
        Ok(())
    }

    fn ditto(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError> {
        self.events.push(format!(
            "ditto:{}",
            dst.file_name().unwrap().to_string_lossy()
        ));
        copy_tree(src, dst);
        Ok(())
    }

    fn ditto_zip(&mut self, src: &Path, dst: &Path, keep_parent: bool) -> Result<(), BundleError> {
        self.events.push(format!(
            "ditto_zip:{}:{keep_parent}",
            dst.file_name().unwrap().to_string_lossy()
        ));
        let tag = format!("zip:{}:{keep_parent}", src.display());
        fs::write(dst, tag.as_bytes()).unwrap();
        Ok(())
    }

    fn plutil_lint(&mut self, plist: &Path) -> Result<(), BundleError> {
        self.linted_plists.push(plist.to_path_buf());
        self.events.push("plutil_lint".into());
        Ok(())
    }

    fn draw_icon(&mut self, _app_bin: &Path, icns: &Path) -> Result<(), BundleError> {
        self.events.push("draw_icon".into());
        fs::write(icns, b"icns").unwrap();
        Ok(())
    }

    fn codesign_adhoc(&mut self, targets: &[PathBuf]) -> Result<(), BundleError> {
        self.events.push(format!("codesign:{}", targets.len()));
        Ok(())
    }

    fn codesign_verify(&mut self, _app: &Path) -> Result<(), BundleError> {
        self.events.push("codesign_verify".into());
        Ok(())
    }

    fn hdiutil_create(
        &mut self,
        volname: &str,
        _src_folder: &Path,
        dmg: &Path,
    ) -> Result<(), BundleError> {
        self.events.push(format!("hdiutil_create:{volname}"));
        fs::write(dmg, format!("dmg:{volname}").as_bytes()).unwrap();
        Ok(())
    }

    fn hdiutil_verify(&mut self, _dmg: &Path) -> Result<(), BundleError> {
        self.events.push("hdiutil_verify".into());
        if self.fail_verify_dmg {
            Err(BundleError::Failed("corrupt".into()))
        } else {
            Ok(())
        }
    }

    fn symlink(&mut self, target: &Path, link: &Path) -> Result<(), BundleError> {
        self.events.push(format!(
            "symlink:{}->{}",
            link.file_name().unwrap().to_string_lossy(),
            target.display()
        ));
        Ok(())
    }

    fn set_executable(&mut self, path: &Path) -> Result<(), BundleError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
                .map_err(|err| BundleError::Failed(format!("chmod {}: {err}", path.display())))?;
        }
        #[cfg(not(unix))]
        let _ = path;
        Ok(())
    }

    fn say(&mut self, message: &str) {
        self.said.push(message.to_string());
    }
}

fn setup_fake_repo(tag: &str) -> (TempDir, BuildEnv) {
    let dir = TempDir::new(tag);
    dir.write(
        "crates/window/assets/Info.plist.template",
        include_bytes!("../../window/assets/Info.plist.template"),
    );
    dir.write("CHANGELOG.md", b"# Changelog\n");
    dir.write("skills-prw/prw-tests/SKILL.md", b"# Tests\n");
    let env = BuildEnv {
        home: PathBuf::from("/Users/alice"),
        cargo_target_dir: Some(dir.path().join("target")),
        ..BuildEnv::default()
    };
    (dir, env)
}

#[test]
fn bundler_compile_only_stops_after_cargo_calls() {
    let (repo, env) = setup_fake_repo("compile");
    let req = parse_mac([
        "--compile".into(),
        "--plus".into(),
        "--arch".into(),
        "arm64 x86_64".into(),
    ])
    .unwrap();
    let mut bundler = Bundler::new(MockTools::default());
    let sha = bundler.run(&req, repo.path(), &env).unwrap();
    assert_eq!(sha, None);
    let tools = bundler.into_tools();
    assert_eq!(tools.events, vec!["cargo:arm64", "cargo:x86_64"]);
    assert!(!repo.path().join("dist").exists());
}

#[test]
fn bundler_plain_full_build_packs_app_tools_symbols_zip_and_dmg() {
    let (repo, env) = setup_fake_repo("plain-full");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--version".into(),
        "v1.2.3".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mut bundler = Bundler::new(MockTools::default());
    let sha = bundler
        .run(&req, repo.path(), &env)
        .unwrap()
        .expect("dmg sha");
    assert_eq!(sha.len(), 64);
    let tools = bundler.into_tools();

    assert!(tools.events.contains(&"lipo:pr-watch-app".to_string()));
    assert!(tools.events.contains(&"plutil_lint".to_string()));
    assert!(tools.events.contains(&"draw_icon".to_string()));
    assert!(tools
        .events
        .contains(&"symlink:prw->ticket-workflow".to_string()));
    assert!(tools.events.contains(&"codesign:3".to_string()));
    assert!(tools.events.contains(&"codesign:1".to_string()));
    assert!(tools.events.contains(&"codesign_verify".to_string()));
    assert!(tools
        .events
        .contains(&"hdiutil_create:PR Watch".to_string()));
    assert!(tools.events.contains(&"hdiutil_verify".to_string()));

    assert!(out.join("PR Watch.app/Contents/Info.plist").is_file());
    assert_eq!(
        fs::read_to_string(out.join("PR Watch.app/Contents/Resources/pr-watch/VERSION")).unwrap(),
        "v1.2.3\n"
    );
    assert_eq!(
        fs::read_to_string(out.join("PR Watch.app/Contents/Resources/pr-watch/UPSTREAM")).unwrap(),
        "github.com/example/pr-watch\n"
    );
    assert!(out.join("pr-watch-v1.2.3").is_file());
    assert!(out.join("pr-watch-v1.2.3.sha256").is_file());
    assert!(out.join("pr-watch-v1.2.3.dSYM.zip").is_file());
    assert!(out.join("ticket-workflow-v1.2.3").is_file());
    assert!(out.join("ticket-workflow-v1.2.3.dSYM.zip").is_file());
    assert!(out.join("PR-Watch-v1.2.3.zip").is_file());
    assert!(out.join("PR-Watch-v1.2.3.zip.sha256").is_file());
    assert!(out.join("PR-Watch-v1.2.3.dmg").is_file());
    let dmg_sha_file = fs::read_to_string(out.join("PR-Watch-v1.2.3.dmg.sha256")).unwrap();
    assert_eq!(dmg_sha_file, format!("{sha}  PR-Watch-v1.2.3.dmg\n"));
}

#[test]
fn bundler_plus_single_arch_no_dmg_skips_lipo_and_dmg() {
    let (repo, env) = setup_fake_repo("plus-no-dmg");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--plus".into(),
        "--arch".into(),
        "arm64".into(),
        "--no-dmg".into(),
        "--version".into(),
        "v3.0.0".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mut bundler = Bundler::new(MockTools::default());
    let sha = bundler.run(&req, repo.path(), &env).unwrap();
    assert_eq!(sha, None);
    let tools = bundler.into_tools();
    assert!(!tools.events.iter().any(|e| e.starts_with("lipo:")));
    assert!(out.join("PR Watch Plus.app").is_dir());
    assert!(out.join("PR-Watch-Plus-v3.0.0.zip").is_file());
    assert!(out.join("pr-watch-v3.0.0").is_file());
    assert!(!out.join("PR-Watch-Plus-v3.0.0.dmg").exists());
}

#[test]
fn bundler_leak_check_aborts_before_codesign_and_output() {
    let (repo, env) = setup_fake_repo("leak-abort");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--arch".into(),
        "arm64".into(),
        "--no-dmg".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mock = MockTools {
        leak_into_binary: Some("/Users/alice/secret".into()),
        ..MockTools::default()
    };
    let mut bundler = Bundler::new(mock);
    let err = bundler.run(&req, repo.path(), &env).unwrap_err();
    assert_eq!(err.exit_code(), 1);
    assert!(
        err.to_string().contains("holds a home folder path"),
        "{err}"
    );
    let tools = bundler.into_tools();
    assert!(!tools.events.iter().any(|e| e.starts_with("codesign")));
    assert!(!out.exists());
}

#[test]
fn bundler_hdiutil_verify_failure_removes_dmg() {
    let (repo, env) = setup_fake_repo("dmg-verify-fail");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--arch".into(),
        "arm64".into(),
        "--version".into(),
        "v1.0.0".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mock = MockTools {
        fail_verify_dmg: true,
        ..MockTools::default()
    };
    let mut bundler = Bundler::new(mock);
    let err = bundler.run(&req, repo.path(), &env).unwrap_err();
    assert_eq!(
        err.to_string(),
        "the DMG is broken (hdiutil verify, the lines above): no app could open it"
    );
    assert!(!out.join("PR-Watch-v1.0.0.dmg").exists());
    assert!(!out.join("PR-Watch-v1.0.0.dmg.sha256").exists());
}

#[test]
fn bundler_link_swaps_app_and_installs_repo_bins() {
    let (repo, env) = setup_fake_repo("link-swap");
    let apps = repo.path().join("Apps");
    let link = apps.join("Checkout App.app");
    fs::create_dir_all(&link).unwrap();
    fs::write(link.join("stale.txt"), b"old").unwrap();

    let req = parse_mac(["--link".into(), link.display().to_string()]).unwrap();
    let mut bundler = Bundler::new(MockTools::default());
    let sha = bundler.run(&req, repo.path(), &env).unwrap();
    assert_eq!(sha, None);

    assert!(repo.path().join("bin/pr-watch").is_file());
    assert!(repo.path().join("bin/ticket-workflow").is_file());
    assert!(repo.path().join("bin/pr-watch-session").is_file());
    assert!(link.join("Contents/Info.plist").is_file());
    assert!(!link.join("stale.txt").exists());
    assert!(!apps.join(".Checkout App.old.app").exists());
    assert!(!apps.join(".Checkout App.new.app").exists());
    let tools = bundler.into_tools();
    assert!(tools
        .said
        .iter()
        .any(|line| line == &format!("app: {}", link.display())));
}

#[test]
fn bundler_stages_work_dir_in_tools_temp_dir() {
    assert_eq!(RealTools.temp_dir(), std::env::temp_dir());

    let (repo, env) = setup_fake_repo("custom-temp");
    let custom_temp = repo.path().join("custom-temp-root");
    fs::create_dir_all(&custom_temp).unwrap();
    let out = repo.path().join("out");
    let req = parse_mac([
        "--plus".into(),
        "--arch".into(),
        "arm64".into(),
        "--no-dmg".into(),
        "--version".into(),
        "v3.0.0".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mock = MockTools {
        temp_dir: Some(custom_temp.clone()),
        ..MockTools::default()
    };
    let mut bundler = Bundler::new(mock);
    assert_eq!(bundler.run(&req, repo.path(), &env).unwrap(), None);
    let tools = bundler.into_tools();
    assert_eq!(tools.linted_plists.len(), 1);
    assert!(
        tools.linted_plists[0].starts_with(&custom_temp),
        "work dir staged outside tools.temp_dir(): {}",
        tools.linted_plists[0].display()
    );
    assert!(
        fs::read_dir(&custom_temp).unwrap().next().is_none(),
        "staging folder left behind in {}",
        custom_temp.display()
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_smoke_builds_synthetic_repo_with_real_tools() {
    use std::os::unix::fs::PermissionsExt as _;

    let repo = TempDir::new("macos-smoke");
    git(repo.path(), &["init", "-q", "-b", "main"]);
    repo.write(
        "crates/window/assets/Info.plist.template",
        include_bytes!("../../window/assets/Info.plist.template"),
    );
    repo.write("CHANGELOG.md", b"# Changelog\n");
    repo.write("LICENSE-MIT", b"MIT\n");
    repo.write("LICENSE-APACHE", b"Apache\n");
    repo.write("config.example.json", b"{}\n");
    repo.write("skills-prw/prw-tests/SKILL.md", b"# Tests\n");
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-q", "-m", "init"]);

    let src = repo.write("stub.rs", b"fn main() {}");
    let stub_bin = repo.path().join("stub-bin");
    let compiled = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
        .arg(&src)
        .args(["-C", "strip=symbols"])
        .arg("-o")
        .arg(&stub_bin)
        .status()
        .unwrap();
    assert!(compiled.success());

    let fake_cargo = repo.path().join("fake-cargo");
    fs::write(
        &fake_cargo,
        r#"#!/bin/bash
set -euo pipefail
while [ $# -gt 0 ]; do [ "$1" = --target ] && triple=$2; shift; done
release="$CARGO_TARGET_DIR/$triple/release"
mkdir -p "$release"
for name in pr-watch-app pr-watch ticket-workflow pr-watch-session; do
  cp "$STUB_BIN" "$release/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/DWARF"
  echo "clean symbols" > "$release/$name.dSYM/Contents/Resources/DWARF/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/Relocations/aarch64"
  echo "binary-path: '$HOME/target/$name'" > "$release/$name.dSYM/Contents/Resources/Relocations/aarch64/$name.yml"
done
"#,
    )
    .unwrap();
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let out_dir = repo.path().join("out");
    let run = Command::new(env!("CARGO_BIN_EXE_prw-bundle"))
        .args([
            "--version",
            "v9.9.9",
            "--no-dmg",
            "--arch",
            "arm64",
            "--out",
        ])
        .arg(&out_dir)
        .current_dir(repo.path())
        .env("CARGO", &fake_cargo)
        .env("CARGO_TARGET_DIR", repo.path().join("target"))
        .env("STUB_BIN", &stub_bin)
        .env("PR_WATCH_UPSTREAM", "github.com/example/pr-watch")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert!(out_dir.join("PR Watch.app/Contents/Info.plist").is_file());
    assert!(out_dir.join("PR-Watch-v9.9.9.zip").is_file());
    assert!(out_dir.join("pr-watch-v9.9.9.dSYM.zip").is_file());

    let listed = Command::new("unzip")
        .args(["-l"])
        .arg(out_dir.join("pr-watch-v9.9.9.dSYM.zip"))
        .output()
        .unwrap();
    assert!(listed.status.success());
    let listing = String::from_utf8_lossy(&listed.stdout);
    assert!(listing.contains("Resources/DWARF/pr-watch"), "{listing}");
    assert!(!listing.contains("Relocations"), "{listing}");
}

#[test]
fn sign_flag_parses_files_and_rejects_empty_list() {
    let parsed = BuildRequest::parse(["--sign".into(), "a.sha256".into(), "b.sha256".into()])
        .expect("valid sign request");
    assert_eq!(parsed.action, Action::Sign);
    assert_eq!(
        parsed.sign_files,
        vec![PathBuf::from("a.sha256"), PathBuf::from("b.sha256")]
    );

    let err = BuildRequest::parse(["--sign".into()]).unwrap_err();
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn checksum_signer_loads_hex_base64_and_file_and_writes_verifiable_sig() {
    let dir = TempDir::new("signer");
    let seed = [42u8; 32];
    let hex_seed = seed.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    });
    let b64_seed = STANDARD.encode(seed);
    let key_file = dir.write("release.key", format!("{b64_seed}\n").as_bytes());

    let from_hex = ChecksumSigner::from_raw(&hex_seed).expect("hex key");
    let from_b64 = ChecksumSigner::from_raw(&b64_seed).expect("base64 key");
    let from_file = ChecksumSigner::from_raw(key_file.to_str().unwrap()).expect("file key");
    assert_eq!(from_hex.public_key_base64(), from_b64.public_key_base64());
    assert_eq!(from_hex.public_key_base64(), from_file.public_key_base64());

    let sha_file = dir.write(
        "PR-Watch-v1.1.0.zip.sha256",
        b"deadbeef  PR-Watch-v1.1.0.zip\n",
    );
    let sig_file = from_hex.sign_file(&sha_file).expect("sign file");
    assert_eq!(sig_file, dir.path().join("PR-Watch-v1.1.0.zip.sha256.sig"));

    let pub_bytes = STANDARD
        .decode(from_hex.public_key_base64())
        .expect("public key base64");
    let sig_bytes = STANDARD
        .decode(fs::read_to_string(&sig_file).unwrap().trim())
        .expect("sig base64");
    UnparsedPublicKey::new(&signature::ED25519, &pub_bytes)
        .verify(b"deadbeef  PR-Watch-v1.1.0.zip\n", &sig_bytes)
        .expect("signature must verify");

    let secret = "super-secret-invalid-key-material";
    let err = ChecksumSigner::from_raw(secret).err().expect("invalid key");
    assert!(!err.to_string().contains(secret), "{err}");
}

#[test]
fn cli_binary_signs_checksum_files_from_env() {
    let dir = TempDir::new("cli-sign");
    let seed_b64 = STANDARD.encode([55u8; 32]);
    let signer = ChecksumSigner::from_raw(&seed_b64).expect("signer");
    let sha_file = dir.write(
        "PR-Watch-v2.0.0.zip.sha256",
        b"cafebabe  PR-Watch-v2.0.0.zip\n",
    );

    let run = Command::new(env!("CARGO_BIN_EXE_prw-bundle"))
        .arg("--sign")
        .arg(&sha_file)
        .env(SIGN_KEY_ENV, &seed_b64)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let sig_file = dir.path().join("PR-Watch-v2.0.0.zip.sha256.sig");
    let sig_text = fs::read_to_string(&sig_file).expect("sig file written");
    let pub_bytes = STANDARD.decode(signer.public_key_base64()).unwrap();
    let sig_bytes = STANDARD.decode(sig_text.trim()).unwrap();
    UnparsedPublicKey::new(&signature::ED25519, &pub_bytes)
        .verify(b"cafebabe  PR-Watch-v2.0.0.zip\n", &sig_bytes)
        .expect("cli signature verifies");
}

#[test]
fn arch_flag_rejects_empty_whitespace_and_duplicates() {
    let empty = BuildRequest::parse(["--arch".into(), "   ".into()]).unwrap_err();
    assert!(matches!(empty, BundleError::Usage(_)), "{empty:?}");
    assert_eq!(empty.exit_code(), 2);

    let dup = BuildRequest::parse(["--arch".into(), "arm64 arm64".into()]).unwrap_err();
    assert!(matches!(dup, BundleError::Usage(_)), "{dup:?}");
    assert_eq!(dup.exit_code(), 2);

    let dup_mixed =
        BuildRequest::parse(["--arch".into(), "x86_64 arm64 x86_64".into()]).unwrap_err();
    assert!(matches!(dup_mixed, BundleError::Usage(_)), "{dup_mixed:?}");
    assert_eq!(dup_mixed.exit_code(), 2);

    let mut direct_empty = parse_mac(Vec::<String>::new()).unwrap();
    direct_empty.archs.clear();
    let direct_empty_err = direct_empty.resolved_archs().unwrap_err();
    assert!(
        matches!(direct_empty_err, BundleError::Usage(_)),
        "{direct_empty_err:?}"
    );

    let mut direct_dup = parse_mac(Vec::<String>::new()).unwrap();
    direct_dup.archs = vec!["arm64".into(), "arm64".into()];
    let direct_dup_err = direct_dup.resolved_archs().unwrap_err();
    assert!(
        matches!(direct_dup_err, BundleError::Usage(_)),
        "{direct_dup_err:?}"
    );
}

#[cfg(unix)]
struct RestoreMode {
    path: PathBuf,
    mode: u32,
}

#[cfg(unix)]
impl Drop for RestoreMode {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.mode));
    }
}

#[cfg(unix)]
#[test]
fn leak_check_propagates_unreadable_entries_as_errors() {
    use std::os::unix::fs::PermissionsExt as _;

    let checker =
        LeakCheck::with_user_and_home(Some("alice".into()), Some("/sandbox/home/alice".into()));

    let work_app = TempDir::new("leak-unreadable-app");
    let blocked_dir = work_app.path().join("PR Watch.app/Contents/Locked");
    fs::create_dir_all(&blocked_dir).unwrap();
    fs::write(blocked_dir.join("bin"), b"clean").unwrap();
    fs::set_permissions(&blocked_dir, fs::Permissions::from_mode(0o000)).unwrap();
    let _guard_app = RestoreMode {
        path: blocked_dir.clone(),
        mode: 0o755,
    };
    let err = checker.scan(work_app.path(), "PR Watch.app").unwrap_err();
    assert!(matches!(err, BundleError::Failed(_)), "{err:?}");

    let work_dsym = TempDir::new("leak-unreadable-dsym");
    let blocked_dsym = work_dsym.path().join("dSYM-pr-watch");
    fs::create_dir_all(&blocked_dsym).unwrap();
    fs::write(blocked_dsym.join("dwarf"), b"clean").unwrap();
    fs::set_permissions(&blocked_dsym, fs::Permissions::from_mode(0o000)).unwrap();
    let _guard_dsym = RestoreMode {
        path: blocked_dsym.clone(),
        mode: 0o755,
    };
    let err = checker.scan(work_dsym.path(), "PR Watch.app").unwrap_err();
    assert!(matches!(err, BundleError::Failed(_)), "{err:?}");

    let work_unsearchable = TempDir::new("leak-unsearchable-work");
    work_unsearchable.write("PR Watch.app/Contents/MacOS/PR Watch", b"clean");
    fs::set_permissions(work_unsearchable.path(), fs::Permissions::from_mode(0o444)).unwrap();
    let _guard_work = RestoreMode {
        path: work_unsearchable.path().to_path_buf(),
        mode: 0o755,
    };
    let err = checker
        .scan(work_unsearchable.path(), "PR Watch.app")
        .unwrap_err();
    assert!(
        err.to_string().contains("stat "),
        "expected stat error on unsearchable work dir, got: {err}"
    );
}

#[cfg(unix)]
#[test]
fn real_tools_symlink_and_draw_icon_propagate_errors() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new("real-tools-errors");
    let target = dir.write("target.bin", b"bin");
    let link_dir = dir.path().join("existing-dir-link");
    fs::create_dir_all(link_dir.join("nested")).unwrap();

    let mut tools = RealTools;
    tools
        .symlink(&target, &link_dir)
        .expect("symlink should replace an existing directory via remove_if_exists");
    assert!(fs::symlink_metadata(&link_dir)
        .unwrap()
        .file_type()
        .is_symlink());

    let locked_parent = dir.path().join("locked");
    fs::create_dir_all(&locked_parent).unwrap();
    let locked_link = locked_parent.join("prw");
    fs::write(&locked_link, b"old").unwrap();
    fs::set_permissions(&locked_parent, fs::Permissions::from_mode(0o555)).unwrap();
    let _guard = RestoreMode {
        path: locked_parent.clone(),
        mode: 0o755,
    };
    let sym_err = tools.symlink(&target, &locked_link).unwrap_err();
    assert!(
        sym_err.to_string().contains("remove "),
        "expected remove error, got: {sym_err}"
    );

    let missing_bin = dir.path().join("does-not-exist-app-bin");
    let icns = dir.path().join("AppIcon.icns");
    let icon_err = tools.draw_icon(&missing_bin, &icns).unwrap_err();
    let icon_msg = icon_err.to_string();
    assert!(
        icon_msg.starts_with("pr-watch-app could not draw the app icon: "),
        "expected spawn io::Error reason in draw_icon error, got: {icon_msg}"
    );
}

#[cfg(unix)]
#[test]
fn bundler_hdiutil_verify_failure_reports_dmg_removal_error() {
    use std::os::unix::fs::PermissionsExt as _;

    struct ReadOnlyOutOnVerify {
        inner: MockTools,
        out_dir: PathBuf,
    }

    impl BundleTools for ReadOnlyOutOnVerify {
        fn temp_dir(&self) -> PathBuf {
            self.inner.temp_dir()
        }
        fn find_cargo(&self, env: &BuildEnv) -> Result<PathBuf, BundleError> {
            self.inner.find_cargo(env)
        }
        fn run_cargo(&mut self, cargo: &Path, call: &CargoCall) -> Result<(), BundleError> {
            self.inner.run_cargo(cargo, call)
        }
        fn ensure_macos(&self) -> Result<(), BundleError> {
            self.inner.ensure_macos()
        }
        fn resolve_version(&self, explicit: Option<&str>, repo_dir: &Path) -> BuildVersion {
            self.inner.resolve_version(explicit, repo_dir)
        }
        fn built_for(&self, repo_dir: &Path, linked: bool) -> String {
            self.inner.built_for(repo_dir, linked)
        }
        fn release_files(&self, repo_dir: &Path) -> Result<ReleaseFiles, BundleError> {
            self.inner.release_files(repo_dir)
        }
        fn origin_url(&self, repo_dir: &Path) -> Option<String> {
            self.inner.origin_url(repo_dir)
        }
        fn leak_check(&self) -> LeakCheck {
            self.inner.leak_check()
        }
        fn lipo(&mut self, inputs: &[PathBuf], output: &Path) -> Result<(), BundleError> {
            self.inner.lipo(inputs, output)
        }
        fn strip_debug(&mut self, path: &Path) -> Result<(), BundleError> {
            self.inner.strip_debug(path)
        }
        fn ditto(&mut self, src: &Path, dst: &Path) -> Result<(), BundleError> {
            self.inner.ditto(src, dst)
        }
        fn ditto_zip(
            &mut self,
            src: &Path,
            dst: &Path,
            keep_parent: bool,
        ) -> Result<(), BundleError> {
            self.inner.ditto_zip(src, dst, keep_parent)
        }
        fn plutil_lint(&mut self, plist: &Path) -> Result<(), BundleError> {
            self.inner.plutil_lint(plist)
        }
        fn draw_icon(&mut self, app_bin: &Path, icns: &Path) -> Result<(), BundleError> {
            self.inner.draw_icon(app_bin, icns)
        }
        fn codesign_adhoc(&mut self, targets: &[PathBuf]) -> Result<(), BundleError> {
            self.inner.codesign_adhoc(targets)
        }
        fn codesign_verify(&mut self, app: &Path) -> Result<(), BundleError> {
            self.inner.codesign_verify(app)
        }
        fn hdiutil_create(
            &mut self,
            volname: &str,
            src_folder: &Path,
            dmg: &Path,
        ) -> Result<(), BundleError> {
            self.inner.hdiutil_create(volname, src_folder, dmg)
        }
        fn hdiutil_verify(&mut self, dmg: &Path) -> Result<(), BundleError> {
            fs::set_permissions(&self.out_dir, fs::Permissions::from_mode(0o555)).unwrap();
            self.inner.hdiutil_verify(dmg)
        }
        fn symlink(&mut self, target: &Path, link: &Path) -> Result<(), BundleError> {
            self.inner.symlink(target, link)
        }
        fn set_executable(&mut self, path: &Path) -> Result<(), BundleError> {
            self.inner.set_executable(path)
        }
        fn say(&mut self, message: &str) {
            self.inner.say(message);
        }
    }

    let (repo, env) = setup_fake_repo("dmg-remove-fail");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--arch".into(),
        "arm64".into(),
        "--version".into(),
        "v1.0.0".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let _guard = RestoreMode {
        path: out.clone(),
        mode: 0o755,
    };
    let tools = ReadOnlyOutOnVerify {
        inner: MockTools {
            fail_verify_dmg: true,
            ..MockTools::default()
        },
        out_dir: out,
    };
    let mut bundler = Bundler::new(tools);
    let err = bundler.run(&req, repo.path(), &env).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("the DMG is broken"), "{msg}");
    assert!(
        msg.contains("remove "),
        "expected DMG removal error to be propagated, got: {msg}"
    );
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[test]
fn linux_and_windows_outputs_match_edition_and_os() {
    let repo = PathBuf::from("/repo");
    let version = BuildVersion::from_raw("v1.2.0");

    for (flag, prefix) in [("--reviews-only", "PR-Watch"), ("--plus", "PR-Watch-Plus")] {
        let linux_req =
            BuildRequest::parse_for([flag.into(), "--out".into(), "/dist".into()], System::Linux)
                .unwrap();
        let linux = Outputs::for_request(&linux_req, &version, &repo);
        assert_eq!(linux.app, None);
        assert_eq!(linux.stage_name, format!("{prefix}-v1.2.0-linux-x86_64"));
        assert_eq!(
            linux.archive,
            Some(PathBuf::from(format!(
                "/dist/{prefix}-v1.2.0-linux-x86_64.tar.gz"
            )))
        );
        assert_eq!(
            linux.archive_sha256,
            Some(PathBuf::from(format!(
                "/dist/{prefix}-v1.2.0-linux-x86_64.tar.gz.sha256"
            )))
        );
        assert_eq!(linux.dmg, None);
        assert_eq!(linux.dmg_sha256, None);
        assert_eq!(linux.tools.len(), 2);
        assert_eq!(
            linux.tools[0].binary,
            PathBuf::from("/dist/pr-watch-v1.2.0-linux-x86_64")
        );
        assert_eq!(
            linux.tools[0].sha256,
            PathBuf::from("/dist/pr-watch-v1.2.0-linux-x86_64.sha256")
        );
        assert_eq!(linux.tools[0].dsym_zip, None);
        assert_eq!(
            linux.tools[1].binary,
            PathBuf::from("/dist/ticket-workflow-v1.2.0-linux-x86_64")
        );
        assert_eq!(
            linux.tools[1].sha256,
            PathBuf::from("/dist/ticket-workflow-v1.2.0-linux-x86_64.sha256")
        );

        let win_req = BuildRequest::parse_for(
            [flag.into(), "--out".into(), "/dist".into()],
            System::Windows,
        )
        .unwrap();
        let win = Outputs::for_request(&win_req, &version, &repo);
        assert_eq!(win.app, None);
        assert_eq!(win.stage_name, format!("{prefix}-v1.2.0-windows-x86_64"));
        assert_eq!(
            win.archive,
            Some(PathBuf::from(format!(
                "/dist/{prefix}-v1.2.0-windows-x86_64.zip"
            )))
        );
        assert_eq!(
            win.archive_sha256,
            Some(PathBuf::from(format!(
                "/dist/{prefix}-v1.2.0-windows-x86_64.zip.sha256"
            )))
        );
        assert_eq!(win.dmg, None);
        assert_eq!(win.dmg_sha256, None);
        assert_eq!(win.tools.len(), 2);
        assert_eq!(
            win.tools[0].binary,
            PathBuf::from("/dist/pr-watch-v1.2.0-windows-x86_64.exe")
        );
        assert_eq!(
            win.tools[0].sha256,
            PathBuf::from("/dist/pr-watch-v1.2.0-windows-x86_64.exe.sha256")
        );
        assert_eq!(win.tools[0].dsym_zip, None);
        assert_eq!(
            win.tools[1].binary,
            PathBuf::from("/dist/ticket-workflow-v1.2.0-windows-x86_64.exe")
        );
        assert_eq!(
            win.tools[1].sha256,
            PathBuf::from("/dist/ticket-workflow-v1.2.0-windows-x86_64.exe.sha256")
        );
    }
}

#[test]
fn bundler_linux_plain_and_plus_pack_tar_gz_with_exec_bits_and_checksums() {
    for (flag, prefix, wants_no_default) in [
        ("--reviews-only", "PR-Watch", true),
        ("--plus", "PR-Watch-Plus", false),
    ] {
        let (repo, env) = setup_fake_repo(&format!("linux-{prefix}"));
        let out = repo.path().join("out");
        let req = BuildRequest::parse_for(
            [
                flag.into(),
                "--version".into(),
                "v2.3.4".into(),
                "--out".into(),
                out.display().to_string(),
            ],
            System::Linux,
        )
        .unwrap();
        let mut bundler = Bundler::new(MockTools::default());
        let sha = bundler
            .run(&req, repo.path(), &env)
            .unwrap()
            .expect("archive sha");
        let tools = bundler.into_tools();

        assert_eq!(tools.cargo_calls.len(), 1);
        assert!(tools.cargo_calls[0]
            .args
            .contains(&"x86_64-unknown-linux-gnu".to_string()));
        assert_eq!(
            tools.cargo_calls[0]
                .args
                .contains(&"--no-default-features".to_string()),
            wants_no_default
        );
        assert!(!tools.events.iter().any(|e| e.starts_with("codesign")));
        assert!(!tools.events.iter().any(|e| e.starts_with("hdiutil")));

        let stem = format!("{prefix}-v2.3.4-linux-x86_64");
        let archive_name = format!("{stem}.tar.gz");
        let archive_path = out.join(&archive_name);
        let archive_bytes = fs::read(&archive_path).unwrap();
        assert_eq!(sha, sha256_hex(&archive_bytes));
        assert_eq!(
            fs::read_to_string(out.join(format!("{archive_name}.sha256"))).unwrap(),
            format!("{sha}  {archive_name}\n")
        );

        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive_bytes.as_slice()));
        let mut entries = BTreeMap::new();
        for entry in tar.entries().unwrap() {
            let mut entry = entry.unwrap();
            assert!(!entry.header().entry_type().is_symlink());
            assert!(!entry.header().entry_type().is_hard_link());
            let path = entry.path().unwrap().to_string_lossy().into_owned();
            let mode = entry.header().mode().unwrap();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            entries.insert(path, (mode, body));
        }

        for exec in [
            format!("{stem}/pr-watch-app"),
            format!("{stem}/bin/pr-watch"),
            format!("{stem}/bin/ticket-workflow"),
            format!("{stem}/bin/pr-watch-session"),
        ] {
            let (mode, _) = entries.get(&exec).unwrap_or_else(|| {
                panic!("missing {exec} in {:?}", entries.keys().collect::<Vec<_>>())
            });
            assert_ne!(
                mode & 0o111,
                0,
                "{exec} must keep exec bits (mode {mode:o})"
            );
        }
        assert_eq!(
            entries.get(&format!("{stem}/VERSION")).unwrap().1,
            b"v2.3.4\n"
        );
        assert_eq!(
            entries.get(&format!("{stem}/UPSTREAM")).unwrap().1,
            b"github.com/example/pr-watch\n"
        );
        assert!(entries.contains_key(&format!("{stem}/CHANGELOG.md")));
        assert!(entries.contains_key(&format!("{stem}/skills-prw/prw-tests/SKILL.md")));
        assert!(!entries.contains_key(&format!("{stem}/bin/prw")));

        for tool in ["pr-watch", "ticket-workflow"] {
            let tool_name = format!("{tool}-v2.3.4-linux-x86_64");
            let tool_bytes = fs::read(out.join(&tool_name)).unwrap();
            assert_eq!(
                fs::read_to_string(out.join(format!("{tool_name}.sha256"))).unwrap(),
                format!("{}  {tool_name}\n", sha256_hex(&tool_bytes))
            );
        }
        let mut actual_out: Vec<String> = fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        actual_out.sort();
        let mut expected_out = vec![
            archive_name,
            format!("{stem}.tar.gz.sha256"),
            "pr-watch-v2.3.4-linux-x86_64".to_string(),
            "pr-watch-v2.3.4-linux-x86_64.sha256".to_string(),
            "ticket-workflow-v2.3.4-linux-x86_64".to_string(),
            "ticket-workflow-v2.3.4-linux-x86_64.sha256".to_string(),
        ];
        expected_out.sort();
        assert_eq!(actual_out, expected_out);
    }
}

#[test]
fn bundler_windows_plain_and_plus_pack_zip_with_exe_tools_and_checksums() {
    for (flag, prefix, wants_no_default) in [
        ("--reviews-only", "PR-Watch", true),
        ("--plus", "PR-Watch-Plus", false),
    ] {
        let (repo, env) = setup_fake_repo(&format!("win-{prefix}"));
        let out = repo.path().join("out");
        let req = BuildRequest::parse_for(
            [
                flag.into(),
                "--version".into(),
                "v2.3.4".into(),
                "--out".into(),
                out.display().to_string(),
            ],
            System::Windows,
        )
        .unwrap();
        let mut bundler = Bundler::new(MockTools::default());
        let sha = bundler
            .run(&req, repo.path(), &env)
            .unwrap()
            .expect("archive sha");
        let tools = bundler.into_tools();

        assert_eq!(tools.cargo_calls.len(), 1);
        assert!(tools.cargo_calls[0]
            .args
            .contains(&"x86_64-pc-windows-msvc".to_string()));
        assert_eq!(
            tools.cargo_calls[0]
                .args
                .contains(&"--no-default-features".to_string()),
            wants_no_default
        );
        assert!(!tools.cargo_calls[0].cflags.contains("-ffile-prefix-map"));

        let stem = format!("{prefix}-v2.3.4-windows-x86_64");
        let archive_name = format!("{stem}.zip");
        let archive_path = out.join(&archive_name);
        let archive_bytes = fs::read(&archive_path).unwrap();
        assert_eq!(sha, sha256_hex(&archive_bytes));
        assert_eq!(
            fs::read_to_string(out.join(format!("{archive_name}.sha256"))).unwrap(),
            format!("{sha}  {archive_name}\n")
        );

        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive_bytes)).unwrap();
        let mut entries = BTreeMap::new();
        for idx in 0..zip.len() {
            let mut file = zip.by_index(idx).unwrap();
            let mut body = Vec::new();
            file.read_to_end(&mut body).unwrap();
            let name = file.name().unwrap().into_owned();
            entries.insert(name, body);
        }

        for expected in [
            format!("{stem}/pr-watch-app.exe"),
            format!("{stem}/bin/pr-watch.exe"),
            format!("{stem}/bin/ticket-workflow.exe"),
            format!("{stem}/bin/pr-watch-session.exe"),
            format!("{stem}/CHANGELOG.md"),
            format!("{stem}/skills-prw/prw-tests/SKILL.md"),
        ] {
            assert!(
                entries.contains_key(&expected),
                "missing {expected} in {:?}",
                entries.keys().collect::<Vec<_>>()
            );
        }
        assert_eq!(
            entries.get(&format!("{stem}/VERSION")).unwrap(),
            b"v2.3.4\n"
        );
        assert_eq!(
            entries.get(&format!("{stem}/UPSTREAM")).unwrap(),
            b"github.com/example/pr-watch\n"
        );

        for tool in ["pr-watch", "ticket-workflow"] {
            let tool_name = format!("{tool}-v2.3.4-windows-x86_64.exe");
            let tool_bytes = fs::read(out.join(&tool_name)).unwrap();
            assert_eq!(
                fs::read_to_string(out.join(format!("{tool_name}.sha256"))).unwrap(),
                format!("{}  {tool_name}\n", sha256_hex(&tool_bytes))
            );
        }
        let mut actual_out: Vec<String> = fs::read_dir(&out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        actual_out.sort();
        let mut expected_out = vec![
            archive_name,
            format!("{stem}.zip.sha256"),
            "pr-watch-v2.3.4-windows-x86_64.exe".to_string(),
            "pr-watch-v2.3.4-windows-x86_64.exe.sha256".to_string(),
            "ticket-workflow-v2.3.4-windows-x86_64.exe".to_string(),
            "ticket-workflow-v2.3.4-windows-x86_64.exe.sha256".to_string(),
        ];
        expected_out.sort();
        assert_eq!(actual_out, expected_out);
    }
}

#[test]
fn bundler_linux_and_windows_leak_check_aborts_before_output() {
    for system in [System::Linux, System::Windows] {
        let (repo, env) = setup_fake_repo(&format!("leak-{system:?}"));
        let out = repo.path().join("out");
        let req = BuildRequest::parse_for(
            [
                "--plus".into(),
                "--version".into(),
                "v1.0.0".into(),
                "--out".into(),
                out.display().to_string(),
            ],
            system,
        )
        .unwrap();
        let mock = MockTools {
            leak_into_binary: Some("/Users/alice/secret".into()),
            ..MockTools::default()
        };
        let mut bundler = Bundler::new(mock);
        let err = bundler.run(&req, repo.path(), &env).unwrap_err();
        assert_eq!(err.exit_code(), 1);
        assert!(
            err.to_string().contains("holds a home folder path"),
            "{err}"
        );
        assert!(!out.exists());
    }
}

#[test]
fn cargo_plan_windows_remaps_home_with_both_slashes_and_sets_pdb_alt_path() {
    let repo = PathBuf::from(r"D:\a\pr-watch\pr-watch");
    let env = BuildEnv {
        home: PathBuf::from(r"C:\Users\runneradmin"),
        cargo_home: Some(PathBuf::from(r"C:\Users\runneradmin\.cargo")),
        rustup_home: Some(PathBuf::from(r"C:\Users\runneradmin\.rustup")),
        cargo_target_dir: Some(PathBuf::from(r"D:\a\pr-watch\target")),
        rustflags: Some("-D warnings".into()),
        cflags: Some("/O2".into()),
        cargo_encoded_rustflags: Some("-C\x1fdebuginfo=1".into()),
        ..BuildEnv::default()
    };

    let req = BuildRequest::parse_for(Vec::<String>::new(), System::Windows).unwrap();
    let plan = CargoPlan::for_request(&req, &repo, &env, "").unwrap();
    assert_eq!(plan.calls.len(), 1);
    let call = &plan.calls[0];

    assert!(
        call.rustflags.starts_with("-D warnings "),
        "{}",
        call.rustflags
    );
    assert!(
        call.rustflags.contains("-C link-arg=/PDBALTPATH:%_PDB%"),
        "{}",
        call.rustflags
    );
    assert!(
        call.rustflags.contains("-C link-arg=/Brepro"),
        "{}",
        call.rustflags
    );

    let home_back = call
        .rustflags
        .find(r"--remap-path-prefix=C:\Users\runneradmin=/home")
        .expect("backslash home remap");
    let home_fwd = call
        .rustflags
        .find("--remap-path-prefix=C:/Users/runneradmin=/home")
        .expect("slash home remap");
    let repo_back = call
        .rustflags
        .find(r"--remap-path-prefix=D:\a\pr-watch\pr-watch=/pr-watch")
        .expect("backslash repo remap");
    let repo_fwd = call
        .rustflags
        .find("--remap-path-prefix=D:/a/pr-watch/pr-watch=/pr-watch")
        .expect("slash repo remap");
    let cargo_back = call
        .rustflags
        .find(r"--remap-path-prefix=C:\Users\runneradmin\.cargo=/cargo")
        .expect("backslash cargo remap");
    let cargo_fwd = call
        .rustflags
        .find("--remap-path-prefix=C:/Users/runneradmin/.cargo=/cargo")
        .expect("slash cargo remap");
    let rustup_back = call
        .rustflags
        .find(r"--remap-path-prefix=C:\Users\runneradmin\.rustup=/rustup")
        .expect("backslash rustup remap");
    let rustup_fwd = call
        .rustflags
        .find("--remap-path-prefix=C:/Users/runneradmin/.rustup=/rustup")
        .expect("slash rustup remap");

    assert!(home_back < repo_back && home_fwd < repo_back);
    assert!(home_fwd < cargo_back && home_fwd < rustup_back);
    assert!(repo_back < repo_fwd);
    assert!(cargo_back < cargo_fwd);
    assert!(rustup_back < rustup_fwd);

    let encoded = call
        .cargo_encoded_rustflags
        .as_deref()
        .expect("encoded rustflags");
    let parts: Vec<&str> = encoded.split('\x1f').collect();
    assert_eq!(&parts[..2], &["-C", "debuginfo=1"]);
    assert!(parts.contains(&r"--remap-path-prefix=C:\Users\runneradmin=/home"));
    assert!(parts.contains(&"--remap-path-prefix=C:/Users/runneradmin=/home"));
    assert!(parts.contains(&r"--remap-path-prefix=D:\a\pr-watch\pr-watch=/pr-watch"));
    assert!(parts.contains(&"--remap-path-prefix=D:/a/pr-watch/pr-watch=/pr-watch"));
    assert!(parts.contains(&r"--remap-path-prefix=C:\Users\runneradmin\.cargo=/cargo"));
    assert!(parts.contains(&"--remap-path-prefix=C:/Users/runneradmin/.cargo=/cargo"));
    assert!(parts.contains(&r"--remap-path-prefix=C:\Users\runneradmin\.rustup=/rustup"));
    assert!(parts.contains(&"--remap-path-prefix=C:/Users/runneradmin/.rustup=/rustup"));
    assert!(
        parts
            .windows(2)
            .any(|w| w == ["-C", "link-arg=/PDBALTPATH:%_PDB%"]),
        "{parts:?}"
    );
    assert!(
        parts.windows(2).any(|w| w == ["-C", "link-arg=/Brepro"]),
        "{parts:?}"
    );

    let dedup_env = BuildEnv {
        home: PathBuf::from("/"),
        cargo_home: Some(PathBuf::from("cargo")),
        rustup_home: Some(PathBuf::from("rustup")),
        ..BuildEnv::default()
    };
    let dedup_plan = CargoPlan::for_request(&req, Path::new("repo"), &dedup_env, "").unwrap();
    let dedup_flags = &dedup_plan.calls[0].rustflags;
    assert!(!dedup_flags.contains("=/home"), "{dedup_flags}");
    assert_eq!(
        dedup_flags
            .matches("--remap-path-prefix=repo=/pr-watch")
            .count(),
        1,
        "{dedup_flags}"
    );
    assert_eq!(
        dedup_flags
            .matches("--remap-path-prefix=cargo=/cargo")
            .count(),
        1,
        "{dedup_flags}"
    );
}

#[test]
fn cargo_plan_windows_sets_msvc_c_and_cxx_trimfile_and_keeps_unix_prefix_map() {
    let repo = PathBuf::from(r"D:\a\pr-watch\pr-watch");
    let env = BuildEnv {
        home: PathBuf::from(r"C:\Users\runneradmin\"),
        cargo_home: Some(PathBuf::from(r"C:\Users\runneradmin\.cargo")),
        rustup_home: Some(PathBuf::from(r"C:\Users\runneradmin\.rustup")),
        cflags: Some("/O2".into()),
        cxxflags: Some("/EHsc".into()),
        ..BuildEnv::default()
    };

    let win_req = BuildRequest::parse_for(Vec::<String>::new(), System::Windows).unwrap();
    let win_plan = CargoPlan::for_request(&win_req, &repo, &env, "").unwrap();
    let win_call = &win_plan.calls[0];
    assert_eq!(
        win_call.cflags,
        r"/O2 /d1trimfile:C:\Users\runneradmin /Brepro"
    );
    assert_eq!(
        win_call.cxxflags,
        r"/EHsc /d1trimfile:C:\Users\runneradmin /Brepro"
    );
    assert!(!win_call.cflags.contains("-ffile-prefix-map"));
    assert!(!win_call.cxxflags.contains("-ffile-prefix-map"));

    let fallback_env = BuildEnv {
        home: PathBuf::new(),
        cargo_home: Some(PathBuf::from(r"D:\cargo")),
        ..BuildEnv::default()
    };
    let fallback_plan = CargoPlan::for_request(&win_req, &repo, &fallback_env, "").unwrap();
    assert_eq!(
        fallback_plan.calls[0].cflags,
        r"/d1trimfile:D:\cargo /Brepro"
    );
    assert_eq!(
        fallback_plan.calls[0].cxxflags,
        r"/d1trimfile:D:\cargo /Brepro"
    );

    let unix_repo = PathBuf::from("/work/pr-watch");
    let unix_env = BuildEnv {
        home: PathBuf::from("/home/alice"),
        cargo_home: Some(PathBuf::from("/opt/cargo")),
        rustup_home: Some(PathBuf::from("/opt/rustup")),
        cflags: Some("-O2".into()),
        cxxflags: Some("-fno-rtti".into()),
        ..BuildEnv::default()
    };
    for system in [System::Mac, System::Linux] {
        let req = BuildRequest::parse_for(Vec::<String>::new(), system).unwrap();
        let plan = CargoPlan::for_request(&req, &unix_repo, &unix_env, "").unwrap();
        for call in &plan.calls {
            assert_eq!(
                call.cflags,
                "-O2 -ffile-prefix-map=/work/pr-watch=/pr-watch -ffile-prefix-map=/opt/cargo=/cargo"
            );
            assert_eq!(
                call.cxxflags,
                "-fno-rtti -ffile-prefix-map=/work/pr-watch=/pr-watch -ffile-prefix-map=/opt/cargo=/cargo"
            );
            assert!(!call.cflags.contains("/d1trimfile:"));
            assert!(!call.cxxflags.contains("/d1trimfile:"));
        }
    }
}

#[test]
fn bundler_macos_strips_debug_symbols_after_lipo_and_before_codesign() {
    let (repo, env) = setup_fake_repo("mac-strip-order");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--version".into(),
        "v1.2.3".into(),
        "--no-dmg".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let mut bundler = Bundler::new(MockTools::default());
    bundler.run(&req, repo.path(), &env).unwrap();
    let tools = bundler.into_tools();

    let draw_pos = tools
        .events
        .iter()
        .position(|e| e == "draw_icon")
        .expect("draw_icon event");
    let sign_pos = tools
        .events
        .iter()
        .position(|e| e.starts_with("codesign:"))
        .expect("codesign event");

    for bin in [
        "pr-watch-app",
        "pr-watch",
        "ticket-workflow",
        "pr-watch-session",
    ] {
        let lipo_pos = tools
            .events
            .iter()
            .position(|e| e == &format!("lipo:{bin}"))
            .unwrap_or_else(|| panic!("missing lipo:{bin} in {:?}", tools.events));
        let strip_pos = tools
            .events
            .iter()
            .position(|e| e == &format!("strip_debug:{bin}"))
            .unwrap_or_else(|| panic!("missing strip_debug:{bin} in {:?}", tools.events));
        assert!(lipo_pos < strip_pos, "{:?}", tools.events);
        assert!(strip_pos < draw_pos, "{:?}", tools.events);
        assert!(strip_pos < sign_pos, "{:?}", tools.events);
    }
}

#[test]
fn bundler_macos_strip_debug_clears_oso_before_leak_check() {
    let (repo, env) = setup_fake_repo("mac-strip-leak");
    let out = repo.path().join("out");
    let req = parse_mac([
        "--arch".into(),
        "arm64".into(),
        "--no-dmg".into(),
        "--out".into(),
        out.display().to_string(),
    ])
    .unwrap();
    let oso = "/Users/alice/.rustup/toolchains/stable/libcompiler_builtins.rlib".to_string();
    let mock = MockTools {
        leak_into_binary: Some(oso.clone()),
        strip_debug_removes: Some(oso),
        ..MockTools::default()
    };
    let mut bundler = Bundler::new(mock);
    bundler.run(&req, repo.path(), &env).unwrap();
    let tools = bundler.into_tools();
    assert!(tools
        .events
        .contains(&"strip_debug:ticket-workflow".to_string()));
    assert!(out.join("PR Watch.app").is_dir());
}

#[cfg(target_os = "macos")]
#[test]
fn real_tools_strip_debug_removes_oso_stabs_from_macho() {
    let dir = TempDir::new("real-strip-oso");
    let src = dir.write("oso_probe.rs", b"fn main() {}\n");
    let bin = dir.path().join("oso_probe");
    let compiled = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
        .arg(&src)
        .args(["-C", "debuginfo=1"])
        .arg("-o")
        .arg(&bin)
        .status()
        .unwrap();
    assert!(compiled.success());

    let before = Command::new("nm").args(["-pa"]).arg(&bin).output().unwrap();
    assert!(before.status.success());
    let before_text = String::from_utf8_lossy(&before.stdout);
    assert!(
        before_text.lines().any(|line| line.contains(" OSO ")),
        "expected OSO stabs before strip -S:\n{before_text}"
    );

    let mut tools = RealTools;
    tools.strip_debug(&bin).unwrap();

    let after = Command::new("nm").args(["-pa"]).arg(&bin).output().unwrap();
    assert!(after.status.success());
    let after_text = String::from_utf8_lossy(&after.stdout);
    assert!(
        !after_text.lines().any(|line| line.contains(" OSO ")),
        "expected no OSO stabs after strip -S:\n{after_text}"
    );
}

#[cfg(unix)]
#[test]
fn real_tools_run_cargo_exports_cflags_and_cxxflags() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new("real-cargo-env");
    let dump = dir.path().join("env.txt");
    let fake_cargo = dir.path().join("fake-cargo");
    fs::write(
        &fake_cargo,
        format!(
            "#!/bin/sh\nprintf 'CFLAGS=%s\\nCXXFLAGS=%s\\n' \"$CFLAGS\" \"$CXXFLAGS\" > \"{}\"\n",
            dump.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();

    let req = BuildRequest::parse_for(Vec::<String>::new(), System::Windows).unwrap();
    let env = BuildEnv {
        home: PathBuf::from(r"C:\Users\runneradmin"),
        cflags: Some("/O2".into()),
        cxxflags: Some("/EHsc".into()),
        ..BuildEnv::default()
    };
    let plan = CargoPlan::for_request(&req, Path::new(r"D:\a\pr-watch"), &env, "").unwrap();
    let mut tools = RealTools;
    tools.run_cargo(&fake_cargo, &plan.calls[0]).unwrap();

    let captured = fs::read_to_string(&dump).unwrap();
    assert!(
        captured.contains(r"CFLAGS=/O2 /d1trimfile:C:\Users\runneradmin /Brepro"),
        "{captured}"
    );
    assert!(
        captured.contains(r"CXXFLAGS=/EHsc /d1trimfile:C:\Users\runneradmin /Brepro"),
        "{captured}"
    );
}

#[cfg(target_os = "windows")]
#[test]
fn windows_rustc_with_cargo_plan_flags_passes_leak_check() {
    let home = TempDir::new("win-rustc-leak");
    let repo = home.path().join("repo");
    let src = home.write(
        "repo/main.rs",
        b"fn main() { println!(\"{}\", file!()); }\n",
    );
    let build = TempDir::new("win-rustc-build");
    let built_bin = build.path().join("probe.exe");
    let stage = TempDir::new("win-rustc-stage");
    let staged_bin = stage.path().join("stage/bin/probe.exe");
    fs::create_dir_all(staged_bin.parent().unwrap()).unwrap();

    let env = BuildEnv {
        home: home.path().to_path_buf(),
        ..BuildEnv::default()
    };
    let req = BuildRequest::parse_for(Vec::<String>::new(), System::Windows).unwrap();
    let plan = CargoPlan::for_request(&req, &repo, &env, "").unwrap();
    let mut cmd = Command::new(Path::new(env!("CARGO")).with_file_name("rustc.exe"));
    cmd.arg(&src)
        .args(["-C", "debuginfo=1", "-C", "split-debuginfo=packed"])
        .args(plan.calls[0].rustflags.split_ascii_whitespace())
        .arg("-o")
        .arg(&built_bin);
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    fs::copy(&built_bin, &staged_bin).unwrap();

    let home_checker = LeakCheck::with_user_and_home(None, Some(home.path().display().to_string()));
    assert_eq!(home_checker.scan(stage.path(), "stage").unwrap(), None);

    let build_checker =
        LeakCheck::with_user_and_home(None, Some(build.path().display().to_string()));
    assert_eq!(build_checker.scan(stage.path(), "stage").unwrap(), None);
}
