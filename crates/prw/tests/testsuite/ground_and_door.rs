//! The Rust ground and the door, end to end: `prw` run as a program in the testkit's sandbox (a temp state folder, a
//! config.json, the fake gh answering from a world file). One scenario, walking the item's parts in order.
use std::fs;
use std::thread;

use serde_json::Value;
use testkit::{git_remote, FakeJira, Sandbox};

const PRW: &str = env!("CARGO_BIN_EXE_prw");

fn names(list: &Value, key: &str) -> Vec<String> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|item| item[key].as_str().expect("a name").to_string())
        .collect()
}

#[test]
fn the_ground_and_the_door() {
    let sandbox = Sandbox::new(PRW);

    // The ground: version, usage errors, libfile, paths, db.
    let version = sandbox.prw(&["version", "--json"]);
    assert_eq!(version.code, 0);
    let version = version.json();
    assert_eq!(version["version"], 1);
    assert_eq!(version["prw"], env!("CARGO_PKG_VERSION"));
    assert_eq!(version["schema"], 12);

    let unknown = sandbox.prw(&["frobnicate"]);
    assert_eq!(unknown.code, 2);
    assert_eq!(unknown.err.lines().count(), 1, "{}", unknown.err);
    assert!(unknown.out.is_empty());

    let find = sandbox.prw(&["libfile", "--find", "X"]);
    assert_eq!(find.code, 2);
    assert_eq!(find.err.lines().count(), 1, "{}", find.err);
    assert!(
        find.err.contains("after the path") && find.err.contains("Maven"),
        "{}",
        find.err
    );

    let paths = sandbox.prw(&["paths"]);
    let state = sandbox.state();
    assert_eq!(paths.code, 0);
    let lines: Vec<&str> = paths.out.lines().collect();
    assert_eq!(
        lines,
        [
            state.join("config.json").to_str().unwrap(),
            state.to_str().unwrap()
        ]
    );

    let db = sandbox.prw(&["db", "--json"]).json();
    assert_eq!(db["journal_mode"], "wal");
    assert_eq!(db["schema"], 12);
    assert!(db["path"].as_str().unwrap().ends_with("pr-watch.db"));
    assert!(sandbox.state().join("pr-watch.db").exists());

    // The door: a move the table has no row for is refused, one line, and parks the key.
    let seen = sandbox.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "seen_open",
        "--by",
        "check",
    ]);
    assert_eq!(seen.code, 0, "{}", seen.err);
    let refused = sandbox.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "fixes_staged",
        "--by",
        "you",
    ]);
    assert_eq!(refused.code, 1);
    assert_eq!(refused.err.lines().count(), 1, "{}", refused.err);
    let listed = sandbox.prw(&["state", "list", "pr", "--json"]).json();
    let key = &listed["states"][0];
    assert_eq!(key["key"], "orders#167");
    assert_eq!(key["state"], "waits_for_github", "nothing moved");
    assert_eq!(key["parked"], true);
    assert_eq!(key["word"], "Waits for GitHub");
    let machine =
        fs::read_to_string(state.join("logs/state-machine.log")).expect("state-machine.log");
    assert!(
        machine.contains("orders#167") && machine.contains("refused"),
        "{machine}"
    );

    // A stale version is refused, and nothing moves.
    let stale = sandbox.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "findings",
        "--by",
        "app",
        "--version",
        "5",
    ]);
    assert_eq!(stale.code, 1);
    assert!(stale.err.contains("version"), "{}", stale.err);
    let right = sandbox.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "findings",
        "--by",
        "app",
        "--version",
        "1",
    ]);
    assert_eq!(right.code, 0, "{}", right.err);

    // The same event twice changes nothing.
    for _ in 0..2 {
        assert_eq!(
            sandbox
                .prw(&[
                    "state",
                    "move",
                    "pr",
                    "orders#170",
                    "seen_open",
                    "--by",
                    "check"
                ])
                .code,
            0
        );
    }
    let moves = sandbox
        .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
        .json();
    let of = |key: &str| {
        names(&moves["moves"], "key")
            .iter()
            .filter(|k| *k == key)
            .count()
    };
    assert_eq!(of("orders#170"), 1);

    // A word no table knows parks its key with one line, never a panic.
    let odd = sandbox.prw(&["state", "move", "pr", "orders#171", "dance", "--by", "app"]);
    assert_eq!((odd.code, odd.err.lines().count()), (1, 1), "{}", odd.err);

    // Two processes moving one key 100 times each give 200 moves, none lost.
    for event in ["found", "debate"] {
        assert_eq!(
            sandbox
                .prw(&[
                    "state",
                    "move",
                    "item",
                    "orders#167/f1",
                    event,
                    "--by",
                    "session:fix"
                ])
                .code,
            0
        );
    }
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                for _ in 0..100 {
                    let round = sandbox.prw(&[
                        "state",
                        "move",
                        "item",
                        "orders#167/f1",
                        "round",
                        "--by",
                        "you",
                    ]);
                    assert_eq!(round.code, 0, "{}", round.err);
                }
            });
        }
    });
    let moves = sandbox
        .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
        .json();
    let rounds = moves["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["event"] == "round")
        .count();
    assert_eq!(rounds, 200);
    let item = sandbox.prw(&["state", "list", "item", "--json"]).json();
    assert_eq!(item["states"][0]["version"], 202);

    // The moves since a day, and the tables, as the public interface.
    let later = sandbox
        .prw(&["state", "moves", "--since", "2999-01-01", "--json"])
        .json();
    assert_eq!(later["version"], 1);
    assert!(later["moves"].as_array().unwrap().is_empty());
    let tables = sandbox.prw(&["tables", "--json"]).json();
    assert_eq!(tables["version"], 1);
    assert_eq!(
        names(&tables["tables"], "name"),
        ["pr", "item", "step", "question", "session", "pass"]
    );
    let pr = &tables["tables"][0];
    assert_eq!(pr["states"].as_array().unwrap().len(), 16);
    assert!(pr["rows"][0]["event"].is_string() && pr["rows"][0]["by"].is_array());
    assert!(tables["log"]
        .as_str()
        .unwrap()
        .ends_with("state-machine.log"));

    // forget, and the daily step: a key's rows go N days after its end state.
    assert_eq!(
        sandbox.prw(&["state", "forget", "pr", "orders#171"]).code,
        0
    );
    assert_eq!(
        sandbox
            .prw_at(
                "2026-11-01",
                &[
                    "state",
                    "move",
                    "item",
                    "orders#9/f9",
                    "found",
                    "--by",
                    "app"
                ]
            )
            .code,
        0
    );
    assert_eq!(
        sandbox
            .prw_at(
                "2026-11-01",
                &[
                    "state",
                    "move",
                    "item",
                    "orders#9/f9",
                    "pr_ended",
                    "--by",
                    "app"
                ]
            )
            .code,
        0
    );
    assert_eq!(sandbox.prw_at("2026-11-05", &["daily"]).code, 0);
    let before = sandbox.prw(&["state", "list", "item", "--json"]).json();
    assert_eq!(
        before["states"].as_array().unwrap().len(),
        2,
        "four days after its end it stays"
    );
    assert_eq!(sandbox.prw_at("2026-11-09", &["daily"]).code, 0);
    let after = sandbox.prw(&["state", "list", "item", "--json"]).json();
    assert_eq!(names(&after["states"], "key"), ["orders#167/f1"]);

    // The logs: yesterday's actions.log goes to the archive, a day past the keep days is deleted.
    let archive = state.join("logs/archive");
    let logs = sandbox.prw_at("2026-12-01", &["logs", "rotate"]);
    assert_eq!(logs.code, 0, "{}", logs.err);
    assert!(
        state.join("logs/actions.log").exists(),
        "rotating logs a line"
    );
    assert_eq!(sandbox.prw_at("2026-12-02", &["logs", "rotate"]).code, 0);
    let packed = fs::read(archive.join("actions-2026-12-01.log.gz")).expect("yesterday's archive");
    assert_eq!(packed[..2], [0x1f, 0x8b]);
    assert!(fs::read_to_string(state.join("logs/actions.log"))
        .unwrap()
        .starts_with("2026-12-02"));
    assert_eq!(sandbox.prw_at("2026-12-09", &["logs", "rotate"]).code, 0);
    assert!(
        !archive.join("actions-2026-12-01.log.gz").exists(),
        "8 days is past 7"
    );
    assert!(
        archive.join("actions-2026-12-02.log.gz").exists(),
        "7 days is kept"
    );

    // The fakes: gh answers from its world file and logs the call; claude plays a script; Jira answers; git.
    sandbox.world(r#"{"answers": [{"args": ["pr", "list"], "stdout": "[]\n"}]}"#);
    let gh = sandbox.gh(&["pr", "list", "--json", "number"]);
    assert_eq!((gh.code, gh.out.as_str()), (0, "[]\n"));
    assert_eq!(sandbox.gh(&["issue", "list"]).code, 1);
    assert_eq!(
        sandbox.gh_calls(),
        [
            ["pr", "list", "--json", "number"]
                .map(String::from)
                .to_vec(),
            vec!["issue".to_string(), "list".to_string()]
        ]
    );
    let played = sandbox.claude("prw version\nhook version --json -- {}\n");
    assert_eq!(played.code, 0);
    assert_eq!(
        played
            .out
            .lines()
            .filter(|line| line.starts_with("0 "))
            .count(),
        2,
        "{}",
        played.out
    );
    let jira = FakeJira::start(&[("GET /rest/api/2/issue/ABC-1", r#"{"key": "ABC-1"}"#)]);
    let url = jira.url.trim_start_matches("http://").to_string();
    let mut stream = std::net::TcpStream::connect(&url).unwrap();
    std::io::Write::write_all(&mut stream, b"GET /rest/api/2/issue/ABC-1 HTTP/1.1\r\n\r\n")
        .unwrap();
    let mut reply = String::new();
    std::io::Read::read_to_string(&mut stream, &mut reply).unwrap();
    assert!(reply.contains("ABC-1"), "{reply}");
    let seen = jira.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("GET", "/rest/api/2/issue/ABC-1")
    );
    assert!(git_remote(&sandbox.home()).join("HEAD").exists());
}
