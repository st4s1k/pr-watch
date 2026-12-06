use super::*;
use crate::store;
use crate::wire::Failure;
use std::path::Path;

#[test]
fn valid_git_logins_parse_display_and_match_case() {
    for raw in ["octocat", "dependabot[bot]", "a_b-1", "me.acme"] {
        let login: GitLogin = raw.parse().unwrap();
        assert_eq!(login.as_str(), raw);
        assert_eq!(login.to_string(), raw);
    }
    let upper: GitLogin = "OctoCat".parse().unwrap();
    let lower: GitLogin = "octocat".parse().unwrap();
    assert!(upper.eq_ignore_ascii_case(&lower));
    assert!(!upper.eq_ignore_ascii_case(&"someone".parse().unwrap()));
}

#[test]
fn invalid_git_logins_are_rejected() {
    for raw in [
        "", "a b", "a:b", "a@b", "a/b", "a\\b", "../x", "a\nb", ".", "..", "a..b", ".a", "a.",
    ] {
        let bad = raw.parse::<GitLogin>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{raw} is not a git login"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}

#[test]
fn git_login_roundtrips_json_and_sqlite() {
    let login: GitLogin = "dependabot[bot]".parse().unwrap();
    let json = serde_json::to_string(&login).unwrap();
    assert_eq!(json, "\"dependabot[bot]\"");
    assert_eq!(serde_json::from_str::<GitLogin>(&json).unwrap(), login);
    assert!(serde_json::from_str::<GitLogin>("\"a:b\"").is_err());

    let conn = store::open(Path::new(":memory:")).unwrap();
    conn.execute("CREATE TABLE t (login TEXT NOT NULL)", [])
        .unwrap();
    conn.execute("INSERT INTO t (login) VALUES (?1)", [&login])
        .unwrap();
    let got: GitLogin = conn
        .query_row("SELECT login FROM t", [], |r| r.get(0))
        .unwrap();
    assert_eq!(got, login);
}
