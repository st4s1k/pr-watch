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

#[test]
fn changelog_keeps_a_line_theirs_adds_under_a_title_base_has_next_to_a_new_section_of_ours() {
    let base = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n\n## v1.0.0\n\n- x\n";
    let ours = "# Changelog\n\n## Unreleased\n\n### Fresh\n\n- new\n\n### Guard\n\n- one\n\n## v1.0.0\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- two\n\n## v1.0.0\n\n- x\n";
    let merged = MergeDriver::changelog_merge(base, ours, theirs).unwrap();
    assert_eq!(
        merged,
        "# Changelog\n\n## Unreleased\n\n### Fresh\n\n- new\n\n### Guard\n\n- one\n- two\n\n## v1.0.0\n\n- x\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(base, &merged, theirs).unwrap(),
        merged
    );
}

#[test]
fn changelog_stops_naming_the_section_both_sides_changed_in_different_ways() {
    let base = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n\n## v1.0.0\n\n- x\n";
    let ours =
        "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- from main\n\n## v1.0.0\n\n- x\n";
    let theirs =
        "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- from item\n\n## v1.0.0\n\n- x\n";
    let why = MergeDriver::changelog_merge(base, ours, theirs).unwrap_err();
    assert!(why.to_string().contains("### Guard"), "{why}");
}

#[test]
fn changelog_keeps_the_lines_of_both_sides_when_both_add_the_same_new_title() {
    let base = "## Unreleased\n\n## 1.0.0\n\n- old\n";
    let ours = "## Unreleased\n\n### T\n\n- a\n\n## 1.0.0\n\n- old\n";
    let theirs = "## Unreleased\n\n### T\n\n- b\n\n## 1.0.0\n\n- old\n";
    let merged = MergeDriver::changelog_merge(base, ours, theirs).unwrap();
    assert_eq!(
        merged,
        "## Unreleased\n\n### T\n\n- a\n- b\n\n## 1.0.0\n\n- old\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(base, &merged, theirs).unwrap(),
        merged
    );
}

#[test]
fn changelog_keeps_each_sides_other_new_section_next_to_the_title_both_add() {
    let base = "## Unreleased\n\n## 1.0.0\n\n- old\n";
    let ours = "## Unreleased\n\n### Main only\n\n- m\n\n### T\n\n- a\n\n## 1.0.0\n\n- old\n";
    let theirs = "## Unreleased\n\n### T\n\n- b\n\n### Item only\n\n- i\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, ours, theirs).unwrap(),
        "## Unreleased\n\n### Item only\n\n- i\n\n### Main only\n\n- m\n\n### T\n\n- a\n- b\n\n## 1.0.0\n\n- old\n"
    );
}

#[test]
fn changelog_takes_ours_as_it_is_when_both_add_the_same_section() {
    let base = "## Unreleased\n\n## 1.0.0\n\n- old\n";
    let both = "## Unreleased\n\n### T\n\n- a\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, both, both).unwrap(),
        both
    );
}

#[test]
fn changelog_skips_a_new_section_of_theirs_whose_title_ours_has_released() {
    let base = "## Unreleased\n\n## 1.0.0\n\n- old\n";
    let ours = "## Unreleased\n\n## 1.0.0\n\n### T\n\n- a\n\n- old\n";
    let theirs = "## Unreleased\n\n### T\n\n- b\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, ours, theirs).unwrap(),
        ours
    );
}

#[test]
fn changelog_release_keeps_the_lines_main_added_after_the_cut_under_the_same_title() {
    let base = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n\n### Other\n\n- o\n\n## 2026-01\n\n- x\n";
    let main = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- late\n\n### Other\n\n- o\n\n## 2026-01\n\n- x\n";
    let release = "# Changelog\n\n## 2026-12\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-12-05 · Guard; Other\n\n## 2026-01\n\n- x\n";
    let merged = MergeDriver::changelog_merge(base, main, release).unwrap();
    assert_eq!(
        merged,
        "# Changelog\n\n## Unreleased\n\n### Guard\n\n- late\n\n## 2026-12\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-12-05 · Guard; Other\n\n## 2026-01\n\n- x\n"
    );
}

#[test]
fn changelog_keeps_one_title_with_every_line_when_both_add_it_and_theirs_holds_it_twice() {
    let base = "## Unreleased\n\n## 1.0.0\n\n- old\n";
    let ours = "## Unreleased\n\n### Fixed\n\n- a\n\n## 1.0.0\n\n- old\n";
    let theirs = "## Unreleased\n\n### Fixed\n\n- b\n\n### Other\n\n- o\n\n### Fixed\n\n- c\n\n## 1.0.0\n\n- old\n";
    let merged = MergeDriver::changelog_merge(base, ours, theirs).unwrap();
    assert_eq!(
        merged,
        "## Unreleased\n\n### Other\n\n- o\n\n### Fixed\n\n- a\n- b\n- c\n\n## 1.0.0\n\n- old\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(base, &merged, theirs).unwrap(),
        merged
    );
}

