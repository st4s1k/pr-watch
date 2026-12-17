use prw_dev::cmds::brokenlist::BrokenList;
use prw_dev::cmds::brokentests::Broken;
use std::fs;

fn stamped(lines: &[&str]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(n, l)| format!("2026-12-17T06:{:02}:{:02}.1234567Z {l}", n / 60, n % 60))
        .collect::<Vec<_>>()
        .join("\n")
}

fn cut_log() -> String {
    stamped(&[
        "     Starting 10 tests across 3 binaries (1 tests skipped)",
        "        PASS [   0.600s] (  1/10) prw-app::all a_test_that_passes",
        "        FAIL [   0.280s] (  2/10) prw-app::all a_test_that_fails",
        "  stdout ───",
        "    running 1 test",
        "  stderr ───",
        "    thread 'a_test_that_fails' panicked at crates/app/tests/all.rs:31:5:",
        "    missing sibling binary",
        "        SLOW [> 60.000s] (─────────) prw-chat members::a_test_that_hangs",
        "     TIMEOUT [ 180.019s] (  3/10) prw-chat members::a_test_that_hangs",
        "  stdout ───",
        "    (test timed out)",
        "        PASS [   0.010s] (  4/10) prw-cards panel::a_known_bad_test",
        "        SETUP PASS [  21.212s] sweep: cargo run",
    ])
}

