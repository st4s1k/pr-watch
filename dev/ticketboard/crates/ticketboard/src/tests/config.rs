use super::*;
use crate::temp::Temp;

const FILE: &str = ".config/ticketboard/config.json";

#[test]
fn the_tickets_dir_is_read_and_home_tickets_is_the_default() {
    let home = Temp::new();
    assert_eq!(
        Config::read(&home.0).unwrap().tickets_dir,
        home.0.join("tickets")
    );
    home.put(FILE, "   \n\t ");
    assert_eq!(
        Config::read(&home.0).unwrap().tickets_dir,
        home.0.join("tickets")
    );
    home.put(FILE, r#"{"jira_site": "https://jira.example"}"#);
    assert_eq!(
        Config::read(&home.0).unwrap().tickets_dir,
        home.0.join("tickets")
    );
    home.put(FILE, r#"{"tickets_dir": 42}"#);
    assert_eq!(
        Config::read(&home.0).unwrap().tickets_dir,
        home.0.join("tickets")
    );
    home.put(
        FILE,
        r#"{"tickets_dir": "/work/tickets", "jira_site": "https://jira.example/"}"#,
    );
    let config = Config::read(&home.0).unwrap();
    assert_eq!(config.tickets_dir, PathBuf::from("/work/tickets"));
    assert_eq!(config.jira_site, "https://jira.example");
    home.put(FILE, r#"{"tickets_dir": "~/Workspace/tickets"}"#);
    assert_eq!(
        Config::read(&home.0).unwrap().tickets_dir,
        home.0.join("Workspace/tickets")
    );
    home.put(FILE, "not json");
    let err = Config::read(&home.0).unwrap_err().to_string();
    assert!(err.contains(FILE), "{err}");
    assert!(err.contains("Fix or delete it."), "{err}");
}

#[test]
fn an_unreadable_or_non_object_config_returns_an_error() {
    let home = Temp::new();
    home.put(FILE, "[]");
    let err = Config::read(&home.0).unwrap_err().to_string();
    assert!(err.contains(FILE), "{err}");
    assert!(err.contains("expected a JSON object"), "{err}");

    fs::write(home.0.join(FILE), [0xff, 0xfe]).unwrap();
    let err = Config::read(&home.0).unwrap_err().to_string();
    assert!(err.contains(FILE), "{err}");
    assert!(err.contains("Fix or delete it."), "{err}");
}
