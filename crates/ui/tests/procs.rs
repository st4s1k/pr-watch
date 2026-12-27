use prw_ui::procs::{Group, Procs};

const PS: &str = "\
  PID  %CPU    RSS UCOMM            ARGS
    1  11.8  20880 launchd          /sbin/launchd
 1176   0.0   6272 ClaudeUsageWidge /Applications/Usage for Claude.app/Contents/PlugIns/ClaudeUsageWidgetExtension.appex/Contents/MacOS/ClaudeUsageWidgetExtension -BSServiceDomains
 4661  10.0  62064 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser -prefs
 4662   5.0  67456 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser -prefs
 4663   1.0  65328 plugin-container /Applications/Firefox.app/Contents/MacOS/plugin-container.app/Contents/MacOS/plugin-container -isForBrowser -prefs
 6905   0.0  79952 Usage for Claude /Applications/Usage for Claude.app/Contents/MacOS/Usage for Claude
14818  83.9 884288 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name prw_dev --out-dir /Users/x/builds/fix-a/dev/board-window/target/debug/deps
14819  50.0 100000 rustc            /Users/x/.rustup/toolchains/stable/bin/rustc --crate-name y --out-dir /Users/x/Workspace/worktrees/fix-a/target/debug
14820   2.0  50000 cargo            /Users/x/.rustup/toolchains/stable/bin/cargo test --manifest-path=/Users/x/Workspace/worktrees/fix-b/Cargo.toml
14821   1.5   9000 cargo            /Users/x/.rustup/toolchains/stable/bin/cargo build
94024  22.2 739744 2.1.330          claude --settings /x.json --continue
94025   3.0 200000 2.1.330          claude --resume
 2043   0.2 326816 agy              /Applications/Gemini.app/Contents/Helpers/agy --hub --hub-port=49342
12962   0.0  61824 prw-dev          dev/board-window/target/release/prw-dev run watch
97138   1.0 170352 prw-dev          /Applications/PR Watch (Devboard).app/Contents/MacOS/prw-dev /Users/x/Workspace/pr-watch/dev 0,33
36608   0.5 3000000 fseventsd        /System/Library/Frameworks/CoreServices.framework/fseventsd
";

fn test_provider(name: &str) -> bool {
    name == "claude" || name == "agy"
}

fn group<'a>(all: &'a [Group], name: &str) -> &'a Group {
    all.iter()
        .find(|g| g.name == name)
        .unwrap_or_else(|| panic!("no group {name}: {all:?}"))
}

#[test]
fn a_line_gives_its_pid_cpu_memory_and_name() {
    let procs = Procs::parse(PS, test_provider);
    let all = procs.by_memory(100);
    let init = group(&all, "launchd");
    assert_eq!((init.count, init.cpu, init.rss), (1, 11.8, 20880 * 1024));
}

#[test]
fn a_name_with_spaces_stays_whole_and_a_version_name_takes_the_program_from_the_args() {
    let all = Procs::parse(PS, test_provider).by_memory(100);
    assert_eq!(group(&all, "Usage for Claude").count, 1);
    assert_eq!(group(&all, "claude").count, 2);
    assert!(all.iter().all(|g| g.name != "2.1.330"));
}

#[test]
fn the_same_program_is_one_row_with_a_count() {
    let all = Procs::parse(PS, test_provider).by_cpu(100);
    let g = group(&all, "plugin-container");
    assert_eq!(
        (g.count, g.cpu, g.rss),
        (3, 16.0, (62064 + 67456 + 65328) * 1024)
    );
}

#[test]
fn the_top_rows_are_the_most_cpu_and_the_most_memory_first() {
    let procs = Procs::parse(PS, test_provider);
    let cpu: Vec<_> = procs.by_cpu(3).into_iter().map(|g| g.name).collect();
    assert_eq!(cpu, ["rustc", "claude", "plugin-container"]);
    let mem: Vec<_> = procs.by_memory(2).into_iter().map(|g| g.name).collect();
    assert_eq!(mem, ["fseventsd", "rustc"]);
}

#[test]
fn the_total_cpu_adds_every_program() {
    let total = Procs::parse(PS, test_provider).cpu();
    assert!((total - 192.1).abs() < 0.01, "{total}");
}

#[test]
fn our_share_is_the_builds_by_work_folder_the_sessions_and_prw_dev() {
    let ours = Procs::parse_with_folders(PS, test_provider, &["worktrees/", "builds/"]).ours();
    let names: Vec<_> = ours.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "All of ours",
            "rustc fix-a",
            "claude",
            "cargo fix-b",
            "cargo",
            "prw-dev",
            "agy"
        ]
    );
    let rustc = group(&ours, "rustc fix-a");
    assert_eq!((rustc.count, rustc.rss), (2, (884288 + 100000) * 1024));
    assert_eq!(group(&ours, "All of ours").count, 9);
}

#[test]
fn parse_without_folders_groups_builds_by_program_name() {
    let ours = Procs::parse(PS, test_provider).ours();
    let names: Vec<_> = ours.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(
        names,
        ["All of ours", "rustc", "claude", "cargo", "prw-dev", "agy"]
    );
    assert_eq!(group(&ours, "rustc").count, 2);
    assert_eq!(group(&ours, "cargo").count, 2);
}

#[test]
fn a_machine_with_none_of_ours_has_no_rows() {
    assert_eq!(Procs::parse("  PID  %CPU    RSS UCOMM            ARGS\n    1  11.8  20880 launchd          /sbin/launchd\n", test_provider).ours(), []);
}

#[test]
fn rest_by_cpu_skips_our_programs_and_sorts_by_cpu() {
    let rest: Vec<_> = Procs::parse(PS, test_provider)
        .rest_by_cpu(3)
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert_eq!(rest, ["plugin-container", "launchd", "fseventsd"]);
}

#[test]
fn a_line_that_is_not_a_process_is_skipped() {
    assert_eq!(Procs::parse("garbage\n\n", test_provider).by_cpu(8), []);
}

#[test]
fn a_caller_provider_matcher_classifies_custom_providers_as_ours() {
    let ps = "\
  PID  %CPU    RSS UCOMM            ARGS
    1  11.8  20880 launchd          /sbin/launchd
 1001  25.0  50000 custom-cli       /usr/local/bin/custom-cli --run
 1002  15.0  40000 claude           /usr/local/bin/claude --continue
 1003  50.0  80000 rustc            /Users/x/.rustup/bin/rustc
";
    let procs = Procs::parse(ps, |name| name == "custom-cli");
    let ours = procs.ours();
    let our_names: Vec<_> = ours.iter().map(|g| g.name.as_str()).collect();
    assert!(our_names.contains(&"custom-cli"), "ours: {our_names:?}");
    assert!(!our_names.contains(&"claude"), "ours: {our_names:?}");
    let rest: Vec<_> = procs.rest_by_cpu(10).into_iter().map(|g| g.name).collect();
    assert!(!rest.iter().any(|n| n == "custom-cli"), "rest: {rest:?}");
    assert!(rest.iter().any(|n| n == "claude"), "rest: {rest:?}");
}
