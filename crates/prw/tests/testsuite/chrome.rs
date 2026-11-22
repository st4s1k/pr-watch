//! One smoke test per page of the web UI, each in headless Chrome against the real server (`common/browser.rs`): the page
//! loads with no console error and each of its tabs draws. The web page gets no new work (egui-window deletes it), so
//! nothing else about it is tested in a browser.
mod smoke {
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// The dashboard's tabs, each pressed in turn: the tab turns on and the page draws under it. The page asks its server
    /// for nothing in a test (its origin is a file's, which no address of the server's can be put in), so the status is
    /// handed to it and the address bar stays as it is.
    const TABS: &str = r#"
  const names = [...document.querySelectorAll('.tab[data-tab]')].map(b => b.dataset.tab);
  const drawn = {};
  for (const name of names) {
    document.querySelector(`.tab[data-tab="${name}"]`).click();
    await sleep(200);
    drawn[name] = {on: document.querySelector('.tab.on')?.dataset.tab, empty: document.getElementById('prs').innerHTML.trim() === ''};
  }
  return {names, drawn, problems};"#;

    #[test]
    fn the_dashboard_loads_with_no_console_error_and_each_tab_draws() {
        let (_s, server) = started();
        let status = browser::body_of(server.api("GET", "/api/status", &json!({})));
        let script =
            format!("history.replaceState = () => {{}}; state = {status}; render();{TABS}");
        let Some(got) = browser::run(&server, "/", &script) else {
            return;
        };
        assert_eq!(got["problems"], json!([]), "console errors: {got}");
        assert_eq!(
            got["names"],
            json!(["all", "api", ":mine", ":tickets"]),
            "the tabs: All, the repo, My PRs and My tickets: {got}"
        );
        for name in names(&got) {
            assert_eq!(
                got["drawn"][&name],
                json!({"on": name, "empty": false}),
                "the {name} tab turns on and draws: {got}"
            );
        }
    }

    /// Settings: every section opens and draws its fields. A section is a page of its own, so each one is a Chrome: four
    /// at a time, or the 14 would take most of two minutes under the suite's load.
    #[test]
    fn settings_loads_with_no_console_error_and_each_section_draws() {
        let (_s, server) = started();
        let script = "return {fields: document.querySelectorAll('.cfgsec').length, problems};";
        let keys: Vec<&str> = prw_pages::sections::SECTIONS
            .iter()
            .map(|s| s.key)
            .collect();
        for group in keys.chunks(4) {
            std::thread::scope(|scope| {
                let runs: Vec<_> = group
                    .iter()
                    .map(|section| {
                        let server = &server;
                        scope.spawn(move || {
                            (
                                section,
                                browser::run(server, &format!("/settings/{section}"), script),
                            )
                        })
                    })
                    .collect();
                for run in runs {
                    let (section, got) = run.join().expect("a section's page runs");
                    let Some(got) = got else {
                        return;
                    };
                    assert_eq!(
                        got["problems"],
                        json!([]),
                        "{section}: console errors: {got}"
                    );
                    assert!(got["fields"].as_u64() > Some(0), "{section} draws: {got}");
                }
            });
        }
    }

    /// The UI kit: the catalogue draws its parts.
    #[test]
    fn the_ui_kit_loads_with_no_console_error_and_draws_its_parts() {
        let (_s, server) = started();
        let script =
            "return {parts: document.querySelectorAll('section[data-part]').length, problems};";
        let Some(got) = browser::run(&server, "/ui-kit", script) else {
            return;
        };
        assert_eq!(got["problems"], json!([]), "console errors: {got}");
        assert!(got["parts"].as_u64() > Some(0), "the parts draw: {got}");
    }

    fn names(got: &Value) -> Vec<String> {
        got["names"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|name| name.as_str().unwrap_or_default().to_string())
            .collect()
    }
}
