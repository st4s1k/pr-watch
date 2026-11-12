//! The word of the working hours, `prw auto-review-hours`, typed. It is parsed once, by `Action::parse`.
use super::Parsed;
use crate::wire::usage;

/// What `auto-review-hours` says. A time stays as it was said: the settings check it and write it as HH:MM.
#[derive(Debug, PartialEq, Eq)]
pub enum Hours<'a> {
    On,
    Off,
    /// `<from> <to>`: the hours, and the switch on.
    Window {
        from: &'a str,
        to: &'a str,
    },
}

const USAGE: &str =
    "usage: auto-review-hours <from> <to> | on | off   (local time, 24 h, e.g. 08:00 19:00)";

/// The words after `auto-review-hours`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Hours<'a>> {
    match rest {
        ["on"] => Ok(Hours::On),
        ["off"] => Ok(Hours::Off),
        [from, to] => Ok(Hours::Window { from, to }),
        _ => Err(usage(USAGE)),
    }
}

#[cfg(test)]
mod tests {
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
}
