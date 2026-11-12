//! The words of the judge PR Watch wakes for a stuck session, `prw watch <word> <session> ...`, typed. Each is parsed
//! once, by `Action::parse`. A call in a shape no word of the judge takes parses into the usage line (`Parsed`).
use super::Parsed;
use crate::wire::usage;

/// One word of the judge: the session it names and the move it asks for. A move in a wrong shape is said after
/// the judge is checked against the session, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct Watch<'a> {
    pub id: &'a str,
    pub asks: Parsed<WatchMove<'a>>,
}

/// What the judge asks for about a session.
#[derive(Debug, PartialEq, Eq)]
pub enum WatchMove<'a> {
    Log,
    Note(&'a [&'a str]),
    Tell(&'a [&'a str]),
    Resume,
    Close(&'a [&'a str]),
}

const USAGE: &str =
    "prw watch log <session>, prw watch note|tell|close <session> \"<text>\", prw watch resume <session>";

/// The words after `watch`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Watch<'a>> {
    let [word, id, more @ ..] = rest else {
        return Err(usage(USAGE));
    };
    let asks = match (*word, more) {
        ("log", []) => Ok(WatchMove::Log),
        ("note", why) if !why.is_empty() => Ok(WatchMove::Note(why)),
        ("tell", text) if !text.is_empty() => Ok(WatchMove::Tell(text)),
        ("resume", []) => Ok(WatchMove::Resume),
        ("close", why) if !why.is_empty() => Ok(WatchMove::Close(why)),
        _ => Err(usage(USAGE)),
    };
    Ok(Watch { id, asks })
}

#[cfg(test)]
mod tests {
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
}
