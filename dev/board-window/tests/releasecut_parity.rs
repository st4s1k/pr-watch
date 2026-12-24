use prw_dev::cmds::releasecut::ReleaseCut;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn script_path() -> PathBuf {
    repo_root().join("bin/release.sh")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("releasecut-parity-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct ScriptCut {
    changelog: Vec<u8>,
    release_file: Vec<u8>,
    notes: Vec<u8>,
}

fn run_script_cut(dir: &Path, changelog: &str, version: &str, day: &str) -> ScriptCut {
    fs::write(dir.join("CHANGELOG.md"), changelog).unwrap();
    let script = script_path();
    let cmd = format!(
        "set -euo pipefail\n\
         VERSION={version:?}\n\
         fail() {{ echo \"$*\" >&2; exit 1; }}\n\
         date() {{ echo {day:?}; }}\n\
         eval \"$(sed -n '/^unreleased()/,/^}}/p' \"$1\")\"\n\
         eval \"$(sed -n '/^cut_section()/,/^}}/p' \"$1\")\"\n\
         unreleased > notes.out\n\
         cut_section\n"
    );
    let out = Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .arg("releasecut-parity")
        .arg(&script)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    ScriptCut {
        changelog: fs::read(dir.join("CHANGELOG.md")).unwrap(),
        release_file: fs::read(dir.join(format!("changelog/{version}.md"))).unwrap(),
        notes: fs::read(dir.join("notes.out")).unwrap(),
    }
}

fn run_script_unreleased_err(dir: &Path, changelog: &str) -> String {
    fs::write(dir.join("CHANGELOG.md"), changelog).unwrap();
    let script = script_path();
    let cmd = "set -euo pipefail\n\
         fail() { echo \"$*\" >&2; exit 1; }\n\
         eval \"$(sed -n '/^unreleased()/,/^}/p' \"$1\")\"\n\
         unreleased\n";
    let out = Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .arg("releasecut-parity")
        .arg(&script)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(!out.status.success(), "expected script unreleased to fail");
    String::from_utf8_lossy(&out.stderr).trim().to_string()
}

fn assert_cut_parity(name: &str, changelog: &str) {
    let version = "v1.999.0";
    let day = "2026-12-22";
    let dir = temp_dir(name);
    let expected = run_script_cut(&dir, changelog, version, day);
    let actual = ReleaseCut::cut(changelog, version, day).unwrap();
    assert_eq!(
        actual.changelog.as_bytes(),
        expected.changelog.as_slice(),
        "{name}: CHANGELOG.md mismatch"
    );
    assert_eq!(
        actual.release_file.as_bytes(),
        expected.release_file.as_slice(),
        "{name}: changelog/<version>.md mismatch"
    );
    assert_eq!(
        actual.notes.as_bytes(),
        expected.notes.as_slice(),
        "{name}: notes mismatch"
    );
}

#[test]
fn parity_with_script_on_all_changelog_fixtures() {
    let real_changelog = fs::read_to_string(repo_root().join("CHANGELOG.md")).unwrap();
    let repo_with_unreleased = if real_changelog
        .lines()
        .find(|l| l.starts_with("## "))
        .is_some_and(|l| l.trim_end() == "## Unreleased")
    {
        real_changelog
    } else if let Some(pos) = real_changelog.find("\n## ") {
        format!(
            "{}\n## Unreleased\n\n### Synthetic change\n\n- **Added** Something.\n{}",
            &real_changelog[..pos],
            &real_changelog[pos..]
        )
    } else {
        format!(
            "{real_changelog}\n## Unreleased\n\n### Synthetic change\n\n- **Added** Something.\n"
        )
    };

    let fixtures: [(&str, &str); 8] = [
        ("repo-own", &repo_with_unreleased),
        (
            "same-month",
            "# Changelog\n\n## Unreleased\n\n### First\n\n- **Added** A.\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-01 · Old\n",
        ),
        (
            "another-month",
            "# Changelog\n\n## Unreleased\n\n### First\n\n- **Added** A.\n\n## 2026-11\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-11-30 · Old\n",
        ),
        (
            "no-next-heading",
            "# Changelog\n\n## Unreleased\n\n### First\n\n- **Added** A.\n",
        ),
        (
            "title-with-backslash",
            "# Changelog\n\n## Unreleased\n\n### Keep \\ backslash \\\\ here\n\n- **Fixed** Escapes.\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-01 · Old\n",
        ),
        (
            "no-title",
            "# Changelog\n\n## Unreleased\n\n- **Fixed** Plain bullet.\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-01 · Old\n",
        ),
        (
            "blank-lines-both-ends",
            "# Changelog\n\n## Unreleased\n\n\n\n### Spaced\n\n- **Changed** Padding.\n\n\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-01 · Old\n",
        ),
        (
            "h3-in-older-month",
            "# Changelog\n\n## Unreleased\n\n### New one\n\n- **Added** New.\n\n## 2026-11\n\n### Old heading\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-11-01 · Old\n",
        ),
    ];

    for (name, text) in fixtures {
        assert_cut_parity(name, text);
    }
}

#[test]
fn parity_with_script_on_unreleased_refusals() {
    let missing =
        "# Changelog\n\n## 2026-12\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-12-01 · Old\n";
    let script_missing = run_script_unreleased_err(&temp_dir("refusal-missing"), missing);
    let rust_missing = ReleaseCut::cut(missing, "v1.2.0", "2026-12-22")
        .unwrap_err()
        .to_string();
    assert_eq!(rust_missing, script_missing);

    let empty = "# Changelog\n\n## Unreleased\n\n   \n\n## 2026-12\n";
    let script_empty = run_script_unreleased_err(&temp_dir("refusal-empty"), empty);
    let rust_empty = ReleaseCut::cut(empty, "v1.2.0", "2026-12-22")
        .unwrap_err()
        .to_string();
    assert_eq!(rust_empty, script_empty);
}

#[test]
fn parity_with_script_on_version_order() {
    let script = script_path();
    let cmd = "set -euo pipefail\n\
         eval \"$(sed -n '/^version_key()/,/^}/p' \"$1\")\"\n\
         [[ \"$(version_key v1.10.0)\" > \"$(version_key v1.9.0)\" ]]\n\
         printf '%s\\n' v1.9.0 v1.10.0 v1.2.0 \
           | awk -F'[v.]' '/^v[0-9]+\\.[0-9]+\\.[0-9]+$/ { printf \"%06d%06d%06d %s\\n\", $2, $3, $4, $0 }' \
           | sort -u | tail -n 1 | cut -d' ' -f2\n";
    let out = Command::new("bash")
        .arg("-c")
        .arg(cmd)
        .arg("releasecut-parity")
        .arg(&script)
        .output()
        .unwrap();
    assert!(out.status.success());
    let script_newest = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(script_newest, "v1.10.0");

    let empty: [&str; 0] = [];
    assert!(ReleaseCut::check_version("v1.9.0", &["v1.9.0", "v1.10.0", "v1.2.0"], &empty).is_err());
    assert_eq!(
        ReleaseCut::check_version("v1.10.1", &["v1.9.0", "v1.10.0", "v1.2.0"], &empty),
        Ok(())
    );
    let err = ReleaseCut::check_version("v1.9.1", &["v1.9.0", "v1.10.0", "v1.2.0"], &empty)
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        format!("v1.9.1 is not newer than {script_newest}, the newest release")
    );
}
