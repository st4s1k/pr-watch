//! Settings wears its look: the page's security rule lets the stylesheet it links load. End to end: `prw serve` runs as
//! a program in the sandbox with the fake gh.
use crate::common;

use common::server::{Reply, Server};
use common::PRW;
use testkit::Sandbox;

fn header(reply: &Reply, name: &str) -> String {
    let prefix = format!("{name}:");
    reply
        .head
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with(&prefix))
        .map(|line| line[prefix.len()..].trim().to_string())
        .unwrap_or_default()
}

#[test]
fn the_security_rule_lets_the_stylesheet_the_page_links_load() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": []}"#);
    let server = Server::start(&s, &[]);
    let page = server.page("/settings/general");
    let href = page
        .body
        .split("rel=\"stylesheet\" href=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the page links a stylesheet")
        .to_string();
    assert!(href.starts_with('/'), "own server: {href}");
    let rule = header(&page, "content-security-policy");
    let style_src = rule
        .split(';')
        .find(|part| part.trim().starts_with("style-src"))
        .expect("the rule has a style-src");
    assert!(style_src.contains("'self'"), "style-src: {style_src}");
    let sheet = server.get(&href);
    assert_eq!(sheet.code, 200);
    assert!(header(&sheet, "content-type").starts_with("text/css"));
}
