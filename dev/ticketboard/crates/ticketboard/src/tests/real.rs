use super::*;
use crate::fake::config;
use crate::fakejira::{FakeJira, STORY_ROUTE, STORY_XML, SUB_ROUTE, SUB_XML};
use crate::jiraapi::Login;
use crate::temp::Temp;

#[test]
fn loose_and_packed_refs_give_the_branches_that_carry_a_key() {
    let temp = Temp::new();
    temp.put("acme-platform/.git/refs/heads/feature/ABC-1", "x\n");
    temp.put("acme-platform/.git/refs/remotes/origin/fix/ABC-2", "x\n");
    temp.put(
        "acme-platform/.git/refs/remotes/origin/HEAD",
        "ref: refs/remotes/origin/main\n",
    );
    let packed = "# pack-refs with: peeled fully-peeled\n4be8 refs/remotes/origin/feature/ABC-3-x\n^4be8\n4be8 refs/heads/main\n4be8 refs/tags/ABC-4\n";
    temp.put("acme-platform/.git/packed-refs", packed);
    let keys: Vec<String> = ["ABC-1", "ABC-2", "ABC-3", "ABC-4"]
        .map(String::from)
        .to_vec();
    let real = Real::open(&config("")).expect("git is installed");
    let found = real.key_branches(&temp.0.join("acme-platform"), &keys);
    assert_eq!(found, ["feature/ABC-1", "feature/ABC-3-x", "fix/ABC-2"]);
    assert_eq!(
        real.key_branches(&temp.0.join("none"), &keys),
        Vec::<String>::new()
    );
}

#[test]
fn files_leave_out_dot_folders_and_never_follow_a_link() {
    let temp = Temp::new();
    temp.put("a/b.xml", "<item/>");
    temp.put("a/c/d.md", "d");
    temp.put(".checkouts/e.xml", "e");
    temp.put("a/.hidden", "h");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&temp.0, temp.0.join("a/up")).expect("a link");
    let real = Real::open(&config("")).expect("git is installed");
    let found: Vec<PathBuf> = real
        .files(&temp.0)
        .iter()
        .map(|p| p.strip_prefix(&temp.0).expect("below").to_path_buf())
        .collect();
    assert_eq!(found, [PathBuf::from("a/b.xml"), PathBuf::from("a/c/d.md")]);
    assert_eq!(real.siblings(&temp.0.join("a")).len(), 2);
}

#[test]
fn a_cached_answer_is_read_when_young_asked_again_when_old_or_fresh_and_none_is_not_kept() {
    let temp = Temp::new();
    let ask = |n: i64| move || Some(json!(n));
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(1)), Some(json!(1)));
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(2)), Some(json!(1)));
    assert_eq!(cached_in(&temp.0, false, "a", 0, ask(3)), Some(json!(3)));
    assert_eq!(cached_in(&temp.0, true, "a", 30, ask(4)), Some(json!(4)));
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(5)), Some(json!(4)));
    assert_eq!(cached_in(&temp.0, false, "b", 30, || None), None);
    assert_eq!(cached_in(&temp.0, false, "b", 30, ask(6)), Some(json!(6)));
}

#[test]
fn a_failed_ask_answers_the_kept_answer_whatever_its_age() {
    let temp = Temp::new();
    assert_eq!(
        cached_or_kept(&temp.0, false, "a", 30, || Some(json!(1))),
        Some(json!(1))
    );
    assert_eq!(
        cached_or_kept(&temp.0, false, "a", 0, || None),
        Some(json!(1))
    );
    assert_eq!(
        cached_or_kept(&temp.0, true, "a", 30, || None),
        Some(json!(1))
    );
}

#[test]
fn a_failed_ask_with_nothing_kept_answers_nothing() {
    let temp = Temp::new();
    assert_eq!(cached_or_kept(&temp.0, false, "b", 30, || None), None);
    assert_eq!(
        cached_or_kept(&temp.0, false, "b", 30, || Some(json!(6))),
        Some(json!(6))
    );
    assert_eq!(
        cached_or_kept(&temp.0, false, "b", 30, || None),
        Some(json!(6))
    );
}

#[test]
fn a_good_ask_replaces_the_kept_answer() {
    let temp = Temp::new();
    assert_eq!(
        cached_or_kept(&temp.0, false, "a", 30, || Some(json!(1))),
        Some(json!(1))
    );
    assert_eq!(
        cached_or_kept(&temp.0, false, "a", 0, || Some(json!(2))),
        Some(json!(2))
    );
    assert_eq!(
        cached_or_kept(&temp.0, false, "a", 0, || None),
        Some(json!(2))
    );
}

#[test]
fn a_search_answer_gives_the_times() {
    let found = json!({"issues": [{"key": "ABC-1", "fields": {"updated": "t1"}}, {"key": "ABC-2", "fields": {}}]});
    assert_eq!(
        stamps_of_search(&found).get("ABC-1").map(String::as_str),
        Some("t1")
    );
    assert_eq!(
        stamps_of_search(&found).get("ABC-2").map(String::as_str),
        Some("")
    );
}

