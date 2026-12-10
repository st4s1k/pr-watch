use super::*;
use prw_types::binary::Binary;

#[test]
fn a_word_of_the_flow_parses_into_its_pr_and_its_own_fields() {
    assert_eq!(parse(&["pictures"]), Some(Ok(Flow::Pictures)));
    assert_eq!(
        parse(&["job", "orders#7", "j1", "take"]),
        Some(Ok(Flow::Job {
            key: "orders#7",
            id: "j1",
            verb: "take"
        }))
    );
    assert_eq!(
        parse(&["items", "orders#7"]),
        Some(Ok(Flow::Items("orders#7")))
    );
}

#[test]
fn a_flow_word_in_a_wrong_shape_parses_into_the_usage_line_and_another_word_is_not_the_flows() {
    for rest in [&["pictures", "more"][..], &["done", "orders#7"], &["item"]] {
        assert_eq!(
            parse(rest),
            Some(Err(usage(Binary::said(USAGE)))),
            "{rest:?}"
        );
    }
    for rest in [&[][..], &["move", "pr", "orders#7", "pushed"], &["list"]] {
        assert_eq!(parse(rest), None, "{rest:?}");
    }
}
