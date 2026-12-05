use crate::error::IoAt;
use crate::Error;
use fancy_regex::{Captures, Regex};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub real: String,
    pub neutral: String,
}

const REPOS: [&str; 8] = [
    "api", "web", "billing", "ledger", "jobs", "search", "auth", "reports",
];
const PEOPLE: [&str; 11] = [
    "dora-ivy", "ana-lee", "bo-reid", "dan-moss", "eli-park", "fay-wu", "mia-kos", "nico-ray",
    "sam-oak", "tia-park", "zoe-hart",
];
pub const KEPT: [&str; 10] = [
    "API", "ABC", "PAY", "UTF", "ISO", "SHA", "RFC", "HTTP", "TLS", "ADR",
];
const COMMON: [&str; 7] = ["www", "github", "com", "net", "org", "io", "atlassian"];
const BLUR: &str =
    r#"<style>img:not([src$=".svg"]):not([src^="data:image/svg"]) { filter: blur(5px); }</style>"#;

pub struct Neutral;

impl Neutral {
    fn length(text: &str) -> usize {
        text.chars().count()
    }

    fn text(v: Option<&Value>) -> String {
        v.and_then(Value::as_str).unwrap_or("").to_string()
    }

    pub fn listed(list: &str) -> Vec<Pair> {
        let mut pairs = Vec::new();
        for line in list.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
            let kept = line.split('#').next().unwrap_or("");
            let Some(at) = kept.find('=') else { continue };
            let neutral = kept[at + 1..].trim();
            if !neutral.is_empty() {
                pairs.push(Pair {
                    real: kept[..at].trim().to_string(),
                    neutral: neutral.to_string(),
                });
            }
        }
        pairs
    }

    pub fn hosts(address: &str, neutral: &str) -> Vec<Pair> {
        let url = lazy_regex::regex!(r"^[A-Za-z0-9_]+://|/.*$");
        let name = url.replace_all(address, "").into_owned();
        let words = name
            .split('.')
            .filter(|w| !COMMON.contains(&w.to_lowercase().as_str()));
        let mut pairs = vec![Pair {
            real: name.clone(),
            neutral: neutral.to_string(),
        }];
        pairs.extend(words.map(|w| Pair {
            real: w.to_string(),
            neutral: "acme".to_string(),
        }));
        pairs
    }

    fn words_only(pairs: Vec<Pair>) -> Vec<Pair> {
        pairs
            .into_iter()
            .filter(|pair| Self::length(&pair.real) >= 3)
            .collect()
    }

    fn last_name(folder: &str) -> &str {
        folder
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
    }

    pub fn configured(config: &Value) -> Vec<Pair> {
        let Some(config) = config.as_object().filter(|c| !c.is_empty()) else {
            return Vec::new();
        };
        let pair = |real: String, neutral: &str| Pair {
            real,
            neutral: neutral.to_string(),
        };
        let mut pairs = Self::hosts(
            &Self::text(config.get("jira_site")),
            "example.atlassian.net",
        );
        pairs.extend(Self::hosts(
            &Self::text(config.get("github_host")),
            "github.example.com",
        ));
        pairs.push(pair(Self::text(config.get("me")), "you"));
        pairs.push(pair(Self::text(config.get("jira_team")), "Team"));
        let repos = config
            .get("repos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (at, repo) in repos.iter().enumerate() {
            let neutral = REPOS.get(at).map_or_else(
                || format!("repo{}", at + 1),
                std::string::ToString::to_string,
            );
            let full = Self::text(repo.get("repo"));
            let (owner, github) = full.split_once('/').unwrap_or((full.as_str(), ""));
            pairs.push(pair(full.clone(), &format!("acme/{neutral}")));
            pairs.push(pair(github.to_string(), &neutral));
            pairs.push(pair(Self::text(repo.get("name")), &neutral));
            pairs.push(pair(owner.to_string(), "acme"));
        }
        let folders = config
            .get("reference_repos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (at, folder) in folders.iter().enumerate() {
            if let Some(folder) = folder.as_str() {
                pairs.push(pair(
                    Self::last_name(folder).to_string(),
                    &if at == 0 {
                        "reference".to_string()
                    } else {
                        format!("reference-{}", at + 1)
                    },
                ));
            }
        }
        Self::words_only(pairs)
    }

    fn people(names: &[(String, Value)], data: &Value) -> Vec<(String, Option<String>)> {
        let mut found: Vec<(String, Option<String>)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut add = |login: Option<&str>, name: Option<&Value>| {
            if let Some(login) = login.filter(|l| !l.is_empty()) {
                if seen.insert(login.to_lowercase()) {
                    found.push((
                        login.to_string(),
                        name.and_then(Value::as_str).map(String::from),
                    ));
                }
            }
        };
        for (key, value) in names {
            add(
                Some(key.rsplit('/').next().unwrap_or(key)),
                value.get("name"),
            );
        }
        if let Some(prs) = data.get("prs").and_then(Value::as_array) {
            for pair in prs {
                if let Some([_, login]) = pair.as_array().map(Vec::as_slice) {
                    add(login.as_str(), None);
                }
            }
        }
        found
    }

    fn capitalize(part: &str) -> String {
        let mut chars = part.chars();
        chars.next().map_or(String::new(), |c| {
            c.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
        })
    }

    pub fn authors(config: &Value, names: &[(String, Value)], data: &Value) -> Vec<Pair> {
        let found = Self::people(names, data);
        let me = Self::text(config.get("me"));
        let logins: HashSet<String> = found.iter().map(|(l, _)| l.to_lowercase()).collect();
        let named = |login: &str, neutral: &str| -> Option<Pair> {
            let name = found.iter().find(|(l, _)| l == login)?.1.as_ref()?;
            (!name.is_empty() && !logins.contains(&name.to_lowercase())).then(|| Pair {
                real: name.clone(),
                neutral: neutral.to_string(),
            })
        };
        let mut pairs: Vec<Pair> = Vec::new();
        let mut others: Vec<&str> = found
            .iter()
            .map(|(l, _)| l.as_str())
            .filter(|l| l.to_lowercase() != me.to_lowercase())
            .collect();
        others.sort_by_key(|l| l.to_lowercase());
        for (at, login) in others.iter().enumerate() {
            let neutral = PEOPLE.get(at).map_or_else(
                || format!("user-{}", at + 1),
                std::string::ToString::to_string,
            );
            pairs.push(Pair {
                real: login.to_string(),
                neutral: neutral.clone(),
            });
            pairs.extend(named(
                login,
                &neutral
                    .split('-')
                    .map(Self::capitalize)
                    .collect::<Vec<_>>()
                    .join(" "),
            ));
        }
        for (login, _) in &found {
            if !me.is_empty() && login.to_lowercase() == me.to_lowercase() {
                pairs.extend(named(login, "you"));
            }
        }
        Self::words_only(pairs)
    }

    fn is_upper(t: &str) -> bool {
        t == t.to_uppercase() && t != t.to_lowercase()
    }

    fn is_lower(t: &str) -> bool {
        t == t.to_lowercase() && t != t.to_uppercase()
    }

    pub fn same_case(found: &str, neutral: &str) -> String {
        if Self::length(found) > 1 && Self::is_upper(found) {
            return neutral.to_uppercase();
        }
        if Self::is_lower(found) {
            return neutral.to_lowercase();
        }
        let first: String = found.chars().take(1).collect();
        if Self::is_upper(&first) {
            let mut chars = neutral.chars();
            return chars.next().map_or(String::new(), |c| {
                c.to_uppercase().collect::<String>() + chars.as_str()
            });
        }
        neutral.to_string()
    }

    pub fn escape(word: &str) -> String {
        word.chars().fold(String::new(), |mut out, c| {
            if "()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(c) {
                out.push('\\');
            }
            out.push(c);
            out
        })
    }

    pub fn named<S: AsRef<str>>(words: &[S]) -> String {
        let words: Vec<String> = words.iter().map(|w| Self::escape(w.as_ref())).collect();
        format!(
            "(?i:(?:(?<![A-Za-z0-9])|(?-i:(?<=[a-z0-9])(?=[A-Z])))({})(?:(?![A-Za-z0-9])|(?-i:(?=[A-Z0-9]))))",
            words.join("|")
        )
    }

    fn replace_all(re: &Regex, text: &str, with: impl Fn(&Captures) -> String) -> String {
        let (mut out, mut from) = (String::new(), 0);
        for found in re.captures_iter(text).map_while(Result::ok) {
            let Some(all) = found.get(0) else {
                continue;
            };
            out += &text[from..all.start()];
            out += &with(&found);
            from = all.end();
        }
        out + &text[from..]
    }

    pub fn swap(text: &str, pairs: &[Pair]) -> String {
        static KEY: OnceLock<Option<Regex>> = OnceLock::new();
        let key = KEY.get_or_init(|| {
            Regex::new(r"(?<![\p{L}\p{N}_-])([A-Z][A-Z0-9]{1,9})-(\p{Nd}+)(?![\p{L}\p{N}_])").ok()
        });
        let text = match key {
            Some(key) => Self::replace_all(key, text, |c| {
                if KEPT.contains(&&c[1]) {
                    c[0].to_string()
                } else {
                    format!("API-{}", &c[2])
                }
            }),
            None => text.to_string(),
        };
        let mut lookup: HashMap<String, &str> = HashMap::new();
        let mut reals: Vec<String> = Vec::new();
        for pair in pairs {
            if lookup
                .insert(pair.real.to_lowercase(), &pair.neutral)
                .is_none()
            {
                reals.push(pair.real.to_lowercase());
            }
        }
        reals.sort_by_key(|r| std::cmp::Reverse(Self::length(r)));
        if reals.is_empty() {
            return text;
        }
        let Ok(words) = Regex::new(&Self::named(&reals)) else {
            return text;
        };
        Self::replace_all(&words, &text, |c| {
            let found = &c[1];
            Self::same_case(
                found,
                lookup.get(&found.to_lowercase()).copied().unwrap_or(found),
            )
        })
    }

    pub fn page(html: &str, pairs: &[Pair]) -> String {
        let tag = lazy_regex::regex!(r"<[^>]*>");
        let shown = lazy_regex::regex!(r#"(?i)(\b(?:value|placeholder)\s*=\s*")([^"]*)(")"#);
        let name = lazy_regex::regex!(r"^</?\s*([\p{L}\p{N}_]+)");
        let mut made = String::new();
        let mut inside: Option<String> = None;
        let mut from = 0;
        let mut part = |is_tag: bool, piece: &str, made: &mut String| {
            if !is_tag {
                made.push_str(&if inside.is_none() {
                    Self::swap(piece, pairs)
                } else {
                    piece.to_string()
                });
                return;
            }
            let word = name
                .captures(piece)
                .map_or(String::new(), |c| c[1].to_lowercase());
            if piece.starts_with("</") {
                if inside.as_deref() == Some(word.as_str()) {
                    inside = None;
                }
            } else if word == "style" || word == "script" {
                inside = Some(word);
            }
            let swapped = shown.replace_all(piece, |c: &regex::Captures| {
                format!("{}{}{}", &c[1], Self::swap(&c[2], pairs), &c[3])
            });
            made.push_str(if inside.is_none() { &swapped } else { piece });
        };
        for found in tag.find_iter(html) {
            part(false, &html[from..found.start()], &mut made);
            part(true, found.as_str(), &mut made);
            from = found.end();
        }
        part(false, &html[from..], &mut made);
        match made.to_ascii_lowercase().find("</head>") {
            Some(at) => format!("{}{BLUR}{}", &made[..at], &made[at..]),
            None => format!("{BLUR}{made}"),
        }
    }

    pub fn config(tools: &Path) -> PathBuf {
        std::env::var_os("NEUTRAL_CONFIG")
            .filter(|c| !c.is_empty())
            .map_or_else(|| tools.join("..").join("config.json"), PathBuf::from)
    }

    fn read_json(path: &Path) -> Value {
        let found: Value = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null);
        if found.is_object() {
            found
        } else {
            Value::Object(Map::new())
        }
    }

    pub fn known(tools: &Path) -> Result<Vec<Pair>, Error> {
        let words = tools.join("pictures").join("neutral-words.txt");
        let mut pairs =
            Self::listed(&std::fs::read_to_string(&words).at(words.display().to_string())?);
        let local = std::env::var_os("NEUTRAL_WORDS")
            .filter(|w| !w.is_empty())
            .map_or_else(
                || {
                    let home = crate::cmds::devhome::DevHome::mac().join("neutral-words.local.txt");
                    if home.is_file() {
                        home
                    } else {
                        tools.join("pictures").join("neutral-words.local.txt")
                    }
                },
                PathBuf::from,
            );
        if local.is_file() {
            pairs.extend(Self::listed(
                &std::fs::read_to_string(&local).at(local.display().to_string())?,
            ));
        }
        Ok(pairs)
    }

    fn authors_of(config: &Path) -> Vec<Pair> {
        let settings = Self::read_json(config);
        let folder = Self::text(settings.get("state_dir"));
        if folder.is_empty() {
            return Vec::new();
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let folder = if folder == "~" || folder.starts_with("~/") {
            format!("{home}{}", &folder[1..])
        } else {
            folder
        };
        let file = Path::new(&folder).join("authors.json");
        let data = Self::read_json(&file);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        Self::authors(&settings, &Self::names_in_order(&text, &data), &data)
    }

    pub fn pairs(tools: &Path, config: &Path) -> Result<Vec<Pair>, Error> {
        let mut all = Self::known(tools)?;
        all.extend(Self::configured(&Self::read_json(config)));
        all.extend(Self::authors_of(config));
        Ok(all)
    }

    fn names_in_order(text: &str, data: &Value) -> Vec<(String, Value)> {
        #[derive(serde::Deserialize)]
        struct Cache {
            names: Ordered,
        }
        match serde_json::from_str::<Cache>(text) {
            Ok(cache) => cache.names.0,
            Err(_) => data
                .get("names")
                .and_then(Value::as_object)
                .map(|n| n.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default(),
        }
    }
}

struct Ordered(Vec<(String, Value)>);

impl<'de> serde::Deserialize<'de> for Ordered {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Keys;
        impl<'de> serde::de::Visitor<'de> for Keys {
            type Value = Ordered;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a map")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Ordered, A::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                Ok(Ordered(all))
            }
        }
        d.deserialize_map(Keys)
    }
}
