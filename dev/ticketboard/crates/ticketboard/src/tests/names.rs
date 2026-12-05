use serde_json::{json, Value};

use super::*;

fn names() -> Value {
    let listed = [
        ("ABC-100", "INV-7: a"),
        ("ABC-110", "INV-8: b"),
        ("ABC-130", "c"),
    ];
    let shown = Some(("INV-7", &["ABC-100", "ABC-101"][..]));
    Names::of("invoices", shown, &listed, None).to_json()
}

fn due(repo: &str, shown: Option<(&str, &[&str])>, me: Option<&str>) -> String {
    let listed = [("ABC-110", "INV-8: b"), ("ABC-130", "c")];
    Names::of(repo, shown, &listed, me).due
}

#[test]
fn a_story_names_the_session_after_its_number_else_its_key_then_the_repo() {
    assert_eq!(session_name("INV-7", "invoices"), "INV-7-invoices");
    assert_eq!(session_name("INV-7", ""), "INV-7");
    let got = names();
    assert_eq!(got["own"], "INV-7-invoices");
    assert_eq!(got["repo"], "invoices");
    assert_eq!(
        got["keys"],
        json!({"ABC-100": "INV-7-invoices", "ABC-101": "INV-7-invoices", "ABC-110": "INV-8-invoices",
            "ABC-130": "ABC-130-invoices"})
    );
    assert_eq!(got["due"], "");
    let none = Names::of("invoices", None, &[("ABC-110", "INV-8: b")], None);
    assert_eq!(none.own, "");
    assert_eq!(none.keys["ABC-110"], "INV-8-invoices");
}

#[test]
fn a_session_still_named_the_old_way_is_due_the_name_with_the_repo() {
    let shown = || Some(("INV-7", &["ABC-100"][..]));
    assert_eq!(due("invoices", shown(), Some("INV-7")), "INV-7-invoices");
    assert_eq!(
        due("invoices", shown(), Some("ABC-130")),
        "ABC-130-invoices"
    );
    assert_eq!(due("invoices", None, Some("INV-8")), "INV-8-invoices");
    assert_eq!(due("invoices", shown(), Some("ABC-100")), "");
    assert_eq!(due("invoices", shown(), None), "");
    assert_eq!(due("", shown(), Some("INV-7")), "");
}

#[test]
fn a_typed_key_gives_its_name_only_from_the_person() {
    let names = names();
    let typed = |prompt: &str, source: Option<&str>| named(&names, prompt, source);
    let own = ("INV-7-invoices".to_string(), false);
    assert_eq!(typed("/ticket-workflow ABC-101", None), own);
    assert_eq!(typed("/ticket-workflow ABC-101", Some("user")), own);
    assert_eq!(typed("/ticket-workflow ABC-101", Some("")), own);
    assert_eq!(typed("  /ticket-workflow \t start  abc-101", None), own);
    assert_eq!(
        typed("/ticket-workflow start abc-500", None),
        ("ABC-500-invoices".to_string(), false)
    );
    for (prompt, source) in [
        ("let us work on ABC-110", None),
        ("/ticket-workflow ABC-110x", None),
        ("/ticket-workflow ABC-110_", None),
        ("/ticket-workflow start", None),
        ("/ticket-workflow ABC-110", Some("cli")),
    ] {
        assert_eq!(typed(prompt, source), (String::new(), false), "{prompt:?}");
    }
}

#[test]
fn the_start_prompt_gives_the_name_from_any_source_and_says_started() {
    let names = names();
    let start = "Use the ticket-workflow skill: let's work on ABC-110";
    assert_eq!(
        named(&names, start, Some("cli")),
        ("INV-8-invoices".to_string(), true)
    );
    assert_eq!(
        named(&names, start, None),
        ("INV-8-invoices".to_string(), true)
    );
    for prompt in [
        "please use the ticket-workflow skill to work on ABC-110",
        "Use the ticket-workflow skill: tell me about ABC-110",
    ] {
        assert_eq!(
            named(&names, prompt, None),
            (String::new(), false),
            "{prompt:?}"
        );
    }
    assert_eq!(named(&Value::Null, start, None), (String::new(), true));
}

#[test]
fn the_word_answers_one_json_line() {
    let said = word(r#"{"names":null,"prompt":"hello","source":null}"#).expect("an answer");
    assert_eq!(said, "{\"name\":\"\",\"started\":false}\n");
    let typed = json!({"names": names(), "prompt": "/ticket-workflow ABC-110", "source": null});
    assert_eq!(
        word(&typed.to_string()).expect("an answer"),
        "{\"name\":\"INV-8-invoices\",\"started\":false}\n"
    );
    assert!(matches!(word("not json"), Err(Error::WrongCall)));
}