#[test]
fn changelog_takes_every_line_of_a_title_theirs_holds_twice_where_ours_left_it_as_base_had_it() {
    let base = "## Unreleased\n\n### Fixed\n\n- a\n\n## 1.0.0\n\n- old\n";
    let theirs =
        "## Unreleased\n\n### Fixed\n\n- a\n- b\n\n### Fixed\n\n- c\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, base, theirs).unwrap(),
        "## Unreleased\n\n### Fixed\n\n- a\n- b\n- c\n\n## 1.0.0\n\n- old\n"
    );
}

#[test]
fn changelog_adds_a_title_theirs_holds_twice_once_with_every_line() {
    let base = "## Unreleased\n\n### Kept\n\n- k\n\n## 1.0.0\n\n- old\n";
    let theirs = "## Unreleased\n\n### Fixed\n\n- b\n\n### Kept\n\n- k\n\n### Fixed\n\n- c\n- b\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, base, theirs).unwrap(),
        "## Unreleased\n\n### Fixed\n\n- b\n- c\n\n### Kept\n\n- k\n\n## 1.0.0\n\n- old\n"
    );
}

#[test]
fn changelog_merges_a_title_theirs_holds_twice_with_a_wide_character_where_the_old_cut_fell() {
    let base = "## Unreleased\n\n### Fixed\n\n- abc\n\n## 1.0.0\n\n- old\n";
    let theirs = "## Unreleased\n\n### Fixed\n\n- abcdé\n\n### Fixed\n\n- c\n\n## 1.0.0\n\n- old\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, base, theirs).unwrap(),
        "## Unreleased\n\n### Fixed\n\n- abcdé\n- c\n\n## 1.0.0\n\n- old\n"
    );
}

#[test]
fn changelog_drops_an_entry_theirs_took_out_while_keeping_a_newer_entry_of_ours() {
    let base = "# Changelog\n\n## Unreleased\n\n### Drop me\n\n- old\n\n## 2026-01\n\n- x\n";
    let ours = "# Changelog\n\n## Unreleased\n\n### Newer\n\n- new\n\n### Drop me\n\n- old\n\n## 2026-01\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n## 2026-01\n\n- x\n";
    let merged = MergeDriver::changelog_merge(base, ours, theirs).unwrap();
    assert_eq!(
        merged,
        "# Changelog\n\n## Unreleased\n\n### Newer\n\n- new\n\n## 2026-01\n\n- x\n"
    );
    assert_eq!(
        MergeDriver::changelog_merge(base, &merged, theirs).unwrap(),
        merged
    );
}

#[test]
fn changelog_replaces_the_old_title_when_theirs_gives_an_entry_a_new_title() {
    let base = "# Changelog\n\n## Unreleased\n\n### Old title\n\n- one\n\n## 2026-01\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n### New title\n\n- one\n\n## 2026-01\n\n- x\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, base, theirs).unwrap(),
        "# Changelog\n\n## Unreleased\n\n### New title\n\n- one\n\n## 2026-01\n\n- x\n"
    );
}

#[test]
fn changelog_refuses_when_theirs_takes_out_an_entry_ours_changed() {
    let base = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n\n## 2026-01\n\n- x\n";
    let ours = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- two\n\n## 2026-01\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n## 2026-01\n\n- x\n";
    let why = MergeDriver::changelog_merge(base, ours, theirs).unwrap_err();
    assert!(why.to_string().contains("### Guard"), "{why}");
}

#[test]
fn changelog_refuses_when_theirs_takes_out_a_line_ours_still_has_in_a_changed_entry() {
    let base = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- two\n\n## 2026-01\n\n- x\n";
    let ours =
        "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- two\n- three\n\n## 2026-01\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n\n## 2026-01\n\n- x\n";
    let why = MergeDriver::changelog_merge(base, ours, theirs).unwrap_err();
    assert!(why.to_string().contains("### Guard"), "{why}");

    let ours_agreed =
        "# Changelog\n\n## Unreleased\n\n### Guard\n\n- one\n- three\n\n## 2026-01\n\n- x\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, ours_agreed, theirs).unwrap(),
        ours_agreed
    );
}

#[test]
fn changelog_keeps_base_entry_in_ours_when_theirs_cut_a_release_and_added_a_new_entry() {
    let base = "# Changelog\n\n## Unreleased\n\n### Shipped\n\n- s\n\n## 2026-01\n\n- x\n";
    let theirs = "# Changelog\n\n## Unreleased\n\n### After cut\n\n- a\n\n## 2026-12\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-12-05 · Shipped\n\n## 2026-01\n\n- x\n";
    assert_eq!(
        MergeDriver::changelog_merge(base, base, theirs).unwrap(),
        "# Changelog\n\n## Unreleased\n\n### After cut\n\n- a\n\n### Shipped\n\n- s\n\n## 2026-01\n\n- x\n"
    );
}
