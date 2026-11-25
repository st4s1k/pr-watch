// Antigravity's quota: `agy -p "/usage"`'s lines parsed, a line it cannot read or an agy that failed in red, the Quota
// link's tone by the Claude models' share left, and the popup's local times.
mod common;
use prw_dev::quota::{self, popup_rows};
use prw_dev::reader::quota::{parse, Limit, Quota, Span};
use prw_dev::theme::Tone;
use prw_dev::Error;

const OUT: &str = "Gemini Models\tWeekly Limit Remaining\t89%\t2026-11-01T19:26:27Z
Gemini Models\tFive Hour Limit Remaining\t100%\t2026-10-31T03:00:26Z
Claude and GPT models\tWeekly Limit Remaining\t23%\t2026-11-06T16:41:42Z
Claude and GPT models\tFive Hour Limit Remaining\t49%\t2026-10-31T02:41:42Z
Gemini 4 Argon\tGemini 4 Argon Weekly Limit\t0%\t2026-11-01T19:31:56Z
";

fn at(stamp: &str) -> i64 {
    stamp.parse::<jiff::Timestamp>().unwrap().as_second()
}

fn limit(family: &str, span: Span, left: u8) -> Result<Limit, String> {
    Ok(Limit {
        family: family.into(),
        span,
        left: Some(left),
        refill: Some(at("2026-11-06T16:41:42Z")),
    })
}

#[test]
fn the_real_output_gives_five_limits() {
    let got = parse(OUT);
    assert_eq!(got.len(), 5);
    assert_eq!(
        got[0],
        Ok(Limit {
            family: "Gemini Models".into(),
            span: Span::Week,
            left: Some(89),
            refill: Some(at("2026-11-01T19:26:27Z"))
        })
    );
    assert_eq!(
        got[3],
        Ok(Limit {
            family: "Claude and GPT models".into(),
            span: Span::FiveHours,
            left: Some(49),
            refill: Some(at("2026-10-31T02:41:42Z"))
        })
    );
    // a model with a limit of its own: "Weekly" in its limit's words
    assert_eq!(got[4].as_ref().unwrap().span, Span::Week);
    assert_eq!(got[4].as_ref().unwrap().left, Some(0));
}

#[test]
fn a_bad_line_and_a_failed_agy_are_red() {
    let got = parse("Gemini Models\tWeekly Limit Remaining\tlots\t2026-11-01T19:26:27Z\nonly two\tfields\n\nGemini Models\tMonthly Limit\t5%\t2026-11-01T19:26:27Z\nGemini Models\tWeekly Limit Remaining\t5%\tsoon\n");
    assert_eq!(got.len(), 4, "the empty line is no line");
    let why = |i: usize| got[i].as_ref().unwrap_err().clone();
    assert!(
        why(0).contains("lots")
            && why(1).contains("only two")
            && why(2).contains("Monthly")
            && why(3).contains("soon")
    );
    // a failed agy is the popup's red line, with its words
    let rows = popup_rows(
        &Some(Err(Error::Unread("agy: exit 1: not signed in".to_string()))),
        at("2026-10-31T00:00:00Z"),
    );
    assert_eq!(rows.len(), 1);
    assert!(rows[0].red && rows[0].cells[0].contains("not signed in"));
    // a bad limit line is a red row of its own
    let rows = popup_rows(
        &Some(Ok(Quota { at: 0, limits: got })),
        at("2026-10-31T00:00:00Z"),
    );
    assert_eq!(rows.iter().filter(|r| r.red).count(), 4);
    let rows = popup_rows(&None, 0);
    assert!(!rows[0].red && rows[0].cells[0] == "Not read yet");
}

#[test]
fn the_links_tone() {
    let q = |week: u8, five: u8| {
        Some(Ok(Quota {
            at: 0,
            limits: vec![
                limit("Claude and GPT models", Span::Week, week),
                limit("Claude and GPT models", Span::FiveHours, five),
                limit("Gemini Models", Span::Week, 0),
            ],
        }))
    };
    assert_eq!(
        quota::tone(&q(23, 49)),
        Tone::Warn,
        "the real output: 49 % of the 5 hours and 23 % of the week"
    );
    assert_eq!(quota::tone(&q(60, 24)), Tone::Warn);
    assert_eq!(
        quota::tone(&q(25, 49)),
        Tone::Plain,
        "49 % alone is plenty, and 25 is not under 25"
    );
    assert_eq!(quota::tone(&q(60, 0)), Tone::Bad);
    assert_eq!(quota::tone(&q(0, 70)), Tone::Bad);
    assert_eq!(quota::tone(&q(60, 70)), Tone::Plain);
    assert_eq!(quota::tone(&None), Tone::Plain);
    assert_eq!(
        quota::tone(&Some(Err(Error::Unread("agy: gone".into())))),
        Tone::Plain
    );
}

#[test]
fn the_popup_says_local_times() {
    let zone = jiff::tz::TimeZone::get("Europe/Chisinau").unwrap();
    let now = at("2026-10-31T00:55:00+02:00");
    let q = Quota {
        at: now,
        limits: parse(OUT),
    };
    let rows = quota::rows_in(&q, now, &zone);
    let by = |name: &str| {
        rows.iter()
            .find(|r| r.cells[0] == name)
            .unwrap_or_else(|| panic!("no {name} row: {rows:?}"))
            .clone()
    };
    let claude = by("Claude models");
    assert_eq!(claude.cells[1], "49 % left · 04:41"); // 02:41Z is 04:41 in Chisinau, today
    assert_eq!(claude.cells[2], "23 % left · Fri 6 Nov 18:41");
    assert_eq!(by("Gemini").cells[1], "100 % left · 05:00");
    assert_eq!(by("Gemini 4 Argon").cells[2], "0 % left · Sun 1 Nov 21:31");
    assert_eq!(
        by("Gemini 4 Argon").cells[1],
        "",
        "a model with a weekly limit only has no 5 hours"
    );
}

/// The maintainer, 2026-11-04: agy said "Claude and GPT models<TAB>Five Hour Limit Remaining<TAB>disabled" and the popup
/// showed a red error. A disabled limit is read, and its cell says "off"
#[test]
fn a_disabled_limit_is_off_not_an_error() {
    let got = parse("Claude and GPT models\tFive Hour Limit Remaining\tdisabled\nClaude and GPT models\tWeekly Limit Remaining\t23%\t2026-11-06T16:41:42Z\n");
    assert!(got.iter().all(|l| l.is_ok()), "{got:?}");
    let now = at("2026-10-31T00:55:00Z");
    let rows = quota::rows_in(
        &Quota {
            at: now,
            limits: got.clone(),
        },
        now,
        &jiff::tz::TimeZone::UTC,
    );
    assert_eq!(rows.len(), 1, "no red row: {rows:?}");
    assert_eq!(rows[0].cells[1], "off");
    assert!(rows[0].cells[2].starts_with("23 % left"));
    // an off limit is no claim of 0 %: the link's tone reads only the limits that are on (23 % left: amber, not red)
    assert_eq!(
        quota::tone(&Some(Ok(Quota {
            at: now,
            limits: got
        }))),
        Tone::Warn
    );
}