fn ended_log() -> String {
    stamped(&[
        "     Starting 2 tests across 1 binaries",
        "        PASS [   0.600s] (1/2) prw-app::all a",
        "        FAIL [   0.280s] (2/2) prw-app::all b",
        "     Summary [   1.000s] 2 tests run: 1 passed, 1 failed, 0 skipped",
        "        FAIL [   0.280s] (2/2) prw-app::all b",
    ])
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn a_cut_log_counts_its_failed_hung_and_never_run_tests() {
    let broken = Broken::of(&cut_log());
    assert_eq!(
        broken
            .fails
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["prw-app::all::a_test_that_fails"]
    );
    assert_eq!(broken.fails[0].error, "missing sibling binary");
    assert_eq!(
        broken
            .hangs
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["prw-chat::members::a_test_that_hangs"]
    );
    assert_eq!((broken.total, broken.ended, broken.cut), (10, 4, true));
    assert_eq!(broken.never_ran(), 6);
    assert_eq!(broken.line(), "1 fail, 1 hang, 6 never ran (cut at 45 min)");
    assert!(broken.passed.contains("prw-cards::panel::a_known_bad_test"));
    assert!(broken.passed.contains("prw-app::all::a_test_that_passes"));
    assert!(!broken.passed.iter().any(|n| n.contains("sweep")));
}

#[test]
fn a_log_with_its_summary_is_not_cut_and_says_no_never_ran() {
    let broken = Broken::of(&ended_log());
    assert_eq!((broken.total, broken.ended, broken.cut), (2, 2, false));
    assert_eq!(broken.line(), "1 fail, 0 hang");
    assert_eq!(broken.names(), ["prw-app::all::b"]);
}

#[test]
fn a_log_with_two_test_runs_adds_them_and_is_cut_when_the_last_has_no_summary() {
    let log = format!(
        "{}\n{}",
        ended_log(),
        stamped(&[
            "     Starting 5 tests across 1 binaries",
            "        PASS [   0.600s] (1/5) prw-window x",
        ])
    );
    let broken = Broken::of(&log);
    assert_eq!((broken.total, broken.ended, broken.cut), (7, 3, true));
    assert_eq!(broken.never_ran(), 4);
}

#[test]
fn a_log_with_only_passes_or_no_tests_names_nothing() {
    let passes = stamped(&[
        "     Starting 3 tests across 1 binaries",
        "        PASS [   0.600s] (1/3) prw-app::all a",
    ]);
    assert_eq!(Broken::of(&passes).names(), Vec::<String>::new());
    assert_eq!(Broken::of("").names(), Vec::<String>::new());
    assert_eq!(
        Broken::of("error: could not compile").names(),
        Vec::<String>::new()
    );
}

#[test]
fn the_new_tests_are_the_ones_the_run_before_did_not_list() {
    let broken = Broken::of(&cut_log());
    assert_eq!(
        broken.new_since(&[]),
        [
            "prw-app::all::a_test_that_fails",
            "prw-chat::members::a_test_that_hangs"
        ]
    );
    assert_eq!(
        broken.new_since(&names(&["prw-app::all::a_test_that_fails"])),
        ["prw-chat::members::a_test_that_hangs"]
    );
    assert_eq!(
        broken.new_since(&names(&[
            "prw-app::all::a_test_that_fails",
            "prw-chat::members::a_test_that_hangs"
        ])),
        Vec::<String>::new()
    );
}

#[test]
fn a_cut_run_keeps_a_listed_test_it_did_not_pass_and_an_ended_run_replaces_the_list() {
    let before = names(&[
        "prw-cards::panel::a_known_bad_test",
        "prw-cards::panel::never_reached",
        "prw-app::all::a_test_that_fails",
    ]);
    assert_eq!(
        Broken::of(&cut_log()).listed_after(&before),
        [
            "prw-app::all::a_test_that_fails",
            "prw-cards::panel::never_reached",
            "prw-chat::members::a_test_that_hangs"
        ]
    );
    assert_eq!(
        Broken::of(&ended_log()).listed_after(&before),
        ["prw-app::all::b"]
    );
    assert_eq!(
        Broken::default().listed_after(&before),
        Vec::<String>::new()
    );
}

#[test]
fn a_bad_test_that_never_ran_stays_listed_and_is_not_new_when_it_fails_again() {
    let first = Broken::of(&cut_log());
    let list = first.listed_after(&[]);
    let second = Broken::of(&stamped(&[
        "     Starting 10 tests across 3 binaries",
        "        PASS [   0.600s] (1/10) prw-app::all other",
    ]));
    let list = second.listed_after(&list);
    assert_eq!(
        list,
        [
            "prw-app::all::a_test_that_fails",
            "prw-chat::members::a_test_that_hangs"
        ]
    );
    assert_eq!(first.new_since(&list), Vec::<String>::new());
}

#[test]
fn the_list_of_a_system_is_one_file_written_whole_and_read_back() {
    let dir = std::env::temp_dir().join(format!("brokenlist-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let list = BrokenList::of(&dir);
    assert_eq!(list.read("windows"), Vec::<String>::new());
    list.write("windows", &names(&["b::t", "a::t"]));
    list.write("linux", &names(&["c::t"]));
    assert_eq!(list.read("windows"), ["b::t", "a::t"]);
    assert_eq!(list.read("linux"), ["c::t"]);
    assert!(list.path("windows").starts_with(dir.join("state")));
    assert_eq!(
        fs::read_to_string(list.path("windows")).unwrap(),
        "b::t\na::t\n"
    );
    assert_eq!(fs::read_dir(dir.join("state")).unwrap().count(), 2);
    list.write("windows", &[]);
    assert_eq!(list.read("windows"), Vec::<String>::new());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_lists_of_two_halves_of_a_system_add_up_and_name_no_test_twice() {
    let both = Broken::of(&cut_log()).merged(Broken::of(&ended_log()));
    assert_eq!(
        both.names(),
        [
            "prw-app::all::a_test_that_fails",
            "prw-app::all::b",
            "prw-chat::members::a_test_that_hangs"
        ]
    );
    assert_eq!((both.total, both.ended, both.cut), (12, 6, true));
    assert_eq!(both.never_ran(), 6);
    assert_eq!(both.line(), "2 fail, 1 hang, 6 never ran (cut at 45 min)");
    assert!(both.passed.contains("prw-app::all::a_test_that_passes"));

    let twice = Broken::of(&cut_log()).merged(Broken::of(&cut_log()));
    assert_eq!(twice.names().len(), 2);
}
