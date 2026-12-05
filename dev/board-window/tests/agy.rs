use prw_dev::reader::agy::{self, AcpConfig, AgyCatalog, AgyConfig, Keys, RecordedConfig};
use prw_dev::reader::sources::Pool;
use prw_dev::Error;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const NEW: &str = include_str!("../fixtures/agy-acp-new.json");
const SET_GPT: &str = include_str!("../fixtures/agy-acp-set-gpt-oss.json");
const ASKED: [&str; 5] = [
    "Gemini 4 Argon",
    "Gemini 3.8 Flash",
    "Claude Opus 5.5",
    "Claude Sonnet 5.5",
    "GPT-OSS 120B (Medium)",
];
const LISTED: [&str; 4] = [
    "Gemini 4 Argon",
    "Gemini 3.8 Flash",
    "Claude Opus 5.5",
    "Claude Sonnet 5.5",
];
const FALLBACK: [&str; 4] = [
    "Claude Sonnet 5.5",
    "Claude Opus 5.5",
    "Gemini 4 Argon",
    "Gemini 3.8 Flash",
];

fn reply(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn recorded() -> RecordedConfig {
    RecordedConfig::new(reply(NEW), &[("gpt-oss-120b-medium", reply(SET_GPT))])
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

fn tools(name: &str) -> PathBuf {
    let t =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("agy-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&t);
    fs::create_dir_all(t.join("state")).unwrap();
    t
}

#[test]
fn the_catalog_holds_every_model_once_by_its_name_with_its_efforts() {
    let mut twice = reply(NEW);
    let options = twice["result"]["configOptions"][0]["options"]
        .as_array_mut()
        .unwrap();
    options.push(options[1].clone());
    let mut config = RecordedConfig::new(twice, &[("gpt-oss-120b-medium", reply(SET_GPT))]);
    let cat = AgyCatalog::read(&mut config).unwrap();
    assert_eq!(cat.names(), LISTED);
    assert_eq!(cat.why_fallback, None);
    assert_eq!(
        (
            cat.value_of("Gemini 3.8 Flash"),
            cat.name_of("claude-opus-5-5")
        ),
        (Some("gemini-3.8-flash"), Some("Claude Opus 5.5"))
    );
    assert_eq!(
        cat.efforts_of("gemini-3.8-flash"),
        Some(&words(&["low", "medium", "high"])[..])
    );
    assert_eq!(
        cat.efforts_of("gemini-9"),
        None,
        "a model agy does not list"
    );
    let asked: Vec<Option<&str>> = config.asked.iter().map(Option::as_deref).collect();
    let each = [
        None,
        Some("gemini-4-argon"),
        Some("gemini-3.8-flash"),
        Some("claude-opus-5-5"),
        Some("claude-sonnet-5-5"),
    ];
    assert_eq!(asked, each, "the list once, then each model it offers once");
}

#[test]
fn one_list_holds_the_claude_and_gemini_models_and_the_two_orchestrators_but_no_gpt() {
    let all = [
        ("claude-opus-5-5", "Claude Opus 5.5"),
        ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
        ("gpt-oss-120b-medium", "GPT-OSS 120B (Medium)"),
        ("gemini-pro-orchestrator-argon", "Orchestrator (Argon)"),
        ("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
        ("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
        ("gemini-4-neon", "Gemini 4 Neon"),
        ("gemini-4-argon", "Gemini 4 Argon"),
        ("gemini-3.8-flash", "Gemini 3.8 Flash"),
    ];
    let mut listed = reply(NEW);
    listed["result"]["configOptions"][0]["options"] = json!(all
        .iter()
        .map(|(value, name)| json!({"value": value, "name": name}))
        .collect::<Vec<_>>());
    let cat = AgyCatalog::read(&mut RecordedConfig::new(listed, &[])).unwrap();
    let names = [
        "Claude Opus 5.5",
        "Claude Sonnet 5.5",
        "Orchestrator (Neon)",
        "Orchestrator (Carbon)",
        "Gemini 4 Neon",
        "Gemini 4 Argon",
        "Gemini 3.8 Flash",
    ];
    assert_eq!(cat.names(), names);
    assert_eq!(
        cat.names_of(Pool::Claude),
        ["Claude Opus 5.5", "Claude Sonnet 5.5"]
    );
    assert_eq!(
        cat.names_of(Pool::Gemini),
        [
            "Orchestrator (Neon)",
            "Orchestrator (Carbon)",
            "Gemini 4 Neon",
            "Gemini 4 Argon",
            "Gemini 3.8 Flash"
        ]
    );
    assert!(cat.lists("claude-opus-5-5") && cat.lists("gemini-4-neon"));
    assert!(cat.lists("gemini-pro-orchestrator-neon") && cat.lists("gemini-pro-orchestrator"));
    assert!(
        !cat.lists("gemini-pro-orchestrator-argon"),
        "the legacy Orchestrator stays dropped"
    );
    assert_eq!(
        cat.efforts_of("gemini-pro-orchestrator-neon"),
        Some(&words(&["low", "medium", "high", "xhigh"])[..])
    );
    assert_eq!(
        cat.efforts_of("gemini-pro-orchestrator"),
        Some(&words(&["low", "medium", "high"])[..]),
        "Carbon has no XHigh"
    );
    assert!(!cat.lists("gpt-oss-120b-medium"));
    assert!(!cat.lists("gemini-9"), "a read list names what it holds");
    let old = json!({"at": 5, "err": "", "models": all.iter().map(|(value, name)| json!({"value": value, "name": name, "efforts": ["low"]})).collect::<Vec<_>>()});
    assert_eq!(
        agy::cached(Some(&old.to_string())).names(),
        names,
        "an old list kept by a past build reads the same"
    );
    let claude_only = json!({"at": 5, "err": "", "models": [{"value": "claude-opus-5-5", "name": "Claude Opus 5.5", "efforts": ["low"]}]});
    let only = agy::cached(Some(&claude_only.to_string()));
    assert_eq!(only.names(), ["Claude Opus 5.5"], "Claude alone is a list");
    assert_eq!(only.why_fallback, None);
    let none = json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s-1", "configOptions": [{"id": "model", "options": [{"value": "gpt-oss-120b-medium", "name": "GPT"}]}]}});
    assert!(
        AgyCatalog::read(&mut RecordedConfig::new(none, &[])).is_err(),
        "a list with no Claude or Gemini model is no list"
    );
}

#[test]
fn a_new_model_option_shows_with_no_code_change() {
    let mut new = reply(NEW);
    new["result"]["configOptions"][0]["options"]
        .as_array_mut()
        .unwrap()
        .push(json!({"value": "gemini-5-neon", "name": "Gemini 5 Neon"}));
    let mut set = reply(NEW);
    set["result"]["configOptions"][1]["options"]
        .as_array_mut()
        .unwrap()
        .push(json!({"value": "ultra", "name": "Ultra"}));
    let cat = AgyCatalog::read(&mut RecordedConfig::new(new, &[("gemini-5-neon", set)])).unwrap();
    assert_eq!(
        cat.names().last().map(String::as_str),
        Some("Gemini 5 Neon")
    );
    assert_eq!(cat.value_of("Gemini 5 Neon"), Some("gemini-5-neon"));
    assert_eq!(
        cat.efforts_of("gemini-5-neon"),
        Some(&words(&["low", "medium", "high", "ultra"])[..]),
        "a new effort level too"
    );
}

#[test]
fn an_unreadable_reply_gives_the_fallback_and_says_why() {
    let refused =
        json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "not signed in"}});
    let why = AgyCatalog::read(&mut RecordedConfig::new(refused, &[]))
        .unwrap_err()
        .to_string();
    assert!(why.contains("not signed in"), "{why}");
    let none = json!({"id": 2, "result": {"sessionId": "s-1", "configOptions": []}});
    assert!(
        AgyCatalog::read(&mut RecordedConfig::new(none, &[])).is_err(),
        "a reply with no model is no list"
    );

    for (text, why) in [
        (None, "is not there"),
        (Some("{ bad"), "does not parse"),
        (
            Some(
                r#"{"at": 5, "err": "agy: No such file or directory (os error 2)", "models": []}"#,
            ),
            "agy: No such file",
        ),
    ] {
        let cat = agy::cached(text);
        assert_eq!(cat.names(), FALLBACK, "{text:?}");
        assert!(
            cat.why_fallback.as_deref().is_some_and(|w| w.contains(why)),
            "{text:?}: {:?}",
            cat.why_fallback
        );
        assert_eq!(
            cat.efforts_of("gemini-3.8-flash"),
            Some(&words(&["low", "medium", "high"])[..])
        );
    }

    let t = tools("cache");
    let state = t.join("state");
    let now = 1_800_000_000;
    assert!(agy::stale(&state, now), "no file yet");
    agy::keep_read(&t, AgyCatalog::read(&mut recorded()), now);
    let kept = || {
        agy::cached(
            fs::read_to_string(state.join("agy-models.json"))
                .ok()
                .as_deref(),
        )
    };
    assert_eq!(
        (kept().names(), kept().why_fallback),
        (words(&LISTED), None)
    );
    assert!(
        !agy::stale(&state, now + 86_000) && agy::stale(&state, now + 86_401),
        "older than a day"
    );
    agy::keep_read(
        &t,
        Err(Error::Failed("agy acp: no answer in 8 s".into())),
        now + 86_401,
    );
    assert_eq!(
        (kept().names(), kept().why_fallback),
        (words(&LISTED), None),
        "the old models stay"
    );
    assert!(
        !agy::stale(&state, now + 86_401 + 299) && agy::stale(&state, now + 86_401 + 301),
        "a failed read is tried again after 5 min"
    );
    agy::keep_read(&t, AgyCatalog::read(&mut recorded()), now + 90_000);
    assert!(!agy::stale(&state, now + 90_010));
    agy::mark_stale(&state);
    assert!(
        agy::stale(&state, now + 90_010),
        "marked: read again at once"
    );
    assert_eq!(kept().names(), LISTED, "its models stay till the new read");
}

#[test]
fn the_keychain_keys_are_recorded_with_the_list_and_kept_when_a_read_fails() {
    let t = tools("keys-kept");
    let state = t.join("state");
    let mut cat = AgyCatalog::read(&mut recorded()).unwrap();
    cat.keys = Keys {
        gemini: true,
        claude: false,
    };
    agy::keep_read(&t, Ok(cat), 1_800_000_000);
    let kept = || {
        agy::cached(
            fs::read_to_string(state.join("agy-models.json"))
                .ok()
                .as_deref(),
        )
    };
    assert_eq!(
        kept().keys,
        Keys {
            gemini: true,
            claude: false
        }
    );
    agy::keep_read(
        &t,
        Err(Error::Failed("agy acp: no answer in 8 s".into())),
        1_800_090_000,
    );
    assert_eq!(
        kept().keys,
        Keys {
            gemini: true,
            claude: false
        },
        "a failed read keeps the keys it knew"
    );
    assert_eq!(agy::cached(None).keys, Keys::default());
}

#[test]
fn the_acp_reader_asks_in_order_and_gives_up_at_its_limit() {
    let t = tools("acp");
    fs::write(t.join("new.json"), NEW).unwrap();
    fs::write(t.join("set.json"), SET_GPT).unwrap();
    let script = r#"read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","method":"session/update","params":{}}'; sed 's/"id":3,/"id":2,/' new.json
read a; echo "$a" >> asked; sed 's/"id":4,/"id":3,/' set.json
read a; echo "$a" >> asked; exec sleep 600"#;
    let call = words(&["sh", "-c", script]);
    let began = Instant::now();
    let mut config = AcpConfig::start(&call, &t, Duration::from_secs(3)).unwrap();
    let first = config.options(None).unwrap();
    assert_eq!(
        first
            .models
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>(),
        ASKED
    );
    assert_eq!(first.efforts, Some(words(&["low", "medium", "high"])));
    assert_eq!(
        config.options(Some("gpt-oss-120b-medium")).unwrap().efforts,
        None
    );
    let why = config
        .options(Some("gemini-4-argon"))
        .unwrap_err()
        .to_string();
    assert!(why.contains("no answer in 3 s"), "{why}");
    assert!(
        began.elapsed() < Duration::from_secs(8),
        "the limit is for the whole read: {:?}",
        began.elapsed()
    );
    drop(config);
    let asked: Vec<Value> = fs::read_to_string(t.join("asked"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        asked
            .iter()
            .map(|a| a["method"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "initialize",
            "session/new",
            "session/set_config_option",
            "session/set_config_option"
        ],
        "no authenticate"
    );
    assert_eq!(
        asked[0]["params"],
        json!({"protocolVersion": 1, "clientCapabilities": {}})
    );
    assert_eq!(
        asked[1]["params"],
        json!({"cwd": t.display().to_string(), "mcpServers": []})
    );
    assert_eq!(
        asked[2]["params"],
        json!({"sessionId": "s-1", "configId": "model", "value": "gpt-oss-120b-medium"})
    );
    let none = AcpConfig::start(&words(&["no-such-agy-program"]), &t, Duration::from_secs(3));
    assert!(
        none.is_err(),
        "a program that is not there is an error, not a hang"
    );
}

#[test]
fn the_acp_reader_gives_agy_no_key_and_asks_no_authenticate() {
    let t = tools("acp-signin");
    let script = r#"echo "key=${GEMINI_API_KEY-none}" >> got
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-1"}}'
read a; echo "$a" >> asked"#;
    let call = words(&["sh", "-c", script]);
    let mut config = AcpConfig::start(&call, &t, Duration::from_secs(3)).unwrap();
    let _ = config.options(None);
    drop(config);
    let asked = fs::read_to_string(t.join("asked")).unwrap();
    let methods: Vec<String> = asked
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap()["method"].to_string())
        .collect();
    assert_eq!(methods, ["\"initialize\"", "\"session/new\""], "{asked}");
    assert_eq!(fs::read_to_string(t.join("got")).unwrap(), "key=none\n");
}

#[test]
fn the_live_list_starts_agy_with_no_key_and_never_asks_the_keychain_to_start_it() {
    let t = tools("live-nokey");
    let bin = t.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let put = |name: &str, text: String| {
        fs::write(bin.join(name), text).unwrap();
        fs::set_permissions(
            bin.join(name),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
    };
    put(
        "security",
        "#!/bin/sh\n[ -f \"$HOME/key-$3\" ] || exit 44\ncat \"$HOME/key-$3\"\n".into(),
    );
    put(
        "agy",
        format!(
            "#!/bin/sh\necho \"key=${{GEMINI_API_KEY-none}}\" >> '{}/got'\n",
            t.display()
        ),
    );
    std::env::set_var("HOME", &t);
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
    std::env::set_var("USER", "me");
    assert!(agy::read_live(&t).is_err(), "the stand-in gives no reply");
    assert_eq!(
        fs::read_to_string(t.join("got")).unwrap(),
        "key=none\n",
        "agy starts with no key, whatever the keychain holds"
    );
    fs::write(t.join("key-prw-gemini-api-key"), "gem-made-up\n").unwrap();
    assert!(agy::read_live(&t).is_err());
    assert_eq!(
        fs::read_to_string(t.join("got")).unwrap(),
        "key=none\nkey=none\n",
        "a key in the keychain is not given to the list"
    );
}

#[test]
fn the_keychain_says_which_api_keys_are_there() {
    let t = tools("keys-read");
    let bin = t.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join("security");
    fs::write(
        &path,
        "#!/bin/sh\n[ -f \"$HOME/key-$3\" ] || exit 44\ncat \"$HOME/key-$3\"\n",
    )
    .unwrap();
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    std::env::set_var("HOME", &t);
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
    std::env::set_var("USER", "me");
    assert_eq!(Keys::in_keychain(), Keys::default());
    fs::write(t.join("key-prw-gemini-api-key"), "g\n").unwrap();
    assert_eq!(
        Keys::in_keychain(),
        Keys {
            gemini: true,
            claude: false
        }
    );
    fs::write(t.join("key-prw-agy-claude-api-key"), "c\n").unwrap();
    assert_eq!(Keys::in_keychain(), Keys::ALL);
}

#[test]
fn recorded_agy_models_output_gives_a_catalog_with_claude_and_gemini_and_no_err() {
    let t = tools("models-ok");
    let out = "\
gemini-4-neon-high\tGemini 4 Neon (High)
gemini-pro-orchestrator-neon\tOrchestrator (Neon)
claude-opus-5-5-low\tClaude Opus 5.5 (Low)
claude-opus-5-5-high\tClaude Opus 5.5 (High)
claude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)
";
    let got = AgyCatalog::from_models(out);
    assert!(got.is_ok(), "{got:?}");
    agy::keep_read(&t, got, 100);
    let saved = fs::read_to_string(t.join("state/agy-models.json")).unwrap();
    let parsed: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(parsed["err"], "");
    let cat = agy::cached(Some(&saved));
    assert_eq!(cat.why_fallback, None);
    assert!(cat.lists("claude-opus-5-5"));
    assert!(cat.has_effort("claude-opus-5-5", "low"));
    assert!(cat.lists("gemini-4-neon"));
    assert!(cat.lists("gemini-pro-orchestrator-neon"));
}

#[test]
fn agy_models_lines_of_one_model_fold_into_that_model_with_its_efforts() {
    let out = "\
gemini-4-neon-high\tGemini 4 Neon (High)
gemini-4-neon-low\tGemini 4 Neon (Low)
claude-sonnet-5-5-medium\tClaude Sonnet 5.5 (Medium)
claude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)
gemini-pro-orchestrator-neon\tOrchestrator (Neon)
";
    let cat = AgyCatalog::from_models(out).unwrap();
    let efforts = |value: &str| cat.efforts_of(value).map(<[String]>::to_vec);
    assert_eq!(
        efforts("gemini-4-neon"),
        Some(vec!["low".to_string(), "high".to_string()]),
        "the order list's cell names gemini-4-neon and an effort, as the acp list did"
    );
    assert_eq!(cat.name_of("gemini-4-neon"), Some("Gemini 4 Neon"));
    assert_eq!(
        efforts("claude-sonnet-5-5"),
        Some(vec!["low".to_string(), "medium".to_string()])
    );
    assert!(!cat.lists("gemini-4-neon-high"));
    assert!(cat.lists("gemini-pro-orchestrator-neon"));
}

#[test]
fn an_authentication_required_reply_gives_an_err_in_the_catalog() {
    let t = tools("models-auth-err");
    let got = AgyCatalog::from_models("Authentication required\n");
    assert!(got.is_err(), "{got:?}");
    agy::keep_read(&t, got, 100);
    let saved = fs::read_to_string(t.join("state/agy-models.json")).unwrap();
    let parsed: Value = serde_json::from_str(&saved).unwrap();
    let err = parsed["err"].as_str().unwrap();
    assert!(err.contains("Authentication required"), "{saved}");
    let cat = agy::cached(Some(&saved));
    assert!(
        cat.why_fallback
            .as_deref()
            .is_some_and(|w| w.contains("Authentication required")),
        "{:?}",
        cat.why_fallback
    );
}
