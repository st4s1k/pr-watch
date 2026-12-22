use prw_dev::links::Links;

#[test]
fn an_origin_of_any_form_gives_its_https_address_and_anything_else_none() {
    for origin in [
        "git@github.com:o/r.git",
        "git@github.com:o/r",
        "ssh://git@github.com/o/r",
        "https://github.com/o/r.git",
        "https://github.com/o/r/\n",
        "git://github.com/o/r",
    ] {
        assert_eq!(Links::web_of(origin), "https://github.com/o/r", "{origin}");
    }
    assert_eq!(Links::web_of("ssh://git@h:22/o/r"), "https://h/o/r");
    for odd in [
        "x",
        "",
        "/home/me/repo",
        "https://h/only",
        "https://h/o/r/extra",
        "git@h:/o/r",
    ] {
        assert_eq!(Links::web_of(odd), "", "{odd}");
    }
}
