// The test for company data (src/session/company.rs): it reads ~/.pr-watch/config.json once and says whether a text names a
// company ticket, repo, org or host, so that text never goes to Antigravity. Every name here is made up, the real config is never read.
use prw_dev::session::company::Company;
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG: &str = r#"{
    "repos": [{"name": "orders", "repo": "acme/acme-orders"}, {"name": "accounts", "repo": "acme/acme-accounts"}],
    "github_host": "git.acme.test",
    "jira_site": "https://acme.atlassian.test",
    "jira_team": "KEY-team",
    "tickets_dir": "~/tickets"
}"#;

fn home(name: &str, config: Option<&str>) -> PathBuf {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("company-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(home.join(".pr-watch")).unwrap();
    fs::create_dir_all(home.join("tickets/acme-orders/OTH-7")).unwrap();
    fs::create_dir_all(home.join("tickets/acme-orders/notes")).unwrap();
    if let Some(config) = config {
        fs::write(home.join(".pr-watch/config.json"), config).unwrap();
    }
    home
}

#[test]
fn a_text_that_names_a_company_ticket_repo_org_or_host_is_company_data() {
    let company = Company::read(&home("names", Some(CONFIG)));
    for text in [
        "KEY-1234",
        "key-5843",
        "Fix KEY-12 now",
        "OTH-7 and OTH-9",
        "acme/acme-orders",
        "ACME/ACME-accounts",
        "see https://git.acme.test/acme/x/pull/4",
        "https://acme.atlassian.test/browse/KEY-1",
        "acme-orders#237",
        "ACME",
    ] {
        assert!(company.names(text), "{text}");
    }
}

#[test]
fn a_plain_text_is_not_company_data() {
    let company = Company::read(&home("plain", Some(CONFIG)));
    for text in [
        "the orders list",
        "SHA-256",
        "the accounts page",
        "KEYS-12",
        "a pacman game",
        "OTH-x",
        "orders#237",
        "Rename a helper.",
    ] {
        assert!(!company.names(text), "{text}");
    }
}

#[test]
fn a_config_that_cannot_be_read_says_yes_so_that_claude_takes_the_work() {
    for (name, config) in [("missing", None), ("bad", Some("{ nope"))] {
        let company = Company::read(&home(name, config));
        assert!(company.names("Rename a helper."), "{name}");
    }
}
