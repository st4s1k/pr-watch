use super::*;

#[test]
fn a_check_line_gives_its_status_and_its_urls_and_the_lines_under_it() {
    let text = "Check: AC 5 waits on 404 from https://r.example/a, https://r.example/b\n  - https://r.example/b\n  - `https://r.example/c`\nnot a url\n";
    let found = checks_of(text);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].what.as_str(), found[0].want.as_str()),
        ("AC 5", "404")
    );
    assert_eq!(
        found[0].urls,
        [
            "https://r.example/a",
            "https://r.example/b",
            "https://r.example/c"
        ]
    );
}

#[test]
fn a_bullet_and_a_missing_title_and_a_line_with_no_url() {
    let found = checks_of("- [ ] check: waits on 200 from https://x.example/y\nCheck: AC 1 waits on 200 from nowhere\n");
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].what.as_str(), found[0].want.as_str()),
        ("WORK.md", "200")
    );
}
const A: &str = "https://registry.example/schemas/invoice/issued/0.1.60";
const B: &str = "https://registry.example/schemas/invoice/issued/0.1.60/revision";

fn one(text: &str) -> Vec<(String, String, Vec<String>)> {
    checks_of(text)
        .into_iter()
        .map(|c| (c.what, c.want, c.urls))
        .collect()
}

#[test]
fn a_check_is_a_line_with_its_urls_on_it_or_right_under_it() {
    let plain = (
        String::from("AC 5"),
        String::from("404"),
        vec![A.to_string(), B.to_string()],
    );
    assert_eq!(
        one(&format!("Check: AC 5 waits on 404 from {A}, {B}")),
        std::slice::from_ref(&plain)
    );
    let bullet = format!("- [ ] Check: **AC 5** waits on 404 from `{A}`\n  `{B}`,\n- [ ] then update the status comment");
    assert_eq!(one(&bullet), [plain]);
    // a line with words ends the URLs
    let under = format!("Check: AC 2–3 waits on 200 from\n  - {A}\n  - {B}\n- [ ] see {A} for why");
    assert_eq!(
        one(&under),
        [(
            "AC 2–3".into(),
            "200".into(),
            vec![A.to_string(), B.to_string()]
        )]
    );
    assert!(one(&format!(
        "Check: AC 5 waits on 404 from nothing yet\nCheck AC 5 waits for 404 from {A}"
    ))
    .is_empty());
    assert!(one("").is_empty());
}
