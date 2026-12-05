use super::Environment;
use serde_json::json;

#[test]
fn a_line_round_trips_and_a_pattern_needs_one_capture() {
    let line = r"dev | acme/deploys | shop/dev.yaml | tag: (\S+)";
    let found = Environment::of_line(line).expect("a good line");
    assert_eq!(found.line(), line);
    assert_eq!(Environment::of(&found.json()), Some(found.clone()));
    assert_eq!(
        found.revision("image:\n  tag: v1.4.2\n"),
        Some("v1.4.2".into())
    );
    assert_eq!(found.revision("nothing here"), None);

    for pattern in ["tag: \\S+", "(a)(b)"] {
        let one = Environment {
            pattern: pattern.into(),
            ..found.clone()
        };
        assert!(one.problem().is_some(), "{pattern}");
    }
    assert!(Environment::of_line("dev | acme/deploys").is_err());
    assert!(Environment::of_line("dev | deploys | f.yaml | (x)").is_err());
    assert_eq!(Environment::of(&json!({"name": "dev"})), None);
}
