use super::*;

#[test]
fn the_hours_parse_into_the_switch_or_the_window_as_said() {
    assert_eq!(parse(&["on"]), Ok(Hours::On));
    assert_eq!(parse(&["off"]), Ok(Hours::Off));
    assert_eq!(
        parse(&["8:30", "17:00"]),
        Ok(Hours::Window {
            from: "8:30",
            to: "17:00"
        })
    );
}

#[test]
fn any_other_shape_parses_into_the_usage_line() {
    for rest in [&[][..], &["08:00"], &["08:00", "19:00", "on"]] {
        assert_eq!(parse(rest), Err(usage(USAGE)), "{rest:?}");
    }
}
