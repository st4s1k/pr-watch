use super::*;
use prw_core::config::Settings;
use prw_core::redact::Redact;
use prw_errors::Report;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

fn scratch(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-bundle-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    StateDir::new(dir)
}

fn read_zip(path: &Path) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let name = entry.name().unwrap().to_string();
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        out.insert(name, text);
    }
    out
}

#[test]
fn masks_configured_hosts_repos_logins_and_tickets_consistently() {
    let state = scratch("full");
    let config = json!({
        "github_host": "git.acme.example",
        "jira_site": "https://jira.acme.example",
        "me": "alice",
        "repos": [
            {
                "repo": "acme-team/orders-api",
                "name": "orders-api",
                "host": "sub.acme.example",
                "me": "alice-work",
                "environments": [
                    {
                        "name": "prod",
                        "repo": "acme-team/deploy-cfg",
                        "file": "env.yaml",
                        "pattern": "tag: (.*)"
                    }
                ]
            }
        ],
        "groups": {
            "team": ["bob", "carol"]
        },
        "rules": [
            {
                "repo": "orders-api",
                "author": "dave",
                "review_level": "normal"
            }
        ]
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("events"),
        "2026-11-02T10:00:00Z orders-api #42 on git.acme.example by bob and carol for ORD-123\n",
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:01Z fetched acme-team/orders-api from sub.acme.example as alice and alice-work, triggered acme-team/deploy-cfg by dave against https://jira.acme.example/browse/ORD-123\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let mut report = Report::new(
        "loop",
        "error",
        "acme-team/orders-api failed on sub.acme.example for dave and ORD-123",
    );
    report.quiet = true;
    report.repo = Some("orders-api".into());
    report.detail = Some("alice-work saw bob and carol on git.acme.example and jira.acme.example for acme-team/deploy-cfg".into());
    report.link = Some("https://sub.acme.example/acme-team/orders-api/pull/7".into());
    report.send(&state).unwrap();

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, Some(Path::new("/Users/jordan")))
    .unwrap();
    let entries = read_zip(&zip_path);
    assert!(entries.contains_key("config.json"));
    assert!(entries.contains_key("logs/events.log"));
    assert!(entries.contains_key("logs/actions.log"));
    assert!(entries.contains_key("errors.json"));
    assert_eq!(
        entries.get("about.txt").map(String::as_str),
        Some(format!("prw {}\n", env!("CARGO_PKG_VERSION")).as_str())
    );

    let private = [
        "git.acme.example",
        "sub.acme.example",
        "jira.acme.example",
        "acme-team/orders-api",
        "acme-team/deploy-cfg",
        "alice-work",
        "alice",
        "bob",
        "carol",
        "dave",
        "ORD-123",
    ];
    for (name, body) in &entries {
        for word in private {
            assert!(!body.contains(word), "{name} leaked {word}: {body}");
        }
    }

    let parsed_cfg: Value = serde_json::from_str(&entries["config.json"]).unwrap();
    assert!(parsed_cfg["github_host"].is_string());
    assert!(parsed_cfg["jira_site"].is_string());
    assert!(parsed_cfg["me"].is_string());
    assert!(parsed_cfg["repos"].is_array());
    assert!(parsed_cfg["groups"]["team"].is_array());
    assert!(parsed_cfg["rules"].is_array());

    let cfg_host = parsed_cfg["github_host"].as_str().unwrap();
    let cfg_sub_host = parsed_cfg["repos"][0]["host"].as_str().unwrap();
    let cfg_repo = parsed_cfg["repos"][0]["repo"].as_str().unwrap();
    let cfg_short = parsed_cfg["repos"][0]["name"].as_str().unwrap();
    assert_eq!(cfg_repo, cfg_short);
    assert!(entries["logs/events.log"].contains(cfg_host));
    assert!(entries["logs/actions.log"].contains(cfg_sub_host));
    assert!(entries["logs/actions.log"].contains(cfg_repo));
    assert!(entries["errors.json"].contains(cfg_sub_host));
    assert!(entries["errors.json"].contains(cfg_repo));
    assert_eq!(
        entries["logs/events.log"].contains("TICKET-1"),
        entries["logs/actions.log"].contains("TICKET-1")
    );
}

