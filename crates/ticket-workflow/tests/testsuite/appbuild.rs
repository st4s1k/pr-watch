use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(repo().join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
}

#[test]
fn the_app_is_prw_itself_and_names_no_python() {
    let build = read("bin/build-app.sh");
    assert!(
        build.contains(r#"cp "$WORK/pr-watch-app" "$APP/Contents/MacOS/$EXECUTABLE""#),
        "the bundle's program is not pr-watch-app"
    );
    assert!(!build.contains("swiftc"), "the build still compiles Swift");
    let plist = read("crates/window/assets/Info.plist.template");
    assert!(
        plist.contains("<key>CFBundleExecutable</key><string>__EXECUTABLE__</string>"),
        "the bundle does not start its executable"
    );
    assert!(
        plist.contains("<key>LSUIElement</key><false/>"),
        "a Dock click on a running app reaches it only with a regular activation policy"
    );
    let app = read("crates/app/src/appshell.rs");
    for python in ["python3", "pr-watch-ctl.sh", "prwatch.py", "server.py"] {
        assert!(!app.contains(python), "the app still names {python}");
    }
    for arguments in ["runtime.shutdown(", "Target(&bundle).app(mode, state_dir)"] {
        assert!(app.contains(arguments), "the app does not run {arguments}");
    }
}

#[cfg(unix)]
#[test]
fn an_old_sessions_hook_still_answers_through_bin_prw() {
    use std::io::Write as _;
    use std::process::Stdio;

    let build = read("bin/build-app.sh");
    assert!(
        build.contains(r#"ln -sf ticket-workflow "$RES/bin/prw""#),
        "the app no longer keeps bin/prw for the sessions started before the update"
    );
    let (s, folder) = crate::common::guardworld::world();
    let old_bin = s.root().join("old-bin");
    fs::create_dir_all(&old_bin).unwrap();
    std::os::unix::fs::symlink(crate::common::PRW, old_bin.join("prw")).unwrap();
    let limits = crate::common::guardworld::limits("build", &folder, &[]);
    let call =
        serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder});

    let mut hook = s
        .command(&old_bin.join("prw"))
        .args(["guard", &limits])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the old hook runs");
    hook.stdin
        .take()
        .unwrap()
        .write_all(call.to_string().as_bytes())
        .unwrap();
    let said = hook.wait_with_output().unwrap();

    assert_eq!(
        said.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
}

fn files_checked_after_the_build(script: &str) -> BTreeSet<String> {
    let (_, list) = script
        .split_once("for f in ")
        .expect("the loop over the files");
    let (list, _) = list.split_once("; do").expect("the end of its list");
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(String::from)
        .collect()
}

#[test]
fn the_release_uploads_each_tool_the_build_makes() {
    assert!(
        read("bin/build-app.sh").contains("for tool in pr-watch ticket-workflow; do"),
        "the build no longer makes one file per tool"
    );
    let release = read("bin/release.sh");
    let (_, build) = release.split_once("\nbuild() {").expect("build()");
    let mut wanted = files_checked_after_the_build(build);
    assert_eq!(wanted.len(), 16, "{wanted:?}");
    for tool in ["pr-watch", "ticket-workflow"] {
        assert!(wanted.contains(&format!("{tool}-$VERSION")), "{wanted:?}");
        wanted.insert(format!("{tool}-$VERSION.dSYM.zip"));
    }
    let workflow = read(".github/workflows/release-build.yml");
    let (_, pack) = workflow.split_once("\n  pack:\n").expect("the pack job");
    assert_eq!(files_checked_after_the_build(pack), wanted);
}

#[test]
fn the_cargo_call_remaps_the_folders_of_the_computer() {
    let build = read("bin/build-app.sh");
    let start = build.find("compile_prw() {").expect("the build function");
    let body = &build[start..start + build[start..].find("\n}\n").expect("its end")];
    for (folder, shown) in [
        ("$REPO_DIR", "/pr-watch"),
        ("${CARGO_HOME:-$HOME/.cargo}", "/cargo"),
        ("${RUSTUP_HOME:-$HOME/.rustup}", "/rustup"),
    ] {
        let remap = format!("--remap-path-prefix={folder}={shown}");
        assert!(body.contains(&remap), "the cargo call does not set {remap}");
    }
    assert_eq!(
        body.matches("\"$cargo\" build").count(),
        1,
        "every edition builds through the one cargo call that has the remaps"
    );
}

#[cfg(target_os = "macos")]
struct Build {
    s: testkit::Sandbox,
    out: PathBuf,
    flags: PathBuf,
    args: PathBuf,
}

#[cfg(target_os = "macos")]
impl Build {
    fn new() -> Build {
        let s = testkit::Sandbox::without_db(crate::common::PRW);
        let source = s.root().join("program.rs");
        fs::write(&source, "fn main() {}").unwrap();
        let compiled = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
            .arg(&source)
            .args(["-C", "strip=symbols"])
            .arg("-o")
            .arg(s.root().join("program"))
            .status()
            .expect("rustc runs");
        assert!(
            compiled.success(),
            "a program to stand in for the built ones"
        );
        let stand_in = s.root().join("cargo");
        fs::write(
            &stand_in,
            r#"#!/bin/bash
printf '%s\n%s' "$RUSTFLAGS" "$CFLAGS" > "$FLAGS_FILE"
printf '%s' "$*" > "$ARGS_FILE"
while [ $# -gt 0 ]; do [ "$1" = --target ] && triple=$2; shift; done
release="$CARGO_TARGET_DIR/$triple/release"
mkdir -p "$release"
for name in pr-watch-app pr-watch ticket-workflow pr-watch-session; do
  cp "$PROGRAM" "$release/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/DWARF"
  echo "clean symbols" > "$release/$name.dSYM/Contents/Resources/DWARF/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/Relocations/aarch64"
  echo "binary-path: '$HOME/target/release/deps/$name'" > "$release/$name.dSYM/Contents/Resources/Relocations/aarch64/$name.yml"
done
case "$LEAK_INTO" in
  binary) echo "$LEAK" >> "$release/ticket-workflow" ;;
  symbols) echo "$LEAK" >> "$release/pr-watch.dSYM/Contents/Resources/DWARF/pr-watch" ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(
            &stand_in,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        Build {
            out: s.root().join("dist"),
            flags: s.root().join("flags"),
            args: s.root().join("args"),
            s,
        }
    }

    fn run(&self, edition: &[&str], leak_into: &str, leak: &str) -> std::process::Output {
        self.s
            .command(Path::new("bash"))
            .arg(repo().join("bin/build-app.sh"))
            .args(edition)
            .args([
                "--version",
                "v9.9.9",
                "--no-dmg",
                "--arch",
                "arm64",
                "--out",
            ])
            .arg(&self.out)
            .env("CARGO", self.s.root().join("cargo"))
            .env("CARGO_TARGET_DIR", self.s.root().join("target"))
            .env("FLAGS_FILE", &self.flags)
            .env("ARGS_FILE", &self.args)
            .env_remove("CARGO_HOME")
            .env_remove("RUSTUP_HOME")
            .env("PROGRAM", self.s.root().join("program"))
            .env("LEAK_INTO", leak_into)
            .env("LEAK", leak)
            .output()
            .expect("build-app.sh runs")
    }

    fn home_path(&self) -> String {
        format!("{}/.cargo/registry/src/x/y.rs", self.s.home().display())
    }
}

#[cfg(target_os = "macos")]
fn said(run: &std::process::Output) -> String {
    String::from_utf8_lossy(&run.stderr).into_owned()
}

#[cfg(target_os = "macos")]
#[test]
fn each_edition_builds_with_the_remaps_of_this_checkout() {
    let checkout = prw_types::hostpath::HostPath::canonical(&repo()).unwrap();
    for edition in [vec![], vec!["--plus"], vec!["--dev"]] {
        let build = Build::new();
        let run = build.run(&edition, "", "");
        assert!(run.status.success(), "{edition:?}: {}", said(&run));
        let flags = fs::read_to_string(&build.flags).unwrap();
        for remap in [
            format!("--remap-path-prefix={}=/pr-watch", checkout.display()),
            format!(
                "--remap-path-prefix={}/.cargo=/cargo",
                build.s.home().display()
            ),
            format!(
                "--remap-path-prefix={}/.rustup=/rustup",
                build.s.home().display()
            ),
            format!("-ffile-prefix-map={}=/pr-watch", checkout.display()),
            format!(
                "-ffile-prefix-map={}/.cargo=/cargo",
                build.s.home().display()
            ),
        ] {
            assert!(flags.contains(&remap), "{edition:?}: {flags} lacks {remap}");
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn default_build_is_reviews_only_and_plus_builds_pr_watch_plus() {
    let base = Build::new();
    let run = base.run(&[], "", "");
    assert!(run.status.success(), "{}", said(&run));
    let args = fs::read_to_string(&base.args).unwrap();
    assert!(
        args.contains("--no-default-features"),
        "default build should pass --no-default-features: {args}"
    );
    assert!(base.out.join("PR Watch.app").exists());

    let plus = Build::new();
    let run = plus.run(&["--plus"], "", "");
    assert!(run.status.success(), "{}", said(&run));
    let args = fs::read_to_string(&plus.args).unwrap();
    assert!(
        !args.contains("--no-default-features") && !args.contains("--features dev"),
        "--plus build should use default plus features: {args}"
    );
    assert!(plus.out.join("PR Watch Plus.app").exists());

    let dev = Build::new();
    let run = dev.run(&["--dev"], "", "");
    assert!(run.status.success(), "{}", said(&run));
    let args = fs::read_to_string(&dev.args).unwrap();
    assert!(
        args.contains("--features dev"),
        "--dev build should pass --features dev: {args}"
    );
    assert!(dev.out.join("PR Watch (Dev).app").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn a_program_that_holds_a_home_folder_path_stops_the_build() {
    let build = Build::new();
    let leak = build.home_path();
    let run = build.run(&[], "binary", &leak);
    assert!(!run.status.success(), "the build passed with a path in it");
    let said = said(&run);
    assert!(
        said.contains("ticket-workflow") && said.contains("holds a home folder path"),
        "{said}"
    );
    assert!(
        !build.out.join("PR Watch.app").exists(),
        "an app was packed"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_symbols_folder_that_holds_a_home_folder_path_stops_the_build() {
    let build = Build::new();
    let user = Command::new("id").arg("-un").output().expect("id runs");
    let user = String::from_utf8(user.stdout).unwrap();
    let leak = format!("/Users/{}/.cargo/registry/src/x/y.rs", user.trim());
    let run = build.run(&[], "symbols", &leak);
    assert!(!run.status.success(), "the build passed with a path in it");
    let said = said(&run);
    assert!(
        said.contains("pr-watch.dSYM") && said.contains("holds a home folder path"),
        "{said}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_sample_path_of_somebody_else_does_not_stop_the_build() {
    let build = Build::new();
    let run = build.run(&[], "symbols", "/Users/nobody/.cargo/registry/src/x/y.rs");
    assert!(run.status.success(), "{}", said(&run));
    assert!(build.out.join("PR Watch.app").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn the_check_reads_the_app_and_its_symbols_only() {
    let build = Build::new();
    let older = build.out.join("older");
    fs::create_dir_all(&older).unwrap();
    fs::write(older.join("notes.txt"), build.home_path()).unwrap();
    let run = build.run(&[], "", "");
    assert!(run.status.success(), "{}", said(&run));
    assert!(build.out.join("PR Watch.app").exists());
    assert!(build.out.join("pr-watch-v9.9.9.dSYM.zip").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn a_tar_that_still_writes_when_its_reader_has_left_does_not_stop_the_build() {
    let build = Build::new();
    fs::create_dir_all(build.s.bin()).unwrap();
    let slow = build.s.bin().join("tar");
    fs::write(
        &slow,
        "#!/bin/bash\n/usr/bin/tar \"$@\" || exit\ncase \" $* \" in *' -cf - '*) sleep 0.3; head -c 200000 /dev/zero ;; esac\n",
    )
    .unwrap();
    fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let run = build.run(&[], "", "");
    assert!(run.status.success(), "{}", said(&run));
    let carried = build.out.join("PR Watch.app/Contents/Resources/pr-watch");
    assert!(carried.join("CHANGELOG.md").exists());
    assert!(carried.join("skills-prw").is_dir());
}

#[cfg(target_os = "macos")]
#[test]
fn the_symbols_ship_without_the_relocations_that_name_the_build_folder() {
    let build = Build::new();
    let run = build.run(&[], "", "");
    assert!(run.status.success(), "{}", said(&run));
    let zip = fs::File::open(build.out.join("pr-watch-v9.9.9.dSYM.zip")).unwrap();
    let mut archive = zip::ZipArchive::new(zip).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|at| archive.by_index(at).unwrap().name().unwrap().to_string())
        .collect();
    assert!(
        names
            .iter()
            .any(|name| name.contains("Resources/DWARF/pr-watch")),
        "{names:?}"
    );
    assert!(
        names.iter().all(|name| !name.contains("Relocations")),
        "{names:?}"
    );
}

fn bash() -> PathBuf {
    #[cfg(windows)]
    {
        for candidate in [
            Path::new(r"C:\Program Files\Git\bin\bash.exe"),
            Path::new(r"C:\Program Files\Git\usr\bin\bash.exe"),
        ] {
            if candidate.is_file() {
                return candidate.to_path_buf();
            }
        }
    }
    PathBuf::from("bash")
}

fn release_list() -> String {
    let listed = Command::new(bash())
        .arg("bin/build-app.sh")
        .arg("--list")
        .current_dir(repo())
        .output()
        .expect("build-app.sh runs");
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    String::from_utf8(listed.stdout).unwrap()
}

#[test]
fn the_release_carries_no_ticket_board() {
    let listed = release_list();
    let board: Vec<&str> = listed
        .lines()
        .filter(|file| file.starts_with("plugins/") || file.starts_with(".claude-plugin"))
        .collect();
    assert!(
        board.is_empty(),
        "the release would carry the board: {board:?}"
    );
}

#[test]
fn the_app_carries_both_licence_files() {
    let files = release_list();
    let files: Vec<&str> = files.lines().collect();
    for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
        assert!(files.contains(&licence), "the app would lack {licence}");
    }
}

#[test]
fn the_app_the_script_builds_holds_no_script() {
    let files = release_list();
    let files: Vec<&str> = files.lines().collect();
    let scripts: Vec<&&str> = files
        .iter()
        .filter(|file| {
            std::path::Path::new(file)
                .extension()
                .is_some_and(|e| e == "sh" || e == "py")
        })
        .collect();
    assert!(
        scripts.is_empty(),
        "the app would carry scripts: {scripts:?}"
    );
    for needed in ["skills-prw/prw-pr-review/SKILL.md", "CHANGELOG.md"] {
        assert!(files.contains(&needed), "the app would lack {needed}");
    }
    assert!(
        files.iter().any(|file| file.starts_with("changelog/v1.")),
        "the app would carry no release file of changelog/"
    );
    for gone in [
        "bin/prwatch.py",
        "dashboard/server.py",
        "install.sh",
        "launchd/pr-watch.plist.template",
    ] {
        assert!(!files.contains(&gone), "the app would still carry {gone}");
    }
    let page: Vec<&&str> = files
        .iter()
        .filter(|file| file.starts_with("dashboard/"))
        .collect();
    assert!(
        page.is_empty(),
        "the app would carry the web page: {page:?}"
    );
    assert!(
        !files
            .iter()
            .any(|file| file.starts_with("skills/") || file.starts_with("bin/")),
        "the old skills or bin/ would ship"
    );
}
