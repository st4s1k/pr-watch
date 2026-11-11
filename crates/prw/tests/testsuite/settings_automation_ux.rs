//! Settings › Automation after its ux-check (`dev/specs/settings-ux-check.md`): a link drawn as a button has a button's
//! box. The `--btn-*` tokens of `dashboard/ui/tokens.css` reach `a.button` as they reach `button`. Runs in headless
//! Chrome against the real server (`common/browser.rs`).
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

#[test]
fn the_jira_link_beside_needs_jira_is_a_button() {
    let (_s, server) = started();
    let script = r#"
  const link = document.querySelector('.jira-line a.button'), style = getComputedStyle(link);
  return {edge: style.borderTopWidth, pad: style.paddingLeft, height: link.getBoundingClientRect().height,
    href: link.getAttribute('href')};"#;
    let Some(got) = browser::run_at(&server, "/settings/automation", 1240, script) else {
        return;
    };
    assert_eq!(got["edge"], "1px", "{got}");
    assert_eq!(got["pad"], "14px", "{got}");
    assert!(got["height"].as_f64().unwrap() >= 24.0, "{got}");
    assert!(
        got["href"].as_str().unwrap().contains("/settings/jira"),
        "{got}"
    );
}