fn real_with(config: &Config, jira: &FakeJira, temp: &Temp) -> Real {
    let mut real = Real::open(config).expect("a reader");
    real.cache = temp.0.join("cache");
    let login = Login {
        email: "me@example.com".into(),
        token: "t".into(),
    };
    let opened = Jira::with(&jira.url, login);
    assert!(real.jira.set(opened).is_ok());
    real
}

fn real_on(jira: &FakeJira, temp: &Temp) -> Real {
    real_with(&config(""), jira, temp)
}

fn config_in(temp: &Temp) -> Config {
    Config {
        tickets_dir: temp.0.join("tickets"),
        jira_site: String::new(),
    }
}

#[test]
fn a_sync_saves_the_story_in_its_own_folder_below_the_tickets_dir() {
    let temp = Temp::new();
    let repo = temp.repo("repos/acme-invoices", "feature/ABC-100");
    temp.put(
        "tickets/acme-invoices/ABC-100/ABC-100.xml",
        "<item>old</item>",
    );
    let fake = FakeJira::start(&[(STORY_ROUTE, STORY_XML), (SUB_ROUTE, SUB_XML)]);
    let real = real_with(&config_in(&temp), &fake, &temp);
    assert!(real.jira_sync("ABC-100", &repo));
    let folder = "tickets/acme-invoices/ABC-100";
    assert_eq!(
        temp.text(&format!("{folder}/ABC-100.xml")).as_deref(),
        Some(STORY_XML)
    );
    assert_eq!(
        temp.text(&format!("{folder}/ABC-101.xml")).as_deref(),
        Some(SUB_XML)
    );
}

#[test]
fn a_sync_of_a_story_with_no_folder_saves_nothing_and_asks_nothing() {
    let temp = Temp::new();
    let repo = temp.repo("repos/acme-invoices", "feature/ABC-100");
    temp.put(
        "tickets/acme-invoices/ABC-900/ABC-900.xml",
        "<item>other</item>",
    );
    let fake = FakeJira::start(&[(STORY_ROUTE, STORY_XML), (SUB_ROUTE, SUB_XML)]);
    let real = real_with(&config_in(&temp), &fake, &temp);
    assert!(!real.jira_sync("ABC-100", &repo));
    assert_eq!(temp.text("tickets/acme-invoices/ABC-100/ABC-100.xml"), None);
    assert!(fake.seen().is_empty(), "Jira was not asked");
}

#[test]
fn the_probe_never_reads_the_cache_nor_writes_one() {
    let temp = Temp::new();
    let search = |stamp: &str| {
        json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": stamp}}]}).to_string()
    };
    let jira = FakeJira::start(&[("POST /rest/api/3/search/jql", &search("new"))]);
    let keys = vec!["PROBECACHE-1".to_string()];
    let body = json!({"jql": "key in (PROBECACHE-1) OR parent = PROBECACHE-0", "fields": ["updated"], "maxResults": 100});
    let name = json!(["jira", &body]).to_string();
    let stale = json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": "old"}}]});
    real_on(&jira, &temp)
        .fresh()
        .cached(&name, 120, || Some(stale));

    let real = real_on(&jira, &temp);
    for _ in 0..2 {
        let stamps = real.jira_probe(&keys, "PROBECACHE-0").expect("stamps");
        assert_eq!(stamps.get("PROBECACHE-1").map(String::as_str), Some("new"));
    }
    assert_eq!(jira.seen().len(), 2);
    let kept = real
        .cached(&name, 120, || None)
        .expect("the old one is still there");
    assert_eq!(kept["issues"][0]["fields"]["updated"], "old");
}

const MYSELF: &str = "GET /rest/api/3/myself";

fn asked_for(jira: &FakeJira, path: &str) -> usize {
    jira.seen().iter().filter(|s| s.path == path).count()
}

