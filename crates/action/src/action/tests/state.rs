use super::*;
use prw_types::binary::Binary;

#[test]
fn a_word_of_the_door_parses_into_its_table_and_its_key() {
    assert_eq!(
        parse(&["move", "pr", "orders#7", "pushed"]),
        Ok(State::Move {
            tbl: "pr",
            key: "orders#7",
            event: "pushed"
        })
    );
    assert_eq!(parse(&["list"]), Ok(State::List(None)));
    assert_eq!(parse(&["list", "pr"]), Ok(State::List(Some("pr"))));
    assert_eq!(
        parse(&["forget", "pr", "orders#7"]),
        Ok(State::Forget {
            tbl: "pr",
            key: "orders#7"
        })
    );
}

#[test]
fn a_move_in_a_wrong_shape_says_how_a_move_is_written_and_any_other_shape_names_the_words() {
    assert_eq!(
        parse(&["move", "pr"]),
        Err(usage(Binary::said(State::MOVE)))
    );
    for rest in [&[][..], &["list", "pr", "more"], &["forget", "pr"]] {
        let line = parse(rest).expect_err("no word of the door").line;
        assert!(
            line.starts_with("usage: ticket-workflow state move | list [<table>] | moves"),
            "{rest:?}: {line}"
        );
    }
}
