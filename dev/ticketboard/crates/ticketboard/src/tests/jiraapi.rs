use super::*;
use crate::fake::config;
use crate::temp::Temp;

const FILE: &str = ".config/jira/credentials";

#[test]
fn a_missing_credentials_file_is_no_login_in_one_line() {
    let home = Temp::new();
    for site in ["", "https://jira.example"] {
        let Err(Fail::NoLogin(line)) = Jira::open_in(&home.0, &config(site)) else {
            panic!("a login with no credentials file");
        };
        assert_eq!(
            line,
            "no Jira login: write JIRA_SITE, JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials"
        );
    }
    home.put(FILE, "JIRA_EMAIL=me@example.com\n"); // no token
    assert!(matches!(
        Jira::open_in(&home.0, &config("https://jira.example")),
        Err(Fail::NoLogin(_))
    ));
}

#[test]
fn the_site_is_the_credentials_one_else_the_configs() {
    let home = Temp::new();
    home.put(
        FILE,
        "JIRA_SITE=\"https://one.example/\"\nJIRA_EMAIL = me@example.com\nexport JIRA_TOKEN='t'\n",
    );
    let jira = Jira::open_in(&home.0, &config("https://two.example")).expect("a login");
    assert_eq!(jira.site(), "https://one.example"); // the credentials' site, no slash at the end
    home.put(FILE, "JIRA_EMAIL=me@example.com\nJIRA_TOKEN=t\n");
    let jira = Jira::open_in(&home.0, &config("https://two.example/")).expect("a login");
    assert_eq!(jira.site(), "https://two.example"); // else the config's
    assert!(matches!(
        Jira::open_in(&home.0, &config("")),
        Err(Fail::NoLogin(_)) // no site anywhere
    ));
}
