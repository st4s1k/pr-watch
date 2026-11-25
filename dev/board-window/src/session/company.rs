use regex::Regex;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// What the config names of the company's work: a text that names one of these is company data and stays on Claude
pub struct Company {
    names: Option<Regex>,
    unread: bool,
}

impl Company {
    /// The names in `home`'s `.pr-watch/config.json`, read once; a config that cannot be read makes every text company's
    pub fn read(home: &Path) -> Company {
        let config: Option<Value> = fs::read_to_string(home.join(".pr-watch/config.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let Some(config) = config.filter(Value::is_object) else {
            return Company {
                names: None,
                unread: true,
            };
        };
        let text = |key: &str| config[key].as_str().unwrap_or("").trim().to_string();
        let mut words: BTreeSet<String> = BTreeSet::new();
        let mut shorts: BTreeSet<String> = BTreeSet::new();
        for full in config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|repo| repo["repo"].as_str())
        {
            words.insert(full.to_string());
            if let Some((org, short)) = full.split_once('/') {
                words.insert(org.to_string());
                shorts.insert(short.to_string());
            }
        }
        words.insert(text("github_host"));
        words.insert(Self::host_of(&text("jira_site")));
        let mut prefixes: BTreeSet<String> = BTreeSet::new();
        prefixes.insert(
            text("jira_team")
                .split('-')
                .next()
                .unwrap_or("")
                .to_string(),
        );
        prefixes.extend(Self::folder_prefixes(&Self::tickets_dir(
            home,
            &text("tickets_dir"),
        )));
        let list = |set: BTreeSet<String>| {
            set.into_iter()
                .filter(|word| !word.is_empty())
                .map(|word| regex::escape(&word))
                .collect::<Vec<_>>()
                .join("|")
        };
        let (words, shorts, prefixes) = (list(words), list(shorts), list(prefixes));
        let mut patterns = vec![];
        if !words.is_empty() {
            patterns.push(format!(r"\b(?:{words})\b"));
        }
        if !shorts.is_empty() {
            patterns.push(format!(r"\b(?:{shorts})#\d+"));
        }
        if !prefixes.is_empty() {
            patterns.push(format!(r"\b(?:{prefixes})-\d+\b"));
        }
        let names = Regex::new(&format!("(?i){}", patterns.join("|")))
            .ok()
            .filter(|_| !patterns.is_empty());
        Company {
            names,
            unread: false,
        }
    }

    /// Whether `text` names company data
    pub fn names(&self, text: &str) -> bool {
        self.unread
            || self
                .names
                .as_ref()
                .is_some_and(|names| names.is_match(text))
    }

    fn host_of(site: &str) -> String {
        let rest = site.split_once("://").map_or(site, |(_, rest)| rest);
        rest.split('/').next().unwrap_or("").to_string()
    }

    fn tickets_dir(home: &Path, named: &str) -> std::path::PathBuf {
        named
            .strip_prefix("~/")
            .map_or_else(|| std::path::PathBuf::from(named), |rest| home.join(rest))
    }

    /// The key letters of each `<repo>/<KEY-n>` folder under the tickets folder
    fn folder_prefixes(tickets: &Path) -> Vec<String> {
        let folders = |dir: &Path| {
            fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let key = Regex::new(r"^([A-Za-z][A-Za-z0-9]*)-\d+$").expect("a fixed pattern");
        folders(tickets)
            .iter()
            .flat_map(|repo| folders(&tickets.join(repo)))
            .filter_map(|name| key.captures(&name).map(|found| found[1].to_string()))
            .collect()
    }
}
