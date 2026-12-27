use super::*;

#[test]
fn secrets_are_blanked_wherever_they_sit() {
    let github = concat!("ghp_", "abcdefghijklmnopqrstuvwx");
    let github_oauth = concat!("gho_", "abcdefghijklmnopqrstuvwx");
    let github_pat = concat!("github_pat_", "abcdefghijklmnopqrstuvwx");
    let slack = concat!("xox", "b-abcdefghijkl");
    let atlassian = concat!("ATATT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let anthropic = concat!("sk-ant-", "api03-abcdefghijklmnopqrstuvwxyz");
    let google = concat!("AIza", "SyAbCdEfGhIjKlMnOpQrStUvWxYz0123456");
    let url_token = "tok987654321";

    for (text, hidden) in [
        (format!("the token {github} was refused"), vec![github]),
        (format!("oauth {github_oauth} failed"), vec![github_oauth]),
        (format!("pat {github_pat} failed"), vec![github_pat]),
        (format!("slack {slack} failed"), vec![slack]),
        (
            "Authorization: token abcd1234".to_string(),
            vec!["abcd1234"],
        ),
        (
            "Authorization: Bearer abcdefghijklmnop".to_string(),
            vec!["abcdefghijklmnop"],
        ),
        (
            "clone https://me:hunter2@host.test/repo".to_string(),
            vec!["hunter2"],
        ),
        (
            "GET /x?access_token=abc123&page=2".to_string(),
            vec!["abc123"],
        ),
        ("GET /x?token=abc123".to_string(), vec!["abc123"]),
        ("GH_TOKEN=abc123".to_string(), vec!["abc123"]),
        (r#"{"password": "abc123"}"#.to_string(), vec!["abc123"]),
        (format!("jira said {atlassian} failed"), vec![atlassian]),
        (format!("key {anthropic} refused"), vec![anthropic]),
        (format!("key={google}"), vec![google]),
        (
            format!("clone https://{url_token}@host.example/org/repo.git"),
            vec![url_token],
        ),
        (
            r#"{"token":"aaaa","password":"bbbb"}"#.to_string(),
            vec!["aaaa", "bbbb"],
        ),
        (
            r#"{"ok":true,"token":"aaaa","password":"bbbb"}"#.to_string(),
            vec!["aaaa", "bbbb"],
        ),
    ] {
        let said = Redact(&text).text();
        assert!(said.contains(Redact::BLANK), "{text} -> {said}");
        assert!(!said.contains("<<secret>>"), "{text} -> {said}");
        for secret in hidden {
            assert!(!said.contains(secret), "{text} -> {said}");
        }
    }

    assert_eq!(
        Redact(r#"{"token":"aaaa","password":"bbbb"}"#).text(),
        r#"{"token":"<secret>","password":"<secret>"}"#
    );
    assert_eq!(
        Redact(r#"{"ok":true,"token":"aaaa","password":"bbbb"}"#).text(),
        r#"{"ok":true,"token":"<secret>","password":"<secret>"}"#
    );
    assert_eq!(
        Redact(concat!(
            "jira said ",
            "ATATT",
            "3xFfGF0aBcDeFgHiJkLmNoPqR== failed"
        ))
        .text(),
        "jira said <secret> failed"
    );
    assert_eq!(
        Redact("clone https://tok987654321@host.example/org/repo.git").text(),
        "clone https://<secret>@host.example/org/repo.git"
    );

    for plain in [
        "the push of orders failed",
        "commit 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b",
        "https://host.example/org/repo/pull/42",
        "https://host.example/path?a=b@c",
    ] {
        assert_eq!(Redact(plain).text(), plain);
    }
}

#[test]
fn a_secret_that_ends_in_a_letter_of_more_than_one_byte_is_blanked() {
    assert_eq!(
        Redact("password: \u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}").text(),
        "password: <secret>"
    );
}

#[test]
fn a_token_after_a_token_start_that_is_too_short_is_still_blanked() {
    assert_eq!(
        Redact(concat!("ghp_**", "ghp_", "abcdefghijklmnopqrstuvwx")).text(),
        "ghp_**<secret>"
    );
}

#[test]
fn the_token_table_keeps_its_eleven_prefixes_and_lengths() {
    let table: Vec<(&str, usize)> = Redact::tokens().collect();
    assert_eq!(
        table,
        [
            ("ghp_", 16),
            ("gho_", 16),
            ("ghu_", 16),
            ("ghs_", 16),
            ("ghr_", 16),
            ("github_pat_", 20),
            ("xox", 10),
            ("ATATT", 16),
            ("ATCTT", 16),
            ("sk-ant-", 16),
            ("AIza", 20),
        ]
    );
}

#[test]
fn missed_auth_query_jwt_pem_and_array_patterns_are_blanked() {
    let atctt = concat!("ATCTT", "3xFfGF0aBcDeFgHiJkLmNoPqR==");
    let jwt = concat!(
        "eyJ",
        "hbGciOiJIUzI1NiJ9.",
        "eyJ",
        "zdWIiOiIxMjM0NTY3ODkwIn0.",
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
    );
    let basic_b64 = "dXNlcjpwYXNz";
    let bearer_tok = "tokValue1234567890";
    let pem_multi = concat!(
        "-----BEGIN ",
        "RSA PRIVATE KEY-----\n",
        "MIIEowIBAAKCAQEA0123456789abcdef\n",
        "-----END ",
        "RSA PRIVATE KEY-----"
    );
    let pem_inline = concat!(
        "{\"private_key\":\"-----BEGIN ",
        "PRIVATE KEY-----\\n",
        "MIIEvQIBADANBg\\n",
        "-----END ",
        "PRIVATE KEY-----\"}"
    );
    let pem_trunc = concat!(
        "{\"key\":\"-----BEGIN ",
        "EC PRIVATE KEY-----\\n",
        "MHcCAQEEtruncatedbody\"}"
    );
    let pem_pub = concat!(
        "-----BEGIN PUBLIC KEY-----\n",
        "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A\n",
        "-----END PUBLIC KEY-----"
    );

    assert_eq!(
        Redact(&format!(r#"{{"Authorization": "Bearer {bearer_tok}"}}"#)).text(),
        r#"{"Authorization": "Bearer <secret>"}"#
    );
    assert_eq!(
        Redact(&format!(r#"{{"Authorization": "Basic {basic_b64}"}}"#)).text(),
        r#"{"Authorization": "Basic <secret>"}"#
    );
    assert_eq!(
        Redact(&format!(r#"{{"Authorization":"Basic {basic_b64}"}}"#)).text(),
        r#"{"Authorization":"Basic <secret>"}"#
    );
    assert_eq!(
        Redact(&format!(r#"{{"Authorization":"Bearer {bearer_tok}"}}"#)).text(),
        r#"{"Authorization":"Bearer <secret>"}"#
    );
    assert_eq!(
        Redact(&format!("Authorization:Bearer {bearer_tok}")).text(),
        "Authorization:Bearer <secret>"
    );
    assert_eq!(
        Redact(&format!("Authorization:Bearer{bearer_tok}")).text(),
        "Authorization:<secret>"
    );
    assert_eq!(
        Redact(&format!("Authorization:Basic{basic_b64}")).text(),
        "Authorization:<secret>"
    );
    assert_eq!(
        Redact(&format!("Basic {basic_b64}")).text(),
        "Basic <secret>"
    );
    assert_eq!(
        Redact("Basic authentication failed").text(),
        "Basic authentication failed"
    );
    assert_eq!(Redact("Basic HTTP checks").text(), "Basic HTTP checks");

    assert_eq!(
        Redact("GET /v1?api_key=k1&Token=t2&Access_Token=a3&Client_Secret=c4&page=2").text(),
        "GET /v1?api_key=<secret>&Token=<secret>&Access_Token=<secret>&Client_Secret=<secret>&page=2"
    );
    assert_eq!(
        Redact(&format!("jwt={jwt} done")).text(),
        "jwt=<secret> done"
    );
    assert_eq!(
        Redact(&format!("scoped {atctt} refused")).text(),
        "scoped <secret> refused"
    );
    assert_eq!(
        Redact(&format!("before\n{pem_multi}\nafter")).text(),
        "before\n<secret>\nafter"
    );
    assert_eq!(Redact(pem_inline).text(), r#"{"private_key":"<secret>"}"#);
    assert_eq!(Redact(pem_trunc).text(), r#"{"key":"<secret>"}"#);
    assert_eq!(Redact(pem_pub).text(), pem_pub);

    for (raw, want) in [
        ("apikey=abc123", "apikey=<secret>"),
        ("X-Api-Key: abc123", "X-Api-Key: <secret>"),
        ("private_key=abc123", "private_key=<secret>"),
        ("private-key: abc123", "private-key: <secret>"),
        ("client_secret=abc123", "client_secret=<secret>"),
        ("client-secret: abc123", "client-secret: <secret>"),
        ("access_key=abc123", "access_key=<secret>"),
        ("access-key: abc123", "access-key: <secret>"),
        ("Authorization: rawval123", "Authorization: <secret>"),
        ("Cookie: sid=xyz789", "Cookie: <secret>"),
        ("credential=abc123", "credential=<secret>"),
    ] {
        assert_eq!(Redact(raw).text(), want, "{raw}");
    }

    assert_eq!(
        Redact(r#"[{"token":"aaaa"}]"#).text(),
        r#"[{"token":"<secret>"}]"#
    );
    assert_eq!(
        Redact(r#"{"items":[{"token":"aaaa"}]}"#).text(),
        r#"{"items":[{"token":"<secret>"}]}"#
    );
    assert_eq!(
        Redact(r#"{"token":["aaaa"]}"#).text(),
        r#"{"token":["<secret>"]}"#
    );
}

#[test]
fn compact_json_and_basic_prose_stay_valid_and_redacted() {
    let basic_b64 = "dXNlcjpwYXNz";
    let bearer_tok = "tokValue1234567890";

    assert_eq!(
        Redact(r#"{"Authorization":"Bearer tok123","ok":true}"#).text(),
        r#"{"Authorization":"Bearer <secret>","ok":true}"#
    );
    assert_eq!(
        Redact(r#"{"msg":"token: val","id":1}"#).text(),
        r#"{"msg":"token: <secret>","id":1}"#
    );
    assert_eq!(
        Redact(&format!(r#"{{"msg":"see Basic {basic_b64}","ok":true}}"#)).text(),
        r#"{"msg":"see Basic <secret>","ok":true}"#
    );
    assert_eq!(
        Redact(&format!(
            r#"{{"msg":"see Bearer {bearer_tok}","token":"aaaa","ok":true}}"#
        ))
        .text(),
        r#"{"msg":"see Bearer <secret>","token":"<secret>","ok":true}"#
    );
    assert_eq!(Redact("Basic YWJjOmRlZg==").text(), "Basic <secret>");

    for prose in [
        "Basic Settings",
        "Basic Authentication",
        "Basic Overview",
        "Basic 20261226",
        "Basic SETTINGS",
    ] {
        assert_eq!(Redact(prose).text(), prose, "{prose}");
    }
}

#[test]
fn open_scheme_after_any_secret_key_and_equals_is_redacted() {
    assert_eq!(
        Redact("Authorization=Bearer tok123").text(),
        "Authorization=Bearer <secret>"
    );
    assert_eq!(
        Redact("Authorization=Basic dXNlcjpwYXNz").text(),
        "Authorization=Basic <secret>"
    );
    assert_eq!(
        Redact(r#"{"credential":"token secret123"}"#).text(),
        r#"{"credential":"token <secret>"}"#
    );
    assert_eq!(
        Redact("password: token secret123").text(),
        "password: token <secret>"
    );
    assert_eq!(
        Redact(r#"{"token":"Bearer short1"}"#).text(),
        r#"{"token":"Bearer <secret>"}"#
    );
    assert_eq!(
        Redact(r#"{"items":[{"token":"Bearer short1"}]}"#).text(),
        r#"{"items":[{"token":"Bearer <secret>"}]}"#
    );
    assert_eq!(
        Redact(r#"{"ok":true,"password": "token secret123"}"#).text(),
        r#"{"ok":true,"password": "token <secret>"}"#
    );
}

#[test]
fn every_prefix_in_the_table_is_followed_by_a_char_no_token_holds() {
    for entry in Redact::TOKENS.split(' ') {
        let (prefix, _) = entry.split_once(':').unwrap();
        let after = Redact::TOKENS.find(entry).unwrap() + prefix.len();
        let next = Redact::TOKENS[after..].chars().next().unwrap();
        assert!(!Redact::token_char(next), "{prefix} is followed by {next}");
    }
}

#[test]
fn redact_output_handles_json_multiline_non_strings_escaped_quotes_and_ndjson() {
    let env_json = r#"{"output":"FOO=1\nAPI_KEY=supersecret123\nBAR=2","version":1}"#;
    let env_clean = Redact::redact_output(env_json);
    let env_val: Value = serde_json::from_str(&env_clean).expect("valid json");
    assert_eq!(env_val["output"], "FOO=1\nAPI_KEY=<secret>\nBAR=2");
    assert_eq!(env_val["version"], 1);
    assert!(!env_clean.contains("supersecret123"), "{env_clean}");

    let spaced_json = r#"{"output":"password: hunter2\nnext=ok"}"#;
    let spaced_clean = Redact::redact_output(spaced_json);
    let spaced_val: Value = serde_json::from_str(&spaced_clean).expect("valid json");
    assert_eq!(spaced_val["output"], "password: <secret>\nnext=ok");

    let non_string = r#"{"has_token":true,"token":null,"max_token":3,"empty_secret":""}"#;
    let non_string_clean = Redact::redact_output(non_string);
    let non_string_val: Value = serde_json::from_str(&non_string_clean).expect("valid json");
    assert_eq!(non_string_val["has_token"], true);
    assert!(non_string_val["token"].is_null());
    assert_eq!(non_string_val["max_token"], 3);
    assert_eq!(non_string_val["empty_secret"], "");

    let quoted_json = r#"{"line":"password: \"hunter2\"","version":1}"#;
    let quoted_clean = Redact::redact_output(quoted_json);
    let quoted_val: Value = serde_json::from_str(&quoted_clean).expect("valid json");
    assert_eq!(quoted_val["line"], "password: \"<secret>\"");
    assert_eq!(quoted_val["version"], 1);

    let structured = r#"{"Authorization":"Bearer tokValue1234567890","nested":{"api_key":"k1","token":["s1","s2"]}}"#;
    let structured_clean = Redact::redact_output(structured);
    let structured_val: Value = serde_json::from_str(&structured_clean).expect("valid json");
    assert_eq!(structured_val["Authorization"], "Bearer <secret>");
    assert_eq!(structured_val["nested"]["api_key"], "<secret>");
    assert_eq!(structured_val["nested"]["token"][0], "<secret>");
    assert_eq!(structured_val["nested"]["token"][1], "<secret>");

    let nested_raw = serde_json::json!({
        "body": r#"{"has_token":true,"output":"FOO=1\nAPI_KEY=nestedsecret123"}"#
    })
    .to_string();
    let nested_clean = Redact::redact_output(&nested_raw);
    let nested_val: Value = serde_json::from_str(&nested_clean).expect("valid outer json");
    let inner_val: Value =
        serde_json::from_str(nested_val["body"].as_str().unwrap()).expect("valid inner json");
    assert_eq!(inner_val["has_token"], true);
    assert_eq!(inner_val["output"], "FOO=1\nAPI_KEY=<secret>");

    let ndjson = "{\"output\":\"API_KEY=sec1\"}\n{\"has_token\":true,\"token\":null}\n";
    let ndjson_clean = Redact::redact_output(ndjson);
    let lines: Vec<Value> = ndjson_clean
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid ndjson line"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["output"], "API_KEY=<secret>");
    assert_eq!(lines[1]["has_token"], true);
    assert!(lines[1]["token"].is_null());
}
