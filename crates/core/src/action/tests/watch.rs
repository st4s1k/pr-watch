use super::*;

#[test]
fn a_word_of_the_judge_parses_into_its_session_and_its_move() {
    assert_eq!(
        parse(&["log", "0a1b2c3d"]),
        Ok(Watch {
            id: "0a1b2c3d",
            asks: Ok(WatchMove::Log)
        })
    );
    assert_eq!(
        parse(&["close", "0a1b2c3d", "it", "loops"]),
        Ok(Watch {
            id: "0a1b2c3d",
            asks: Ok(WatchMove::Close(&["it", "loops"]))
        })
    );
}

#[test]
fn a_wrong_shape_parses_into_the_usage_line_and_keeps_a_session_to_check() {
    for rest in [&[][..], &["log"]] {
        assert_eq!(parse(rest), Err(usage(USAGE)), "{rest:?}");
    }
    for rest in [
        &["note", "0a1b2c3d"][..],
        &["resume", "0a1b2c3d", "more"],
        &["stop", "0a1b2c3d"],
    ] {
        assert_eq!(
            parse(rest),
            Ok(Watch {
                id: "0a1b2c3d",
                asks: Err(usage(USAGE))
            }),
            "{rest:?}"
        );
    }
}
