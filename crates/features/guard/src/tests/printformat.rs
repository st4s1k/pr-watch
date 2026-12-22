use super::PrintFormat;

#[test]
fn a_format_prints_text_only_when_no_conversion_takes_a_number() {
    for (format, text_only) in [
        ("", true),
        ("text\\n", true),
        ("100%%", true),
        ("%%d", true),
        ("%s", true),
        ("%b%c%q", true),
        ("%-20s|", true),
        ("%-+ #05.3s", true),
        ("%.s", true),
        ("%5$s", true),
        ("%1$-5.2s", true),
        ("%", false),
        ("%5", false),
        ("%5$", false),
        ("%$s", false),
        ("%z", false),
        ("%d", false),
        ("%s %d", false),
        ("%%%d", false),
        ("%1$d", false),
        ("%x", false),
        ("%5.2f", false),
        ("%n", false),
        ("%*s", false),
        ("%.*s", false),
        ("%1$*2$s", false),
        ("%(%Y)T", false),
    ] {
        assert_eq!(PrintFormat::prints_text_only(format), text_only, "{format}");
    }
}

#[test]
fn an_escape_in_a_format_cannot_hide_a_conversion() {
    for (format, text_only) in [
        ("\\u2713 %s", true),
        ("\\U0001f600", true),
        ("\\\\u0025d", true),
        ("\\u00250", false),
        ("\\u0025d", false),
        ("\\u25 d", false),
        ("\\U00000025d", false),
        ("%\\x64", false),
        ("%\\144", false),
        ("\\%d", false),
        ("\\\\%d", false),
    ] {
        assert_eq!(PrintFormat::prints_text_only(format), text_only, "{format}");
    }
}
