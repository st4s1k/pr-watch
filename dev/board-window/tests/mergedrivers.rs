use prw_dev::cmds::mergedrivers::MergeDriver;

#[test]
fn changelog_keeps_mains_file_with_the_items_new_unreleased_sections_on_top() {
    let base = "# Changelog\n\n## v1.0.0\n\n- one\n";
    let main = "# Changelog\n\n## v1.1.0\n\n### Shipped\n\nS.\n\n## v1.0.0\n\n- one\n";
    let item = "# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n## v1.0.0\n\n- one\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, main, item).unwrap(),
        "# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n## v1.1.0\n\n### Shipped\n\nS.\n\n## v1.0.0\n\n- one\n"
    );
    let main_open = "# Changelog\n\n## Unreleased\n\n### Mine\n\nM.\n\n## v1.0.0\n\n- one\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, main_open, item).unwrap(),
        "# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n### Mine\n\nM.\n\n## v1.0.0\n\n- one\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(item, main, item).unwrap(),
        main
    );
    let held = "# Changelog\n\n## v1.1.0\n\n### New thing\n\nN.\n\n## v1.0.0\n\n- one\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, held, item).unwrap(),
        held
    );
    let twice = MergeDriver::changelog_merge(base, main, item).unwrap();
    assert_eq!(
        MergeDriver::changelog_merge(base, &twice, item).unwrap(),
        twice
    );
}

#[test]
fn changelog_keeps_theirs_release_when_ours_is_upstream_and_drops_released_headings() {
    let base = "# Changelog\n\n## Unreleased\n\n### Shipped\n\nS.\n\n## 2026-01\n\n- one\n";
    let upstream = "# Changelog\n\n## Unreleased\n\n### Shipped\n\nS.\n\n### Later fix\n\nL.\n\n## 2026-01\n\n- one\n";
    let release = "# Changelog\n\n## 2026-12\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-12-05 · Shipped\n\n## 2026-01\n\n- one\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, upstream, release).unwrap(),
        "# Changelog\n\n## Unreleased\n\n### Later fix\n\nL.\n\n## 2026-12\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-12-05 · Shipped\n\n## 2026-01\n\n- one\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(base, base, release).unwrap(),
        release
    );
}

#[test]
fn a_driver_called_without_its_three_files_exits_1_which_git_reads_as_a_conflict() {
    assert_eq!(
        MergeDriver::main("changelog-merge", &["only-one".to_string()]),
        1
    );
}
