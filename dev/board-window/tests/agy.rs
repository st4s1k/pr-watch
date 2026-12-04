use prw_dev::reader::agy::{self, AcpConfig, AgyCatalog, AgyConfig, RecordedConfig};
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
const NAMES: [&str; 2] = ["Gemini 4 Argon", "Gemini 3.8 Flash"];

fn reply(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn recorded() -> RecordedConfig {
    RecordedConfig::new(reply(NEW), &[("gpt-oss-120b-medium", reply(SET_GPT))])
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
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
    let cat = AgyCatalog::read(&mut config, true).unwrap();
    assert_eq!(cat.names(), NAMES);
    assert_eq!(cat.why_fallback, None);
    assert_eq!(
        (
            cat.value_of("Gemini 3.8 Flash"),
            cat.name_of("claude-opus-5-5")
        ),
        (Some("gemini-3.8-flash"), None)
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
    let each = [None, Some("gemini-4-argon"), Some("gemini-3.8-flash")];
    assert_eq!(
        asked, each,
        "the list once, then each model the key offers once"
    );
}

#[test]
fn the_catalog_keeps_only_the_gemini_models_a_key_offers() {
    let all = [
        ("claude-opus-5-5", "Claude Opus 5.5"),
        ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
        ("gpt-oss-120b-medium", "GPT-OSS 120B (Medium)"),
        ("gemini-pro-orchestrator-g1-pro", "Orchestrator (Pro)"),
        ("gemini-pro-orchestrator-g1-neon", "Orchestrator (Neon)"),
        ("gemini-pro-orchestrator-g1-argon", "Orchestrator (Argon)"),
        ("gemini-4-neon", "Gemini 4 Neon"),
        ("gemini-4-argon", "Gemini 4 Argon"),
        ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
        ("gemini-4-helium", "Gemini 4 Helium"),
        ("gemini-3.8-flash", "Gemini 3.8 Flash"),
    ];
    let mut listed = reply(NEW);
    listed["result"]["configOptions"][0]["options"] = json!(all
        .iter()
        .map(|(value, name)| json!({"value": value, "name": name}))
        .collect::<Vec<_>>());
    let cat = AgyCatalog::read(&mut RecordedConfig::new(listed.clone(), &[]), true).unwrap();
    let gemini = [
        "Gemini 4 Neon",
        "Gemini 4 Argon",
        "Gemini 4 Hydrogen",
        "Gemini 4 Helium",
        "Gemini 3.8 Flash",
    ];
    assert_eq!(cat.names(), gemini);
    let old = json!({"at": 5, "err": "", "models": all.iter().map(|(value, name)| json!({"value": value, "name": name, "efforts": ["low"]})).collect::<Vec<_>>()});
    assert_eq!(
        agy::cached(Some(&old.to_string()), true).names(),
        cat.names()
    );
    let only = json!({"at": 5, "err": "", "models": [{"value": "claude-opus-5-5", "name": "Claude Opus 5.5", "efforts": ["low"]}]});
    assert_eq!(
        agy::cached(Some(&only.to_string()), true).names(),
        NAMES,
        "no Gemini model left: the fallback list"
    );
    let none = json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s-1", "configOptions": [{"id": "model", "options": [{"value": "claude-opus-5-5", "name": "Claude Opus 5.5"}]}]}});
    assert!(
        AgyCatalog::read(&mut RecordedConfig::new(none, &[]), true).is_err(),
        "a list with no Gemini model is no list"
    );
}

#[test]
fn on_the_sign_in_the_catalog_lists_the_claude_models_and_gemini_but_no_orchestrator_or_gpt() {
    let all = [
        ("claude-opus-5-5", "Claude Opus 5.5"),
        ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
        ("gpt-oss-120b-medium", "GPT-OSS 120B (Medium)"),
        ("gemini-pro-orchestrator-g1-pro", "Orchestrator (Pro)"),
        ("gemini-4-neon", "Gemini 4 Neon"),
        ("gemini-3.8-flash", "Gemini 3.8 Flash"),
    ];
    let mut listed = reply(NEW);
    listed["result"]["configOptions"][0]["options"] = json!(all
        .iter()
        .map(|(value, name)| json!({"value": value, "name": name}))
        .collect::<Vec<_>>());
    let cat = AgyCatalog::read(&mut RecordedConfig::new(listed, &[]), false).unwrap();
    let names = [
        "Claude Opus 5.5",
        "Claude Sonnet 5.5",
        "Gemini 4 Neon",
        "Gemini 3.8 Flash",
    ];
    assert_eq!(cat.names(), names);
    assert!(!cat.key);
    let old = json!({"at": 5, "err": "", "models": all.iter().map(|(value, name)| json!({"value": value, "name": name, "efforts": ["low"]})).collect::<Vec<_>>()});
    assert_eq!(
        agy::cached(Some(&old.to_string()), false).names(),
        names,
        "the kept list, read for the sign-in"
    );
    assert_eq!(
        agy::cached(Some(&old.to_string()), true).names(),
        ["Gemini 4 Neon", "Gemini 3.8 Flash"],
        "the same kept list, read for the key"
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
    let cat = AgyCatalog::read(
        &mut RecordedConfig::new(new, &[("gemini-5-neon", set)]),
        true,
    )
    .unwrap();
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
    let why = AgyCatalog::read(&mut RecordedConfig::new(refused, &[]), true)
        .unwrap_err()
        .to_string();
    assert!(why.contains("not signed in"), "{why}");
    let none = json!({"id": 2, "result": {"sessionId": "s-1", "configOptions": []}});
    assert!(
        AgyCatalog::read(&mut RecordedConfig::new(none, &[]), true).is_err(),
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
        let cat = agy::cached(text, true);
        assert_eq!(cat.names(), NAMES, "{text:?}");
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
    agy::keep_read(&t, AgyCatalog::read(&mut recorded(), true), now);
    let kept = || {
        agy::cached(
            fs::read_to_string(state.join("agy-models.json"))
                .ok()
                .as_deref(),
            true,
        )
    };
    assert_eq!((kept().names(), kept().why_fallback), (words(&NAMES), None));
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
        (words(&NAMES), None),
        "the old models stay"
    );
    assert!(
        !agy::stale(&state, now + 86_401 + 299) && agy::stale(&state, now + 86_401 + 301),
        "a failed read is tried again after 5 min"
    );
    agy::keep_read(&t, AgyCatalog::read(&mut recorded(), true), now + 90_000);
    assert!(!agy::stale(&state, now + 90_010));
    agy::mark_stale(&state);
    assert!(
        agy::stale(&state, now + 90_010),
        "marked: read again at once"
    );
    assert_eq!(kept().names(), NAMES, "its models stay till the new read");
}

#[test]
fn the_acp_reader_asks_in_order_and_gives_up_at_its_limit() {
    let t = tools("acp");
    fs::write(t.join("new.json"), NEW).unwrap();
    fs::write(t.join("set.json"), SET_GPT).unwrap();
    let script = r#"read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":2,"result":{}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","method":"session/update","params":{}}'; cat new.json
read a; echo "$a" >> asked; cat set.json
read a; echo "$a" >> asked; exec sleep 600"#;
    let call = words(&["sh", "-c", script]);
    let began = Instant::now();
    let mut config = AcpConfig::start(&call, &t, Duration::from_secs(3), "gem-made-up").unwrap();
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
            "authenticate",
            "session/new",
            "session/set_config_option",
            "session/set_config_option"
        ]
    );
    assert_eq!(
        asked[0]["params"],
        json!({"protocolVersion": 1, "clientCapabilities": {}})
    );
    assert_eq!(asked[1]["params"], json!({"methodId": "gemini-api-key"}));
    assert_eq!(
        asked[2]["params"],
        json!({"cwd": t.display().to_string(), "mcpServers": []})
    );
    assert_eq!(
        asked[3]["params"],
        json!({"sessionId": "s-1", "configId": "model", "value": "gpt-oss-120b-medium"})
    );
    let none = AcpConfig::start(
        &words(&["no-such-agy-program"]),
        &t,
        Duration::from_secs(3),
        "gem-made-up",
    );
    assert!(
        none.is_err(),
        "a program that is not there is an error, not a hang"
    );
}

#[test]
fn the_acp_reader_on_the_sign_in_gives_agy_no_key_and_asks_no_authenticate() {
    let t = tools("acp-signin");
    let script = r#"echo "key=${GEMINI_API_KEY-none}" >> got
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-1"}}'
read a; echo "$a" >> asked"#;
    let call = words(&["sh", "-c", script]);
    let mut config = AcpConfig::start(&call, &t, Duration::from_secs(3), "").unwrap();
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
fn a_refused_authenticate_never_asks_for_a_session() {
    let t = tools("acp-refused");
    let script = r#"read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":1,"result":{}}'
read a; echo "$a" >> asked; echo '{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"no"}}'
read a && echo "$a" >> asked"#;
    let call = words(&["sh", "-c", script]);
    let why = AcpConfig::start(&call, &t, Duration::from_secs(3), "gem-made-up")
        .err()
        .expect("a refused sign-in is an error")
        .to_string();
    assert!(why.contains("authenticate"), "{why}");
    let asked = fs::read_to_string(t.join("asked")).unwrap();
    assert_eq!(asked.lines().count(), 2, "{asked}");
}

#[test]
fn the_live_list_starts_agy_on_the_key_only_with_the_key_and_on_the_sign_in_with_none() {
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
        "#!/bin/sh\n[ -f \"$HOME/key\" ] || exit 44\ncat \"$HOME/key\"\n".into(),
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
    assert!(agy::read_live(&t, true).is_err());
    assert!(!t.join("got").exists(), "no key: agy never started");
    fs::write(t.join("key"), "gem-made-up\n").unwrap();
    assert!(
        agy::read_live(&t, true).is_err(),
        "the stand-in gives no reply"
    );
    assert_eq!(
        fs::read_to_string(t.join("got")).unwrap(),
        "key=gem-made-up\n"
    );
    fs::remove_file(t.join("key")).unwrap();
    assert!(agy::read_live(&t, false).is_err());
    assert_eq!(
        fs::read_to_string(t.join("got")).unwrap(),
        "key=gem-made-up\nkey=none\n",
        "on the sign-in agy starts with no key, and the keychain is not asked"
    );
}