#[test]
fn one_run_asks_jira_who_you_are_once() {
    let temp = Temp::new();
    let search = json!({"issues": [{"key": "ABC-1", "fields": {"updated": "t1"}}, {"key": "ABC-2", "fields": {"updated": "t2"}}]}).to_string();
    let changelog = json!({"values": [], "isLast": true}).to_string();
    let comments = json!({"comments": []}).to_string();
    let jira = FakeJira::start(&[
        (MYSELF, r#"{"accountId": "acme-me"}"#),
        ("POST /rest/api/3/search/jql", &search),
        ("GET /rest/api/3/issue/ABC-1/changelog", &changelog),
        ("GET /rest/api/3/issue/ABC-1/comment", &comments),
        ("GET /rest/api/3/issue/ABC-2/changelog", &changelog),
        ("GET /rest/api/3/issue/ABC-2/comment", &comments),
    ]);
    let real = real_on(&jira, &temp).fresh();
    let keys = ["ABC-1", "ABC-2"].map(String::from);
    assert_eq!(real.jira_issues(&keys).expect("the tickets").len(), 2);
    for key in &keys {
        assert_eq!(real.jira_events(key).expect("the news").len(), 0);
    }
    assert_eq!(asked_for(&jira, "/rest/api/3/myself"), 1);
}

#[test]
fn a_failed_who_are_you_is_not_kept_and_asked_again() {
    let temp = Temp::new();
    let jira = FakeJira::start(&[
        (MYSELF, r#"500 {"errorMessages": ["down"]}"#),
        (MYSELF, r#"{"accountId": "acme-me"}"#),
    ]);
    let real = real_on(&jira, &temp).fresh();
    assert!(real.account().is_err());
    assert_eq!(real.account().expect("the second answer"), "acme-me");
    assert_eq!(real.account().expect("the kept answer"), "acme-me");
    assert_eq!(asked_for(&jira, "/rest/api/3/myself"), 2);
}

#[test]
fn asked_sets_fresh_and_the_gh_keep() {
    let open = || Real::open(&config("")).expect("git is installed");
    let plain = open();
    assert_eq!((plain.fresh, plain.keep_s), (false, 30));
    let none = open().asked(&json!({"key": "ABC-100"}));
    assert_eq!((none.fresh, none.keep_s), (false, 30));
    let both = open().asked(&json!({"fresh": true, "wait_ms": 120_000}));
    assert_eq!((both.fresh, both.keep_s), (true, 118));
    let short = open().asked(&json!({"wait_ms": 30_000}));
    assert_eq!(short.keep_s, 30);
    for no_wait in [json!(0), json!(-5), json!("90"), json!(null)] {
        let real = open().asked(&json!({"wait_ms": no_wait}));
        assert_eq!(real.keep_s, 30, "{no_wait}");
    }
    let old = open().asked(&json!({"keep_s": 90}));
    assert_eq!(old.keep_s, 30);
}

#[test]
fn a_repo_is_named_by_its_origin_or_else_by_its_folder() {
    let root = Path::new("/work/acme-folder");
    let named = |url: &str| repo_name(url, root);
    assert_eq!(
        named("git@github.example:acme/acme-invoices.git"),
        "acme-invoices"
    );
    assert_eq!(
        named("https://github.example/acme/acme-platform/"),
        "acme-platform"
    );
    assert_eq!(named(""), "acme-folder");
}

#[test]
fn ps_lines_give_the_start_and_state_of_each_process() {
    let listing =
        "  101 Fri Oct  9 02:17:24 2026     S+ \n 7 Thu Oct  8 23:47:24 2026     ?Es\nnot a line\n";
    let found = parse_ps(listing);
    assert_eq!(found.len(), 2);
    assert_eq!(
        found[&101],
        Proc {
            start: "Fri Oct 9 02:17:24 2026".into(),
            stat: "S+".into()
        }
    );
    assert_eq!(found[&7].stat, "?Es");
}

#[test]
fn ps_knows_this_test_process_and_not_a_pid_nobody_has() {
    let own = i64::from(std::process::id());
    let found = ps_of(&[own, 99_998]);
    assert!(found[&own].start.contains(char::is_numeric));
    assert!(!found.contains_key(&99_998));
}

#[test]
fn a_folder_in_git_names_its_repo_and_one_that_is_none_names_nothing() {
    let temp = Temp::new();
    temp.put("acme-repo/a.txt", "x");
    let repo = temp.0.join("acme-repo");
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status();
    assert!(init.expect("git runs").success());
    let real = Real::open(&config("")).expect("git is installed");
    assert_eq!(real.git_info(&repo).0, "acme-repo");
    assert_eq!(
        real.git_info(&temp.0.join("none")),
        (String::new(), String::new())
    );
    assert_eq!(real.git_info(Path::new("")), (String::new(), String::new()));
}

fn check_test_in_folder(path: &str) {
    let temp = Temp::new();
    let repo = temp.repo("acme-svc", "main");
    temp.put(
        &format!("acme-svc/{path}"),
        "class FooTest { void itWorks() {} }\n",
    );
    let steps: [&[&str]; 2] = [&["add", "-A"], &["commit", "-q", "-m", "a test"]];
    for step in steps {
        let done = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(step)
            .current_dir(&repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status();
        assert!(done.expect("git runs").success(), "git {step:?}");
    }
    let mut real = Real::open(&config("")).expect("git is installed");
    real.cache = temp.0.join("cache");
    assert_eq!(
        real.test_present(&repo, "HEAD", "com.acme.FooTest", "itWorks"),
        Some(true)
    );
    assert_eq!(
        real.test_present(&repo, "HEAD", "com.acme.FooTest", "neverThere"),
        Some(false)
    );
}

#[test]
fn a_test_in_a_folder_with_a_space_is_found() {
    check_test_in_folder("src/test/My Tests/FooTest.java");
}

#[test]
fn a_test_in_a_folder_with_non_ascii_is_found() {
    check_test_in_folder("src/test/Prüfung/FooTest.java");
}
