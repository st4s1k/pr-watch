use super::*;
use crate::temp::Temp;

const FILE: &str = ".config/ticketboard/config.json";

#[test]
fn the_tickets_dir_is_read_and_home_tickets_is_the_default() {
    let home = Temp::new();
    assert_eq!(Config::read(&home.0).tickets_dir, home.0.join("tickets")); // no file
    home.put(FILE, r#"{"jira_site": "https://jira.example"}"#);
    assert_eq!(Config::read(&home.0).tickets_dir, home.0.join("tickets")); // no key
    home.put(
        FILE,
        r#"{"tickets_dir": "/work/tickets", "jira_site": "https://jira.example/"}"#,
    );
    let config = Config::read(&home.0);
    assert_eq!(config.tickets_dir, PathBuf::from("/work/tickets"));
    assert_eq!(config.jira_site, "https://jira.example");
    home.put(FILE, r#"{"tickets_dir": "~/Workspace/tickets"}"#);
    assert_eq!(
        Config::read(&home.0).tickets_dir,
        home.0.join("Workspace/tickets") // ~/ is the home
    );
    home.put(FILE, "not json");
    assert_eq!(Config::read(&home.0).tickets_dir, home.0.join("tickets")); // a broken file is no file
}