#[test]
fn masks_local_folders_and_home_name() {
    let state = scratch("paths");
    let config = json!({
        "me": "alice",
        "tickets_dir": "/Users/jordan/work/tickets",
        "reference_repos": ["~/work/ref-arch", "https://wiki.acme.example/docs"],
        "repos": [
            {
                "repo": "acme-team/orders-api",
                "folder": "~/work/orders-api"
            }
        ]
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:00Z open /Users/jordan/work/orders-api/src/lib.rs and ~/work/tickets/ORD-9 and /Users/jordan/work/ref-arch and https://wiki.acme.example/docs and /Users/jordan/other for jordan\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, Some(Path::new("/Users/jordan")))
    .unwrap();
    let entries = read_zip(&zip_path);
    for (name, body) in &entries {
        for secret in [
            "jordan",
            "/Users/jordan",
            "~/work/orders-api",
            "~/work/tickets",
            "~/work/ref-arch",
            "wiki.acme.example",
        ] {
            assert!(!body.contains(secret), "{name} leaked {secret}: {body}");
        }
    }
}

#[test]
fn keeps_non_private_words_and_masks_short_repo_only_with_pr_number() {
    let state = scratch("words");
    let config = json!({
        "repos": [
            {
                "repo": "acme-team/api",
                "name": "api"
            }
        ]
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("events"),
        "2026-11-02T10:00:00Z review api for PR #42 UTF-8 SHA-256\n2026-11-02T10:00:01Z api#42 and api #42 failed\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    let log = &entries["logs/events.log"];
    assert!(
        log.contains("2026-11-02T10:00:00Z review api for PR #42 UTF-8 SHA-256"),
        "{log}"
    );
    assert!(
        log.contains("2026-11-02T10:00:01Z repo-1#42 and repo-1 #42 failed"),
        "{log}"
    );
}

#[test]
fn replaces_longest_matches_first() {
    let state = scratch("longest");
    let config = json!({
        "github_host": "acme.example",
        "repos": [
            {
                "repo": "acme-team/orders-api",
                "host": "sub.acme.example"
            }
        ],
        "groups": {
            "g": ["acme-team"]
        }
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:00Z acme-team/orders-api on sub.acme.example and acme.example\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    let log = &entries["logs/actions.log"];
    assert!(!log.contains("/orders-api"), "{log}");
    assert!(!log.contains("sub.host-"), "{log}");
    assert!(log.contains("repo-1"), "{log}");
}

#[test]
fn empty_or_missing_config_still_builds_bundle_with_secret_mask() {
    let state = scratch("empty");
    let token = "ghp_abcdefghijklmnopqrstuvwx";
    fs::write(
        state.log("actions"),
        format!("2026-11-02T10:00:00Z plain line and {token}\n"),
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    assert!(entries.contains_key("config.json"));
    assert_eq!(entries["config.json"], "");
    let log = &entries["logs/actions.log"];
    assert!(!log.contains(token), "{log}");
    assert!(log.contains(Redact::BLANK), "{log}");
    assert!(log.contains("plain line"), "{log}");
}

#[test]
fn json_fields_with_escaped_quotes_and_embedded_json_secrets_stay_valid_and_masked() {
    let state = scratch("escaped-json");
    let config = json!({
        "token": "tok\"with\"quotes",
        "api_key": "key\"escaped",
        "repos": [
            {
                "repo": "acme-team/orders-api",
                "name": "orders-api"
            }
        ],
        "rules": [
            {
                "repo": "orders-api",
                "author": "dave",
                "review_level": "normal"
            }
        ]
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO errors (id, key, source, severity, message, detail, repo, reporter, count, first_seen, last_seen, back) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 1800000000, 1800000000, 0)",
            store::params![
                "err1",
                "loop|orders-api",
                "loop",
                "error",
                r#"quoted "val" with token="esc\"val" on orders-api #42"#,
                r#"{"token":"aaaa","password":"bbbb"}"#,
                "orders-api",
                "prw",
            ],
        )
    })
    .unwrap();

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);

    let cfg_json = &entries["config.json"];
    let parsed_cfg: Value = serde_json::from_str(cfg_json).expect("valid config.json");
    assert_eq!(parsed_cfg["token"], "<secret>");
    assert_eq!(parsed_cfg["api_key"], "<secret>");
    assert_eq!(parsed_cfg["repos"][0]["name"], "repo-1");
    assert_eq!(parsed_cfg["rules"][0]["repo"], "repo-1");

    let err_json = &entries["errors.json"];
    let parsed_err: Value = serde_json::from_str(err_json).expect("valid errors.json");
    let row = &parsed_err["errors"][0];
    assert_eq!(row["repo"], "repo-1");
    let detail_str = row["detail"].as_str().unwrap();
    let detail_val: Value = serde_json::from_str(detail_str).expect("valid embedded detail json");
    assert_eq!(detail_val["token"], "<secret>");
    assert_eq!(detail_val["password"], "<secret>");

    for raw_text in [cfg_json, err_json] {
        for secret in [
            "tok\\\"with\\\"quotes",
            "key\\\"escaped",
            "aaaa",
            "bbbb",
            "esc",
            "orders-api",
        ] {
            assert!(!raw_text.contains(secret), "leaked {secret}: {raw_text}");
        }
    }
}

#[test]
fn masks_reference_repo_urls_and_paths() {
    let state = scratch("ref-urls");
    let config = json!({
        "reference_repos": [
            "https://wiki.acme.example/wiki/spaces/ENG/pages/12345/Payments-Architecture",
            "https://github.com/acme-team/architecture-docs"
        ]
    });
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&config).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:00Z https://wiki.acme.example/wiki/spaces/ENG/pages/12345/Payments-Architecture\n\
         2026-11-02T10:00:01Z GET /wiki/spaces/ENG/pages/12345/Payments-Architecture\n\
         2026-11-02T10:00:02Z https://github.com/acme-team/architecture-docs\n\
         2026-11-02T10:00:03Z synced acme-team/architecture-docs\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    let cfg_json = &entries["config.json"];
    let _: Value = serde_json::from_str(cfg_json).expect("valid config.json");
    let log = &entries["logs/actions.log"];
    for body in [cfg_json, log] {
        for secret in [
            "wiki.acme.example",
            "Payments-Architecture",
            "/wiki/spaces/ENG",
            "acme-team/architecture-docs",
            "architecture-docs",
        ] {
            assert!(!body.contains(secret), "leaked {secret}: {body}");
        }
    }
}

#[test]
fn support_bundle_excludes_tokens_folder_and_token_secrets() {
    let state = scratch("tokens-excluded");
    fs::write(state.config(), "{}").unwrap();
    let github_token = concat!("ghp-", "private-", "secret-123");
    let jira_token = concat!("jira-", "private-", "secret-456");
    let tokens_dir = state.tokens();
    fs::create_dir_all(&tokens_dir).unwrap();
    fs::write(tokens_dir.join("github.com"), github_token).unwrap();
    fs::write(
        tokens_dir.join("jira"),
        format!(r#"{{"email":"a@b.c","token":"{jira_token}"}}"#),
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    for (name, body) in &entries {
        assert!(!name.starts_with("tokens/"), "tokens entry leaked: {name}");
        assert!(
            !body.contains(github_token),
            "github token leaked in {name}"
        );
        assert!(!body.contains(jira_token), "jira token leaked in {name}");
    }
}

const BROKEN_CONFIG: &str = r#"{
  "github_host": "git.acme.example",
  "me": "dana",
  "repos": [{"repo": "acme/orders", "name": "orders"}],
  "tickets_dir": "/Users/jordan/work/tickets",
}"#;

const CONFIG_LEFT_OUT: &str =
    "config.json does not parse, so it is left out: names only it holds could not be masked";

fn leaks(entries: &BTreeMap<String, String>, words: &[&str]) -> Vec<String> {
    entries
        .iter()
        .flat_map(|(name, body)| {
            words
                .iter()
                .filter(|word| body.contains(*word))
                .map(move |word| format!("{name}: {word}"))
        })
        .collect()
}

fn names_in_log_and_errors(state: &StateDir) -> Db {
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:01Z fetched acme/orders from git.acme.example as dana into /Users/jordan/work/tickets\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();
    let mut report = Report::new(
        "loop",
        "error",
        "acme/orders failed on git.acme.example for dana",
    );
    report.quiet = true;
    report.send(state).unwrap();
    conn
}

#[test]
fn broken_config_masks_with_the_backup_names() {
    let state = scratch("broken-with-backup");
    fs::write(
        state.config().with_extension("json.bak"),
        BROKEN_CONFIG.replace("tickets\",\n}", "tickets\"\n}"),
    )
    .unwrap();
    fs::write(state.config(), BROKEN_CONFIG).unwrap();
    let conn = names_in_log_and_errors(&state);

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, Some(Path::new("/Users/jordan")))
    .unwrap();
    let entries = read_zip(&zip_path);
    assert!(entries.contains_key("logs/actions.log"));
    assert!(entries.contains_key("errors.json"));
    assert_eq!(entries["config.json"], CONFIG_LEFT_OUT);
    let found = leaks(
        &entries,
        &[
            "git.acme.example",
            "orders",
            "dana",
            "/Users/jordan/work/tickets",
        ],
    );
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_name_only_in_the_broken_config_is_nowhere_in_the_bundle() {
    let state = scratch("broken-own-names");
    fs::write(
        state.config().with_extension("json.bak"),
        r#"{"me": "dana", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    fs::write(
        state.config(),
        r#"{"me": "dana", "repos": [{"repo": "acme/orders"}, {"repo": "acme/invoices", "me": "robin"},]}"#,
    )
    .unwrap();
    let conn = names_in_log_and_errors(&state);

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    assert!(entries.contains_key("logs/actions.log"));
    assert!(entries.contains_key("errors.json"));
    assert_eq!(entries["config.json"], CONFIG_LEFT_OUT);
    let found = leaks(&entries, &["acme/invoices", "invoices", "robin"]);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn broken_config_masks_with_the_last_good_settings_the_app_runs_on() {
    let state = scratch("broken-after-last-good");
    fs::write(
        state.config().with_extension("json.bak"),
        r#"{"me": "dana"}"#,
    )
    .unwrap();
    fs::write(
        state.config(),
        r#"{"me": "dana", "repos": [{"repo": "acme/orders"}]}"#,
    )
    .unwrap();
    assert_eq!(
        Settings::of(&state).raw()["repos"][0]["repo"],
        "acme/orders"
    );
    fs::write(
        state.config(),
        r#"{"me": "dana", "repos": [{"repo": "acme/orders"},]}"#,
    )
    .unwrap();
    let conn = names_in_log_and_errors(&state);

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    assert!(entries.contains_key("logs/actions.log"));
    assert!(entries.contains_key("errors.json"));
    let found = leaks(&entries, &["acme/orders", "dana"]);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn no_settings_known_leaves_config_logs_and_errors_out() {
    let state = scratch("broken-no-backup");
    fs::write(state.config(), BROKEN_CONFIG).unwrap();
    let conn = names_in_log_and_errors(&state);

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    assert_eq!(
        entries.keys().map(String::as_str).collect::<Vec<_>>(),
        ["about.txt", "config.json"]
    );
    assert_eq!(
        entries["config.json"],
        "No settings could be read, so names could not be masked: config.json, the logs and errors.json are left out"
    );
}

#[test]
fn config_that_parses_masks_with_its_own_names_not_the_backup() {
    let state = scratch("parses-with-backup");
    fs::write(
        state.config(),
        serde_json::to_string_pretty(&json!({"repos": [{"repo": "acme/orders"}]})).unwrap(),
    )
    .unwrap();
    fs::write(
        state.config().with_extension("json.bak"),
        serde_json::to_string_pretty(&json!({"repos": [{"repo": "acme/billing"}]})).unwrap(),
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "2026-11-02T10:00:00Z fetched acme/orders and acme/billing\n",
    )
    .unwrap();

    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();
    let entries = read_zip(&zip_path);
    assert_eq!(
        entries["logs/actions.log"],
        "2026-11-02T10:00:00Z fetched repo-1 and acme/billing\n"
    );
    let parsed: Value = serde_json::from_str(&entries["config.json"]).unwrap();
    assert_eq!(parsed["repos"][0]["repo"], "repo-1");
}

fn bundled(state: &StateDir, conn: &Db) -> BTreeMap<String, String> {
    let zip_path = Bundle {
        state_dir: state,
        conn,
    }
    .make_for(1_800_000_000, Some(Path::new("/Users/jordan")))
    .unwrap();
    read_zip(&zip_path)
}

#[test]
fn a_repo_name_inside_a_session_or_folder_name_gets_the_repos_stand_in() {
    let state = scratch("session-names");
    fs::write(
        state.config(),
        r#"{"repos": [{"repo": "acme/orders"}, {"repo": "acme/Orders.Api"}]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "the review session orders-167-review started\n\
         SHOP-12-orders-167-fix ended\n\
         orders-api-9-check ended\n\
         removed /tmp/x/checkouts/Orders.Api-9\n\
         read acme/orders#167 and Orders.Api#9\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["orders", "Orders"]);
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        entries["logs/actions.log"],
        "the review session repo-1-167-review started\n\
         TICKET-1-repo-1-167-fix ended\n\
         repo-2-9-check ended\n\
         removed /tmp/x/checkouts/repo-2-9\n\
         read repo-1#167 and repo-2#9\n"
    );
}

#[test]
fn a_session_name_in_an_error_record_hides_its_repo() {
    let state = scratch("session-name-error");
    fs::write(state.config(), r#"{"repos": [{"repo": "acme/orders"}]}"#).unwrap();
    let conn = store::open(&state.db()).unwrap();
    let mut report = Report::new("loop", "error", "orders-167-review did not start");
    report.quiet = true;
    report.send(&state).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["orders"]);
    assert!(found.is_empty(), "{found:#?}");
    assert!(
        entries["errors.json"].contains("repo-1-167-review did not start"),
        "{}",
        entries["errors.json"]
    );
}

#[test]
fn a_repo_name_that_is_a_plain_word_stays_where_no_pr_number_follows() {
    let state = scratch("plain-word");
    fs::write(state.config(), r#"{"repos": [{"repo": "acme/api"}]}"#).unwrap();
    let line = "review api for PR #42, api-gateway, api-2x, api- and my_api-2\n";
    fs::write(state.log("actions"), line).unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(bundled(&state, &conn)["logs/actions.log"], line);
}

#[test]
fn a_repo_keeps_its_own_stand_in_when_another_repos_session_names_read_the_same() {
    let state = scratch("same-session-form");
    fs::write(
        state.config(),
        r#"{"repos": [{"repo": "acme/Orders.Api"}, {"repo": "acme/orders-api"}]}"#,
    )
    .unwrap();
    fs::write(state.log("actions"), "Orders.Api#9 and orders-api#7\n").unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(
        bundled(&state, &conn)["logs/actions.log"],
        "repo-1#9 and repo-2#7\n"
    );
}

#[test]
fn a_missing_config_masks_with_the_backup_names() {
    let state = scratch("missing-with-backup");
    fs::write(
        state.config().with_extension("json.bak"),
        BROKEN_CONFIG.replace("tickets\",\n}", "tickets\"\n}"),
    )
    .unwrap();
    let conn = names_in_log_and_errors(&state);

    let entries = bundled(&state, &conn);
    assert!(entries.contains_key("logs/actions.log"));
    assert!(entries.contains_key("errors.json"));
    assert_eq!(entries["config.json"], "");
    let found = leaks(
        &entries,
        &[
            "git.acme.example",
            "orders",
            "dana",
            "/Users/jordan/work/tickets",
        ],
    );
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_missing_config_with_a_broken_backup_leaves_logs_and_errors_out() {
    let state = scratch("missing-broken-backup");
    fs::write(state.config().with_extension("json.bak"), BROKEN_CONFIG).unwrap();
    let conn = names_in_log_and_errors(&state);

    let entries = bundled(&state, &conn);
    assert_eq!(
        entries.keys().map(String::as_str).collect::<Vec<_>>(),
        ["about.txt", "config.json"]
    );
}

#[test]
fn a_reference_repos_name_is_hidden_only_where_the_log_calls_it_one() {
    let state = scratch("reference-names");
    fs::write(
        state.config(),
        r#"{"groups": {"g": ["team"]}, "reference_repos": ["~/work/contracts", "~/team/designs", "~/old/designs"]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "reference repo contracts: diff since 1a2b failed\n\
         reference repo team/designs: diff since 1a2b failed\n\
         the contracts changed\n\
         reference repo contracts-v2 is new\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(
        bundled(&state, &conn)["logs/actions.log"],
        "reference repo path-1: diff since 1a2b failed\n\
         reference repo path-2: diff since 1a2b failed\n\
         the contracts changed\n\
         reference repo contracts-v2 is new\n"
    );
}

#[test]
fn a_repo_name_beside_a_ticket_key_gets_the_repos_stand_in() {
    let state = scratch("ticket-names");
    fs::write(
        state.config(),
        r#"{"repos": [{"repo": "acme/orders"}, {"repo": "acme/Orders.Api"}, {"repo": "acme/api"}]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "SHOP-12-orders-build ended\n\
         SHOP-12-Orders-Api-build ended\n\
         SHOP-12-orders\n\
         removed /tmp/x/checkouts/tickets/orders-SHOP-12\n\
         review api for PR #42, api-gateway, api-UTF-8, UTF-8-api and SHOP-12-apis\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(
        bundled(&state, &conn)["logs/actions.log"],
        "TICKET-1-repo-1-build ended\n\
         TICKET-1-repo-2-build ended\n\
         TICKET-1-repo-1\n\
         removed /tmp/x/checkouts/tickets/repo-1-TICKET-1\n\
         review api for PR #42, api-gateway, api-UTF-8, UTF-8-api and TICKET-1-apis\n"
    );
}

#[test]
fn a_ticket_whose_project_is_called_like_a_repo_stays_a_ticket() {
    let state = scratch("ticket-like-repo");
    fs::write(state.config(), r#"{"repos": [{"repo": "acme/SHOP"}]}"#).unwrap();
    fs::write(state.log("actions"), "SHOP-12 moved, SHOP#12 merged\n").unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(
        bundled(&state, &conn)["logs/actions.log"],
        "TICKET-1 moved, repo-1#12 merged\n"
    );
}

fn failed_reference_repo(name: &str, path: &str, why: &str) -> Report {
    let mut report = Report::new(
        &format!("reference repos:{name}"),
        "error",
        &format!("{name}: {why}"),
    );
    report.detail = Some(path.into());
    report.repo = Some(name.into());
    report.quiet = true;
    report
}

fn only_error(entries: &BTreeMap<String, String>) -> Value {
    let parsed: Value = serde_json::from_str(&entries["errors.json"]).unwrap();
    let errors = parsed["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    errors[0].clone()
}

#[test]
fn a_failed_reference_repos_error_carries_its_folders_stand_in_everywhere() {
    let state = scratch("reference-error");
    fs::write(
        state.config(),
        r#"{"reference_repos": ["~/work/contracts", "~/old/designs"]}"#,
    )
    .unwrap();
    failed_reference_repo(
        "designs",
        "/Users/jordan/old/designs",
        "fetch failed: 'https://git.example/x/designs.git' not found, see /Users/jordan/old/designs/.git",
    )
    .send(&state)
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["designs"]);
    assert!(found.is_empty(), "{found:#?}");
    let error = only_error(&entries);
    assert_eq!(error["source"], "reference repos:path-2");
    assert_eq!(error["repo"], "path-2");
    assert_eq!(error["detail"], "path-2");
    assert_eq!(
        error["message"],
        "path-2: fetch failed: 'https://git.example/x/path-2.git' not found, see path-2/.git"
    );
}

#[test]
fn a_failed_reference_pages_title_gets_the_stand_in_of_its_address() {
    let state = scratch("reference-page-error");
    let page = "https://acme.example/wiki/spaces/ENG/pages/42";
    fs::write(
        state.config(),
        json!({"reference_repos": [page]}).to_string(),
    )
    .unwrap();
    failed_reference_repo("Payment  rules", page, "HTTP 404")
        .send(&state)
        .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let error = only_error(&bundled(&state, &conn));
    assert_eq!(error["source"], "reference repos:path-1");
    assert_eq!(error["repo"], "path-1");
    assert_eq!(error["message"], "path-1: HTTP 404");
}

#[test]
fn a_reference_repo_named_with_its_parent_folder_hides_its_last_part_too() {
    let state = scratch("reference-same-end");
    fs::write(
        state.config(),
        r#"{"reference_repos": ["~/team/designs", "~/old/designs"]}"#,
    )
    .unwrap();
    failed_reference_repo(
        "old/designs",
        "/Users/jordan/old/designs",
        "fetch failed: 'https://git.example/x/designs.git' not found",
    )
    .send(&state)
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["designs"]);
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        only_error(&entries)["message"],
        "path-2: fetch failed: 'https://git.example/x/path-2.git' not found"
    );
}

#[test]
fn a_reference_pages_title_that_reads_like_a_secret_is_hidden() {
    let state = scratch("reference-secret-title");
    let page = "https://acme.example/wiki/spaces/ENG/pages/42";
    fs::write(
        state.config(),
        json!({"reference_repos": [page]}).to_string(),
    )
    .unwrap();
    failed_reference_repo("Rotate the token: runbook", page, "HTTP 404")
        .send(&state)
        .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["Rotate", "runbook"]);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn an_error_of_a_reference_repo_no_longer_in_the_settings_hides_its_name() {
    let state = scratch("reference-removed-error");
    fs::write(
        state.config(),
        r#"{"reference_repos": ["~/work/contracts"]}"#,
    )
    .unwrap();
    failed_reference_repo("designs", "/srv/old/designs", "fetch failed")
        .send(&state)
        .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["designs"]);
    assert!(found.is_empty(), "{found:#?}");
    let error = only_error(&entries);
    assert_ne!(error["repo"], "path-1");
    assert_eq!(
        error["source"],
        format!("reference repos:{}", error["repo"].as_str().unwrap())
    );
}

#[test]
fn a_plain_word_that_is_also_a_reference_repos_name_stays() {
    let state = scratch("reference-plain-word");
    fs::write(state.config(), r#"{"reference_repos": ["~/work/docs"]}"#).unwrap();
    fs::write(state.log("actions"), "read the docs\n").unwrap();
    let mut report = Report::new("loop", "error", "read the docs");
    report.quiet = true;
    report.send(&state).unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    assert_eq!(entries["logs/actions.log"], "read the docs\n");
    assert_eq!(only_error(&entries)["message"], "read the docs");
}

#[test]
fn a_folder_under_an_unknown_home_is_hidden_in_its_whole_path() {
    let state = scratch("unknown-home");
    fs::write(
        state.config(),
        r#"{"tickets_dir": "~/acme/orders", "repos": [{"repo": "acme/orders"}], "reference_repos": ["~/old/designs"]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "read /Users/jordan/old/designs/a.md and ~/old/designs\n\
         read C:\\Users\\jordan\\old/designs/a.md\n\
         kept /Users/jordan/old/designs-v2 and bold/designs\n\
         cloned acme/orders\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();
    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, None)
    .unwrap();

    assert_eq!(
        read_zip(&zip_path)["logs/actions.log"],
        "read /Users/jordan/path-2/a.md and path-2\n\
         read C:\\Users\\jordan\\path-2/a.md\n\
         kept /Users/jordan/old/designs-v2 and bold/designs\n\
         cloned repo-1\n"
    );
}

#[test]
fn two_hundred_names_each_get_their_own_stand_in() {
    let state = scratch("many-names");
    let numbers = 1..=100;
    let logins: Vec<String> = numbers.clone().map(|n| format!("dev{n}")).collect();
    let repos: Vec<Value> = numbers
        .clone()
        .map(|n| json!({"repo": format!("acme/orders{n}")}))
        .collect();
    fs::write(
        state.config(),
        json!({"groups": {"team": logins}, "repos": repos}).to_string(),
    )
    .unwrap();
    let line = |login: &str, slug: &str, short: &str, n: i32| {
        format!("{login}{n} read {slug}{n} in {short}{n}-7-review\n")
    };
    let written: String = numbers
        .clone()
        .map(|n| line("dev", "acme/orders", "orders", n))
        .collect();
    let expected: String = numbers
        .map(|n| line("login-", "repo-", "repo-", n))
        .collect();
    fs::write(state.log("actions"), written).unwrap();
    let conn = store::open(&state.db()).unwrap();

    assert_eq!(bundled(&state, &conn)["logs/actions.log"], expected);
}

const ORDERS_AND_BILLING: &str = r#"{
    "repos": [{"repo": "acme/orders"}, {"repo": "acme/billing-api"}],
    "rules": [{"repo": "orders", "review_level": "normal"}],
    "reference_repos": ["~/work/contracts", "~/work/ref-designs"]
}"#;

fn spans_line(repo: &str, part: &str) -> String {
    let fields =
        json!({"ms": 12.5, "part": part, "repo": repo, "span": "check.part", "step": "act"});
    format!("2026-11-02T10:00:00Z {fields}\n")
}

fn repo_lines(repo: &str) -> BTreeMap<&'static str, String> {
    let read = json!({"ms": 40, "ok": true, "read": "prs", "repo": repo, "span": "github.read"});
    let actions = [
        format!("reading {repo} took over 60 s: stopped, tried again at the next check"),
        format!("reading {repo} failed: HTTP 502"),
        format!("reading {repo} gave no JSON: expected value at line 1"),
        format!("{repo} still failing since 9:15 UTC: reading {repo} failed: HTTP 502"),
        format!("{repo} recovered (failing since 9:15 UTC)"),
        format!("{repo}: GitHub is signed in as , not as : nothing is written there"),
        format!("{repo}: GitHub did not say who it posts as: HTTP 502"),
        format!("{repo} PR 12: folded away 1 comment"),
        format!("tickets: SHOP-12 started in {repo}"),
        format!(
            "tickets: GitHub code search failed in {repo}, so no repo is picked by code: HTTP 502"
        ),
        format!("SHOP-12: its checkout in {repo} is removed"),
        format!("learned-rules: {repo} {repo}: added a rule"),
        format!("{repo}#12: its review started"),
    ];
    let settings = [
        format!(
            r#"config changed: rules: [{{"repo":"{repo}","review_level":"non… → [{{"repo":"{repo}",… (page)"#
        ),
        format!(
            "config changed: repos.{repo}.auto_review: false → true, repos.{repo} added (page)"
        ),
        format!("config changed: your instructions: skill my-style ({repo}) added"),
        format!("config changed: your instructions: skill my-style ({repo}) edited"),
        format!("config changed: your instructions: skill my-style ({repo}) removed"),
    ];
    BTreeMap::from([
        (
            "spans",
            [
                spans_line(repo, "repo"),
                spans_line(repo, "trial_fetch"),
                format!("2026-11-02T10:00:00Z {read}\n"),
            ]
            .concat(),
        ),
        ("actions", actions.join("\n") + "\n"),
        ("settings", settings.join("\n") + "\n"),
        ("events", format!("{repo}#12: approved by a reviewer\n")),
        ("state-machine", format!("pr {repo}#12: open -> merged\n")),
        ("dashboard", format!("Quit: app stopped after {repo}#12\n")),
    ])
}

fn reference_lines(name: &str) -> BTreeMap<&'static str, String> {
    BTreeMap::from([
        ("spans", spans_line(name, "ref_sync")),
        (
            "actions",
            format!(
                "orders#12: {name} changed since its private review: a short pass goes in line at the next check\n\
                 reference repo {name}: diff since 1a2b failed, every read file counts as changed: HTTP 502\n"
            ),
        ),
    ])
}

fn write_logs(state: &StateDir, written: &[BTreeMap<&'static str, String>]) {
    let mut logs: BTreeMap<&str, String> = BTreeMap::new();
    for (log, lines) in written.iter().flatten() {
        logs.entry(log).or_default().push_str(lines);
    }
    for (log, lines) in logs {
        fs::write(state.log(log), lines).unwrap();
    }
}

fn masked_actions(name: &str, config: &str, actions: &str) -> String {
    let state = scratch(name);
    fs::write(state.config(), config).unwrap();
    fs::write(state.log("actions"), actions).unwrap();
    let conn = store::open(&state.db()).unwrap();
    bundled(&state, &conn).remove("logs/actions.log").unwrap()
}

#[test]
fn no_line_of_the_bundle_holds_a_repos_bare_name() {
    let state = scratch("bare-names");
    fs::write(state.config(), ORDERS_AND_BILLING).unwrap();
    write_logs(
        &state,
        &[
            repo_lines("orders"),
            repo_lines("billing-api"),
            reference_lines("contracts"),
            reference_lines("ref-designs"),
            BTreeMap::from([
                (
                    "spans",
                    spans_line("Payment rules", "ref_sync") + &spans_line("old-shop", "repo"),
                ),
                (
                    "actions",
                    "orders#12: contracts changed, ref-designs changed since its private review: a short pass goes in line at the next check\n"
                        .to_string(),
                ),
            ]),
        ],
    );
    let mut report = Report::new(
        "watcher",
        "error",
        "reading orders took over 60 s: stopped, tried again at the next check",
    );
    report.repo = Some("orders".into());
    report.quiet = true;
    report.send(&state).unwrap();
    let conn = store::open(&state.db()).unwrap();

    let names = [
        "orders",
        "billing-api",
        "contracts",
        "ref-designs",
        "Payment rules",
        "old-shop",
    ];
    let entries = bundled(&state, &conn);
    let readable: Vec<String> = entries
        .iter()
        .flat_map(|(file, body)| body.lines().map(move |line| (file, line)))
        .filter(|(_, line)| names.iter().any(|name| line.contains(name)))
        .map(|(file, line)| format!("{file}: {line}"))
        .collect();
    assert!(readable.is_empty(), "{readable:#?}");
}

#[test]
fn a_name_has_one_stand_in_in_the_settings_the_spans_and_the_sentences() {
    let state = scratch("one-stand-in");
    fs::write(state.config(), ORDERS_AND_BILLING).unwrap();
    let names = [
        "orders",
        "acme/orders",
        "billing-api",
        "contracts",
        "old-shop",
        "old-shop",
    ];
    write_logs(
        &state,
        &[BTreeMap::from([
            ("spans", names.map(|name| spans_line(name, "repo")).concat()),
            (
                "actions",
                "reading orders failed: x\nbilling-api is slow\nreference repo contracts: x\n"
                    .to_string(),
            ),
        ])],
    );
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let config: Value = serde_json::from_str(&entries["config.json"]).unwrap();
    assert_eq!(config["repos"][0]["repo"], "repo-1");
    assert_eq!(config["rules"][0]["repo"], "repo-1");
    assert_eq!(config["repos"][1]["repo"], "repo-2");
    assert_eq!(config["reference_repos"][0], "path-1");
    assert_eq!(
        entries["logs/spans.log"],
        ["repo-1", "repo-1", "repo-2", "path-1", "repo-3", "repo-3"]
            .map(|name| spans_line(name, "repo"))
            .concat()
    );
    assert_eq!(
        entries["logs/actions.log"],
        "reading repo-1 failed: x\nrepo-2 is slow\nreference repo path-1: x\n"
    );
}

#[test]
fn a_repo_field_is_hidden_whole_also_when_it_is_cut_short_or_holds_a_quote() {
    let title = json!({"repo": "The \"new… \\ rules\"", "span": "check.part"});
    let empty = r#"{"repo":"","span":"check.part"}"#;
    let masked = masked_actions(
        "cut-field",
        ORDERS_AND_BILLING,
        &format!(
            "rules: [{{\"repo\":\"ord… → [{{\"repo\":\"orders\",\"re… (page)\n\
             rules: [{{\"repo\":\"ord\n\
             rules: [{{\"repo\":\"orders\"… (page)\n\
             {title}\n\
             {empty}\n"
        ),
    );
    assert_eq!(
        masked,
        format!(
            "rules: [{{\"repo\":\"repo-3… → [{{\"repo\":\"repo-1\",\"re… (page)\n\
             rules: [{{\"repo\":\"repo-3\n\
             rules: [{{\"repo\":\"repo-1\"… (page)\n\
             {{\"repo\":\"repo-4\",\"span\":\"check.part\"}}\n\
             {empty}\n"
        )
    );
}

#[test]
fn an_errors_repo_that_left_the_settings_is_hidden() {
    let state = scratch("old-repo-error");
    fs::write(state.config(), ORDERS_AND_BILLING).unwrap();
    fs::write(state.log("spans"), spans_line("old-shop", "repo")).unwrap();
    let mut report = Report::new("watcher", "error", "HTTP 502");
    report.repo = Some("old-shop".into());
    report.quiet = true;
    report.send(&state).unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    assert_eq!(entries["logs/spans.log"], spans_line("repo-3", "repo"));
    assert_eq!(only_error(&entries)["repo"], "repo-3");
}

#[test]
fn a_word_that_only_looks_like_a_repos_name_stays() {
    let lines = "billing-api-v2 and my-billing-api are others\n\
                 my_orders is another\n\
                 the orders changed, and nothing was read since its private review\n\
                 reading ordersheet failed: x\n\
                 misreading orders failed: x\n\
                 my-orders recovered (failing since 9:15 UTC)\n\
                 the contracts recovered\n";
    assert_eq!(
        masked_actions("lookalikes", ORDERS_AND_BILLING, lines),
        lines
    );
}

#[test]
fn a_repo_whose_name_is_a_number_leaves_the_numbers_of_a_log_alone() {
    let line = "2026-11-02T10:00:00Z took 42 s, 1.5 of 42\n";
    assert_eq!(
        masked_actions(
            "number-names",
            r#"{"repos": [{"repo": "acme/42"}, {"repo": "acme/1.5"}]}"#,
            line
        ),
        line
    );
}

#[test]
fn the_longest_name_that_fits_is_the_one_hidden() {
    assert_eq!(
        masked_actions(
            "longest-name",
            r#"{
                "me": "orders",
                "repos": [{"repo": "acme/orders"}, {"repo": "acme/orders.api"}],
                "reference_repos": ["~/acme", "~/work/team-a/designs", "~/work/contracts"],
                "rules": [{"repo": "contracts"}]
            }"#,
            "orders.api is slow\n\
             read team-a/designs\n\
             reading acme/orders failed: x\n\
             reading orders failed: x\n\
             reading contracts failed: x\n\
             reference repo contracts: x\n",
        ),
        "repo-2 is slow\n\
         read path-2\n\
         reading repo-1 failed: x\n\
         reading repo-1 failed: x\n\
         reading repo-3 failed: x\n\
         reference repo path-3: x\n"
    );
}

#[test]
fn plain_word_repo_is_hidden_in_settings_change_unread_checks_and_origin_errors() {
    let state = scratch("three-sentences");
    fs::write(
        state.config(),
        r#"{"repos": [{"repo": "acme/orders"}, {"repo": "acme/billing"}, {"repo": "acme/shop", "name": "shop"}]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "orders:release-1: its checks were not read: HTTP 502\n\
         origin cannot be read for 1 repo: orders: HTTP 502\n\
         origin cannot be read for 2 repos: billing: HTTP 500; orders: HTTP 502\n",
    )
    .unwrap();
    fs::write(
        state.log("settings"),
        "config changed: repos.shop.name: orders → shop, repos.shop.autoReview: true → false (page)\n",
    )
    .unwrap();
    let mut report = Report::new(
        "tickets:branches",
        "warning",
        "origin cannot be read for 2 repos",
    );
    report.detail = Some("billing: HTTP 500\norders: HTTP 502".into());
    report.quiet = true;
    report.send(&state).unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["orders", "billing", "shop"]);
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        entries["logs/actions.log"],
        "repo-1:release-1: its checks were not read: HTTP 502\n\
         origin cannot be read for 1 repo: repo-1: HTTP 502\n\
         origin cannot be read for 2 repos: repo-2: HTTP 500; repo-1: HTTP 502\n"
    );
    assert_eq!(
        entries["logs/settings.log"],
        "config changed: repos.repo-3.name: repo-1 → repo-3, repos.repo-3.autoReview: true → false (page)\n"
    );
    assert_eq!(
        only_error(&entries)["detail"],
        "repo-2: HTTP 500\nrepo-1: HTTP 502"
    );
}

#[test]
fn settings_name_change_hides_both_values_even_when_old_name_left_the_settings() {
    let state = scratch("settings-name-change");
    fs::write(
        state.config(),
        r#"{"repos": [{"repo": "acme/shop", "name": "shop"}]}"#,
    )
    .unwrap();
    fs::write(
        state.log("settings"),
        "config changed: repos.shop.name: orders → shop (page)\n\
         config changed: repos.shop.autoReview: true → false (page)\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["orders", "shop"]);
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        entries["logs/settings.log"],
        "config changed: repos.repo-1.name: repo-2 → repo-1 (page)\n\
         config changed: repos.repo-1.autoReview: true → false (page)\n"
    );
}

#[test]
fn plain_word_in_free_sentence_and_longer_lookalike_stay() {
    let lines = "check the orders before shipping\nbilling-api-v2 is another service\n";
    assert_eq!(
        masked_actions("free-and-lookalike", ORDERS_AND_BILLING, lines),
        lines
    );
}

#[test]
fn repo_name_and_slug_match_without_letter_case() {
    let state = scratch("ignore-case");
    fs::write(
        state.config(),
        r#"{"me": "alice", "repos": [{"repo": "acme/billing-api", "folder": "~/work/billing-api"}]}"#,
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "Billing-API failed for Alice in /Users/jordan/work/Billing-API/src and ACME/Billing-API\n",
    )
    .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let entries = bundled(&state, &conn);
    let found = leaks(&entries, &["Billing-API", "billing-api", "Alice", "ACME"]);
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        entries["logs/actions.log"],
        "repo-1 failed for login-1 in path-1/src and repo-1\n"
    );
}

#[test]
fn secret_like_reference_titles_and_windows_home_paths_are_hidden() {
    let state = scratch("secret-titles-and-win-path");
    let page = "https://acme.example/wiki/spaces/ENG/pages/42";
    fs::write(
        state.config(),
        json!({"reference_repos": [page, "~/old/designs"]}).to_string(),
    )
    .unwrap();
    fs::write(
        state.log("actions"),
        "read C:\\Users\\jordan\\old/designs/a.md and C:\\Users\\jordan/old/designs/b.md\n",
    )
    .unwrap();
    failed_reference_repo("Rotate bearer credentials", page, "HTTP 404")
        .send(&state)
        .unwrap();
    failed_reference_repo("Rotate the token: (runbook)", page, "HTTP 404")
        .send(&state)
        .unwrap();
    let conn = store::open(&state.db()).unwrap();

    let zip_path = Bundle {
        state_dir: &state,
        conn: &conn,
    }
    .make_for(1_800_000_000, Some(Path::new(r"C:\Users\jordan")))
    .unwrap();
    let entries = read_zip(&zip_path);
    let found = leaks(
        &entries,
        &["Rotate", "bearer", "credentials", "runbook", "old/designs"],
    );
    assert!(found.is_empty(), "{found:#?}");
    assert_eq!(
        entries["logs/actions.log"],
        "read path-2/a.md and path-2/b.md\n"
    );
}
