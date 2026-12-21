use crate::common;
use regex::Regex;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn expected_day() -> Value {
    let mut read = common::Case::new("day").read();
    prw_dev::chart::Chart::fill_in(
        &mut read,
        &jiff::tz::TimeZone::get("Europe/Athens").expect("the zone"),
    );
    read
}

fn walk_roots(value: Value, pattern: &Regex) -> Value {
    match value {
        Value::String(s) => Value::String(pattern.replace_all(&s, "<ROOT>").into_owned()),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|v| walk_roots(v, pattern)).collect())
        }
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, v)| (k, walk_roots(v, pattern)))
                .collect(),
        ),
        other => other,
    }
}

fn normalize_roots(value: Value) -> Value {
    let pattern =
        Regex::new(r"[^\s\x22]+/(?:tools-progress-day-\d+-\d+|prw-day-repo-\d+)").unwrap();
    walk_roots(value, &pattern)
}

#[test]
fn saved_reads_env_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("dayfixture-env-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("custom.json");
    let custom = json!({ "sentinel": "from-env-file", "n": 42 });
    fs::write(&file, custom.to_string()).unwrap();

    let loaded = common::load_saved(Some(&file));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(loaded, custom);
}

#[test]
fn saved_falls_back_when_unset() {
    assert_eq!(
        normalize_roots(common::load_saved(None)),
        normalize_roots(expected_day())
    );
}

#[test]
fn setup_binary_writes_valid_day_fixture() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("dayfixture-bin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let env_file = dir.join("nextest.env");

    let out = Command::new(env!("CARGO_BIN_EXE_dev-day-fixture"))
        .arg(&dir)
        .env("NEXTEST_ENV", &env_file)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "dev-day-fixture failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let env_text = fs::read_to_string(&env_file).unwrap();
    let fixture_path = env_text
        .lines()
        .find_map(|line| line.strip_prefix("PRW_DAY_FIXTURE="))
        .map(PathBuf::from)
        .expect("PRW_DAY_FIXTURE in NEXTEST_ENV");
    assert!(fixture_path.is_file(), "fixture file missing");

    let actual: Value = serde_json::from_str(&fs::read_to_string(&fixture_path).unwrap()).unwrap();
    let expected = expected_day();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(normalize_roots(actual), normalize_roots(expected));
}

#[test]
fn old_test_homes_are_swept_and_new_ones_kept() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("dayfixture-homes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let now = std::time::SystemTime::now();
    let hours = |n: u64| std::time::Duration::from_secs(n * 3600);
    for (name, age) in [
        ("prw-dev-old", hours(25)),
        ("prw-dev-new", hours(0)),
        ("prw-dev-hour", hours(2)),
    ] {
        let home = dir.join(name);
        fs::create_dir_all(home.join(".pr-watch-dev")).unwrap();
        fs::File::open(&home)
            .unwrap()
            .set_modified(now - age)
            .unwrap();
    }
    prw_dev::dayfixture::DayFixture::clean_stale(&dir);
    let left: Vec<bool> = ["prw-dev-old", "prw-dev-new", "prw-dev-hour"]
        .iter()
        .map(|name| dir.join(name).exists())
        .collect();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(left, [false, true, true], "old, new, two hours");
}
