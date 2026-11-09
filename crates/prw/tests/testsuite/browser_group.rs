//! Every page test module (one that starts headless Chrome) must be in the browser group of
//! `.config/nextest.toml`, or it runs without the Chrome cap and the longer time limit and fails under load.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn page_modules() -> BTreeSet<String> {
    let dir = root().join("crates/prw/tests/testsuite");
    fs::read_dir(dir)
        .expect("testsuite folder reads")
        .map(|entry| entry.expect("entry reads").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .filter(|path| path.file_stem().is_some_and(|stem| stem != "browser_group"))
        .filter(|path| fs::read_to_string(path).is_ok_and(|text| text.contains("browser::")))
        .map(|path| {
            path.file_stem()
                .expect("file has a name")
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn grouped() -> BTreeSet<String> {
    let text = fs::read_to_string(root().join(".config/nextest.toml")).expect("nextest.toml reads");
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains("test-group = 'browser'"))
        .expect("the browser group is set");
    let filter = lines[at - 1];
    let start = filter.find("test(/^(").expect("the filter lists modules") + "test(/^(".len();
    let end = filter.find(")::/)").expect("the filter ends its list");
    filter[start..end].split('|').map(str::to_string).collect()
}

#[test]
fn every_page_test_module_runs_in_the_browser_group() {
    let (pages, group) = (page_modules(), grouped());
    let missing: Vec<_> = pages.difference(&group).collect();
    let extra: Vec<_> = group.difference(&pages).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "page test modules missing from the browser group: {missing:?}; listed but not page tests: {extra:?}; \
         add it to the browser filter in .config/nextest.toml"
    );
}
