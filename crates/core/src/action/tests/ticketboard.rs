use super::*;

#[test]
fn a_probe_parses_into_its_folder() {
    assert_eq!(parse(&["probe", "."]), Ok(Ticketboard::Probe(".")));
}

#[test]
fn any_other_form_says_how_it_is_written() {
    for rest in [&[][..], &["probe"], &["probe", "a", "b"], &["board"]] {
        let line = parse(rest).expect_err("not a form of prw ticketboard").line;
        assert_eq!(
            line,
            "that is not how prw ticketboard is written: prw ticketboard probe <folder>"
        );
    }
}
