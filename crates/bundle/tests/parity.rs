#![cfg(unix)]

use prw_bundle::{BuildEnv, BuildRequest, CargoCall, CargoPlan, ReleaseFiles};
use std::fs;
use std::os::unix::fs::PermissionsExt;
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
            "prw-bundle-parity-{tag}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct LoggedCall {
    args: Vec<String>,
    rustflags: String,
    cflags: String,
    cargo_encoded_rustflags: Option<String>,
    prw_built_for: String,
    cargo_target_dir: PathBuf,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn write_fake_cargo(script_path: &Path, log_path: &Path) {
    let body = format!(
        "#!/bin/bash\n{{\n  printf 'CALL\\n'\n  printf 'RUSTFLAGS=%s\\n' \"${{RUSTFLAGS:-}}\"\n  printf 'CFLAGS=%s\\n' \"${{CFLAGS:-}}\"\n  if [ \"${{CARGO_ENCODED_RUSTFLAGS+x}}\" = x ]; then\n    printf 'CARGO_ENCODED_RUSTFLAGS=SET:%s\\n' \"$CARGO_ENCODED_RUSTFLAGS\"\n  else\n    printf 'CARGO_ENCODED_RUSTFLAGS=UNSET\\n'\n  fi\n  printf 'PRW_BUILT_FOR=%s\\n' \"${{PRW_BUILT_FOR:-}}\"\n  printf 'CARGO_TARGET_DIR=%s\\n' \"${{CARGO_TARGET_DIR:-}}\"\n  for a in \"$@\"; do\n    printf 'ARG=%s\\n' \"$a\"\n  done\n  printf 'END\\n'\n}} >> '{}'\nexit 0\n",
        log_path.display()
    );
    fs::write(script_path, body).unwrap();
    let mut perms = fs::metadata(script_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(script_path, perms).unwrap();
}

fn parse_logged_calls(raw: &str) -> Vec<LoggedCall> {
    let mut calls = Vec::new();
    let mut in_call = false;
    let mut args = Vec::new();
    let mut rustflags = String::new();
    let mut cflags = String::new();
    let mut cargo_encoded_rustflags = None;
    let mut prw_built_for = String::new();
    let mut cargo_target_dir = PathBuf::new();

    for line in raw.lines() {
        if line == "CALL" {
            in_call = true;
            args.clear();
            rustflags.clear();
            cflags.clear();
            cargo_encoded_rustflags = None;
            prw_built_for.clear();
            cargo_target_dir.clear();
        } else if line == "END" && in_call {
            calls.push(LoggedCall {
                args: std::mem::take(&mut args),
                rustflags: std::mem::take(&mut rustflags),
                cflags: std::mem::take(&mut cflags),
                cargo_encoded_rustflags: cargo_encoded_rustflags.take(),
                prw_built_for: std::mem::take(&mut prw_built_for),
                cargo_target_dir: std::mem::take(&mut cargo_target_dir),
            });
            in_call = false;
        } else if let Some(val) = line.strip_prefix("RUSTFLAGS=") {
            rustflags = val.to_string();
        } else if let Some(val) = line.strip_prefix("CFLAGS=") {
            cflags = val.to_string();
        } else if let Some(val) = line.strip_prefix("CARGO_ENCODED_RUSTFLAGS=SET:") {
            cargo_encoded_rustflags = Some(val.to_string());
        } else if line == "CARGO_ENCODED_RUSTFLAGS=UNSET" {
            cargo_encoded_rustflags = None;
        } else if let Some(val) = line.strip_prefix("PRW_BUILT_FOR=") {
            prw_built_for = val.to_string();
        } else if let Some(val) = line.strip_prefix("CARGO_TARGET_DIR=") {
            cargo_target_dir = PathBuf::from(val);
        } else if let Some(val) = line.strip_prefix("ARG=") {
            args.push(val.to_string());
        }
    }
    calls
}

fn assert_calls_equal(label: &str, script_calls: &[LoggedCall], rust_calls: &[CargoCall]) {
    assert_eq!(
        script_calls.len(),
        rust_calls.len(),
        "{label}: call count differs (script {}, rust {})",
        script_calls.len(),
        rust_calls.len()
    );
    for (idx, (sc, rc)) in script_calls.iter().zip(rust_calls.iter()).enumerate() {
        assert_eq!(sc.args, rc.args, "{label} call {idx}: args");
        assert_eq!(sc.rustflags, rc.rustflags, "{label} call {idx}: RUSTFLAGS");
        assert_eq!(sc.cflags, rc.cflags, "{label} call {idx}: CFLAGS");
        assert_eq!(
            sc.cargo_encoded_rustflags, rc.cargo_encoded_rustflags,
            "{label} call {idx}: CARGO_ENCODED_RUSTFLAGS"
        );
        assert_eq!(
            sc.prw_built_for, rc.prw_built_for,
            "{label} call {idx}: PRW_BUILT_FOR"
        );
        assert_eq!(
            sc.cargo_target_dir, rc.cargo_target_dir,
            "{label} call {idx}: CARGO_TARGET_DIR"
        );
    }
}

fn host_uname_m() -> String {
    let out = Command::new("uname").arg("-m").output().unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn list_matches_build_app_script() {
    let repo = repo_root();
    let script = repo.join("bin/build-app.sh");
    let script_out = Command::new("/bin/bash")
        .arg(&script)
        .arg("--list")
        .output()
        .unwrap();
    assert!(
        script_out.status.success(),
        "script --list failed: {}",
        String::from_utf8_lossy(&script_out.stderr)
    );
    let mut script_lines: Vec<String> = String::from_utf8_lossy(&script_out.stdout)
        .lines()
        .map(String::from)
        .collect();
    script_lines.sort();

    let bin_out = Command::new(env!("CARGO_BIN_EXE_prw-bundle"))
        .arg("--list")
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        bin_out.status.success(),
        "prw-bundle --list failed: {}",
        String::from_utf8_lossy(&bin_out.stderr)
    );
    let mut bin_lines: Vec<String> = String::from_utf8_lossy(&bin_out.stdout)
        .lines()
        .map(String::from)
        .collect();
    bin_lines.sort();

    let mut lib_lines = ReleaseFiles::in_repo(&repo).unwrap().paths().to_vec();
    lib_lines.sort();

    assert_ne!(script_lines.len(), 0);
    assert_eq!(bin_lines, script_lines);
    assert_eq!(lib_lines, script_lines);
}

#[test]
fn cargo_calls_and_env_match_build_app_script() {
    let repo = repo_root();
    let script = repo.join("bin/build-app.sh");
    let tmp = TempDir::new("cargo");
    let fake_cargo = tmp.path().join("fake-cargo");
    let log_file = tmp.path().join("cargo.log");
    write_fake_cargo(&fake_cargo, &log_file);

    let fake_home = tmp.path().join("home");
    let fake_cargo_home = tmp.path().join("cargo-home");
    let fake_rustup_home = tmp.path().join("rustup-home");
    let fake_target = tmp.path().join("target");
    let fake_out = tmp.path().join("out");
    let fake_link = tmp.path().join("X.app");
    fs::create_dir_all(&fake_home).unwrap();

    let uname_m = host_uname_m();
    let supports_link_on_host = uname_m == "arm64" || uname_m == "x86_64";

    let mut modes: Vec<(&str, Vec<String>)> = vec![
        ("plain", vec![]),
        ("plus", vec!["--plus".into()]),
        ("dev", vec!["--dev".into()]),
    ];
    if supports_link_on_host {
        modes.push((
            "link",
            vec!["--link".into(), fake_link.display().to_string()],
        ));
    }

    let arch_cases: [(&str, &str); 2] = [("arm64", "arm64"), ("both", "arm64 x86_64")];
    let env_cases: [(&str, bool); 2] = [("clean-env", false), ("custom-env", true)];

    let mut compared = 0usize;

    for (mode_name, mode_args) in &modes {
        for (arch_name, arch_val) in &arch_cases {
            for (env_name, with_flags) in &env_cases {
                let label = format!("{mode_name}/{arch_name}/{env_name}");
                let _ = fs::remove_file(&log_file);

                let mut args: Vec<String> = mode_args.clone();
                args.extend([
                    "--version".into(),
                    "v1.2.3".into(),
                    "--arch".into(),
                    (*arch_val).into(),
                    "--no-dmg".into(),
                    "--out".into(),
                    fake_out.display().to_string(),
                ]);

                let mut cmd = Command::new("/bin/bash");
                cmd.arg(&script)
                    .args(&args)
                    .env("CARGO", &fake_cargo)
                    .env("HOME", &fake_home)
                    .env("CARGO_HOME", &fake_cargo_home)
                    .env("RUSTUP_HOME", &fake_rustup_home)
                    .env("CARGO_TARGET_DIR", &fake_target)
                    .env_remove("RUSTFLAGS")
                    .env_remove("CFLAGS")
                    .env_remove("CARGO_ENCODED_RUSTFLAGS");

                let (rustflags, cflags, encoded) = if *with_flags {
                    let rf = "-C debuginfo=0".to_string();
                    let cf = "-O2".to_string();
                    let enc = "-C\x1ftarget-cpu=native".to_string();
                    cmd.env("RUSTFLAGS", &rf)
                        .env("CFLAGS", &cf)
                        .env("CARGO_ENCODED_RUSTFLAGS", &enc);
                    (Some(rf), Some(cf), Some(enc))
                } else {
                    (None, None, None)
                };

                let out = cmd.output().unwrap();
                let raw_log = fs::read_to_string(&log_file).unwrap_or_else(|e| {
                    panic!(
                        "{label}: fake cargo never ran ({e})\nstderr:\n{}",
                        String::from_utf8_lossy(&out.stderr)
                    )
                });
                let script_calls = parse_logged_calls(&raw_log);
                assert!(
                    !script_calls.is_empty(),
                    "{label}: no cargo call logged\nstderr:\n{}",
                    String::from_utf8_lossy(&out.stderr)
                );

                let request = BuildRequest::parse(args).unwrap();
                let build_env = BuildEnv {
                    home: fake_home.clone(),
                    cargo_home: Some(fake_cargo_home.clone()),
                    rustup_home: Some(fake_rustup_home.clone()),
                    cargo_target_dir: Some(fake_target.clone()),
                    rustflags,
                    cflags,
                    cargo_encoded_rustflags: encoded,
                    pr_watch_config: None,
                };
                let built_for = CargoPlan::built_for(&repo, request.link.is_some());
                let rust_plan =
                    CargoPlan::for_request(&request, &repo, &build_env, &built_for).unwrap();

                assert_calls_equal(&label, &script_calls, &rust_plan.calls);
                compared += 1;
            }
        }
    }

    let expected = if supports_link_on_host { 16 } else { 12 };
    assert_eq!(compared, expected);
}
