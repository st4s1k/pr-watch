use prw_core::config::Settings;
use prw_types::statedir::StateDir;

const DONE: &str = "done";

pub struct HandOver;

impl HandOver {
    pub fn given(state_dir: &StateDir) -> Vec<String> {
        Settings::of(state_dir).setting("tickets")["testing_statuses"]
            .as_str()
            .unwrap_or("")
            .split(',')
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect()
    }

    pub fn to_testers(name: &str, given: &[String]) -> bool {
        let text = name.trim().to_lowercase();
        !text.is_empty()
            && (text.contains("test")
                || text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "qa")
                || given.iter().any(|one| one.to_lowercase() == text))
    }

    pub fn deployed(name: &str, category: &str) -> bool {
        let text = name.trim().to_lowercase();
        category == DONE || text.contains("deployed") || text.contains("verified")
    }
}
