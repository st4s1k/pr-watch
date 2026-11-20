use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

static COUNT: AtomicUsize = AtomicUsize::new(0);

/// A temp folder, gone when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        let name = format!(
            "prw-ticketboard-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temp folder");
        Temp(path)
    }

    fn put(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
        fs::write(file, text).expect("a file");
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
    let real = Real::open(&StateDir::new(".")).expect("git is installed");
    let found = real.key_branches(&temp.0.join("acme-platform"), &keys);
    assert_eq!(found, ["feature/ABC-1", "feature/ABC-3-x", "fix/ABC-2"]);
    assert!(real.key_branches(&temp.0.join("none"), &keys).is_empty());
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
    let real = Real::open(&StateDir::new(".")).expect("git is installed");
    let found: Vec<PathBuf> = real
        .files(&temp.0)
        .iter()
        .map(|p| p.strip_prefix(&temp.0).expect("below").to_path_buf())
        .collect();
    assert_eq!(found, [PathBuf::from("a/b.xml"), PathBuf::from("a/c/d.md")]);
    assert_eq!(real.siblings(&temp.0.join("a")).len(), 2); // a and .checkouts beside it
}

#[test]
fn a_cached_answer_is_read_when_young_asked_again_when_old_or_fresh_and_none_is_not_kept() {
    let temp = Temp::new();
    let ask = |n: i64| move || Some(json!(n));
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(1)), Some(json!(1))); // asked, then written
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(2)), Some(json!(1))); // young: read
    assert_eq!(cached_in(&temp.0, false, "a", 0, ask(3)), Some(json!(3))); // older than 0 s: asked again
    assert_eq!(cached_in(&temp.0, true, "a", 30, ask(4)), Some(json!(4))); // fresh: asked again
    assert_eq!(cached_in(&temp.0, false, "a", 30, ask(5)), Some(json!(4))); // and kept
    assert_eq!(cached_in(&temp.0, false, "b", 30, || None), None);
    assert_eq!(cached_in(&temp.0, false, "b", 30, ask(6)), Some(json!(6))); // none was not kept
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

/// A reader on a fake Jira, its login made by hand.
fn real_on(jira: &testkit::FakeJira) -> Real {
    let real = Real::open(&prw_core::statedir::StateDir::new(".")).expect("a reader");
    let login = prw_core::jira::Login {
        email: "me@example.com".into(),
        token: "t".into(),
    };
    let opened = Jira::with(&jira.url, login);
    assert!(real.jira.set(opened).is_ok());
    real
}

#[test]
fn the_probe_never_reads_the_cache_nor_writes_one() {
    let search = |stamp: &str| {
        json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": stamp}}]}).to_string()
    };
    let jira = testkit::FakeJira::start(&[("POST /rest/api/3/search/jql", &search("new"))]);
    let keys = vec!["PROBECACHE-1".to_string()];
    let body = json!({"jql": "key in (PROBECACHE-1) OR parent = PROBECACHE-0", "fields": ["updated"], "maxResults": 100});
    let name = json!(["jira", &body]).to_string();
    // an old answer kept under the name the cache would use
    let stale = json!({"issues": [{"key": "PROBECACHE-1", "fields": {"updated": "old"}}]});
    real_on(&jira).fresh().cached(&name, 120, || Some(stale));

    let real = real_on(&jira);
    for _ in 0..2 {
        let stamps = real.jira_probe(&keys, "PROBECACHE-0").expect("stamps");
        assert_eq!(stamps.get("PROBECACHE-1").map(String::as_str), Some("new"));
        // not the kept "old"
    }
    assert_eq!(jira.seen().len(), 2); // Jira was asked both times
    let kept = real
        .cached(&name, 120, || None)
        .expect("the old one is still there");
    assert_eq!(kept["issues"][0]["fields"]["updated"], "old"); // the probe wrote nothing
}
