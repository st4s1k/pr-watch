// A mockup page with neutral names, for the pictures that go into PR Watch's tracked files (prw-dev run side-by-side). PR
// Watch's rule: no personal or company strings in tracked files; mockups show real ticket keys, repos and teammates' names
// (found 2026-10-13: parts 1 to 4 of "My PRs' opened card ..." put them in tests/looks/). Swapped in the page's text and in a
// field's shown value, never in its tags, styles or scripts:
// - a ticket key (XYZ-3937) becomes API-3937, as the dashboard's gallery writes them; API- and ABC- keys stay;
// - PR Watch's config: each repo's name, GitHub name and owner, your login, the GitHub host, the Jira site and team, the
//   reference repos' folders;
// - the words in neutral-words.txt and in this Mac's neutral-words.local.txt (git ignores it): teammates' names, the company's
//   words;
// - each login and name in PR Watch's authors.json (in the config's state_dir): a gallery one (dora-ivy, Dora Ivy); found
//   2026-10-13: a teammate's login was only there.
// A picture inside the page (a screenshot) is blurred: its words cannot be swapped. It was pictures/neutral.ts and
// neutral.mjs.
use crate::error::IoAt;
use crate::Error;
use fancy_regex::{Captures, Regex};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A real word and its neutral one
pub type Pair = (String, String);

const REPOS: [&str; 8] = [
    "api", "web", "billing", "ledger", "jobs", "search", "auth", "reports",
]; // the gallery's first
const PEOPLE: [&str; 11] = [
    "dora-ivy", "ana-lee", "bo-reid", "dan-moss", "eli-park", "fay-wu", "mia-kos", "nico-ray",
    "sam-oak", "tia-park", "zoe-hart",
]; // the gallery's logins
/// the gallery's and the tour's keys, and names that only look like one
pub const KEPT: [&str; 10] = [
    "API", "ABC", "PAY", "UTF", "ISO", "SHA", "RFC", "HTTP", "TLS", "ADR",
];
const COMMON: [&str; 7] = ["www", "github", "com", "net", "org", "io", "atlassian"]; // a host's words that name nobody
const BLUR: &str =
    r#"<style>img:not([src$=".svg"]):not([src^="data:image/svg"]) { filter: blur(5px); }</style>"#; // screenshots

/// The neutral names: what swaps a real word, in a page or a word list
pub struct Neutral;

impl Neutral {
    fn length(text: &str) -> usize {
        text.chars().count()
    }

    /// A string of the JSON, "" when it is anything else (a word of no letters is never swapped)
    fn text(v: Option<&Value>) -> String {
        v.and_then(Value::as_str).unwrap_or("").to_string()
    }

    /// A word list's pairs: (real, neutral)
    pub fn listed(list: &str) -> Vec<Pair> {
        let mut pairs = Vec::new();
        for line in list.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
            let kept = line.split('#').next().unwrap_or("");
            let Some(at) = kept.find('=') else { continue };
            let neutral = kept[at + 1..].trim();
            if !neutral.is_empty() {
                pairs.push((kept[..at].trim().to_string(), neutral.to_string()));
            }
        }
        pairs
    }

    /// A host and its words that may name the company: github.corp.com → github.example.com, and corp → acme
    pub fn hosts(address: &str, neutral: &str) -> Vec<Pair> {
        static URL: OnceLock<regex::Regex> = OnceLock::new();
        let url = URL.get_or_init(|| regex::Regex::new(r"^[A-Za-z0-9_]+://|/.*$").unwrap());
        let name = url.replace_all(address, "").into_owned();
        let words = name
            .split('.')
            .filter(|w| !COMMON.contains(&w.to_lowercase().as_str()));
        let mut pairs = vec![(name.clone(), neutral.to_string())];
        pairs.extend(words.map(|w| (w.to_string(), "acme".to_string())));
        pairs
    }

    /// The pairs whose real word is long enough to swap: a word of 1 or 2 letters is in too many others
    fn words_only(pairs: Vec<Pair>) -> Vec<Pair> {
        pairs
            .into_iter()
            .filter(|(real, _)| Self::length(real) >= 3)
            .collect()
    }

    fn last_name(folder: &str) -> &str {
        folder
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
    }

    /// The real words in PR Watch's config (its JSON, null when none), each with its neutral one
    pub fn configured(config: &Value) -> Vec<Pair> {
        let Some(config) = config.as_object().filter(|c| !c.is_empty()) else {
            return Vec::new();
        };
        let pair = |real: String, neutral: &str| (real, neutral.to_string());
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
            let neutral = REPOS
                .get(at)
                .map_or_else(|| format!("repo{}", at + 1), |r| r.to_string());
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

    /// authors.json's logins, each with its display name (None when it has none), a login once in any case:
    /// {"names": {"<host>/<login>": {"name"}}, "prs": [["<repo>#<n>", login]]} (bin/cards/authors.py)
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

    /// Each login and name in PR Watch's authors.json (`names` and `data`: its "names" in the file's order, and all of it; read from the config's state_dir) with a gallery one, in the logins'
    /// order: the first login becomes dora-ivy, its name Dora Ivy. Your own login is the config's ("you"), and so is your name
    pub fn authors(config: &Value, names: &[(String, Value)], data: &Value) -> Vec<Pair> {
        let found = Self::people(names, data);
        let me = Self::text(config.get("me"));
        let logins: HashSet<String> = found.iter().map(|(l, _)| l.to_lowercase()).collect();
        let named = |login: &str, neutral: &str| -> Option<Pair> {
            // a name the cache could not read is the login itself
            let name = found.iter().find(|(l, _)| l == login)?.1.as_ref()?;
            (!name.is_empty() && !logins.contains(&name.to_lowercase()))
                .then(|| (name.clone(), neutral.to_string()))
        };
        let mut pairs: Vec<Pair> = Vec::new();
        let mut others: Vec<&str> = found
            .iter()
            .map(|(l, _)| l.as_str())
            .filter(|l| l.to_lowercase() != me.to_lowercase())
            .collect();
        others.sort_by_key(|l| l.to_lowercase());
        for (at, login) in others.iter().enumerate() {
            let neutral = PEOPLE
                .get(at)
                .map_or_else(|| format!("user-{}", at + 1), |p| p.to_string());
            pairs.push((login.to_string(), neutral.clone()));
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

    /// The neutral word in the found word's case: BRUNO → LENA, Bruno → Lena, bruno → lena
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

    /// Python's re.escape: the same pattern text, so readwords.swift (ICU) gets what it always got
    pub fn escape(word: &str) -> String {
        word.chars().fold(String::new(), |mut out, c| {
            if "()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(c) {
                out.push('\\');
            }
            out.push(c);
            out
        })
    }

    /// One regular expression for the words, in any case, each whole or one part of a CamelCase name (found 2026-10-14:
    /// "InvoiceGradingConfig.java" passed). A word starts at the name's start, or at a capital after a small letter or a digit; it
    /// ends at the name's end, or before a capital or a digit. So "nxtInvoice" is caught, and "borders" keeps its "orders". Read
    /// alike by Rust (fancy_regex) and by readwords.swift (ICU)
    pub fn named<S: AsRef<str>>(words: &[S]) -> String {
        let words: Vec<String> = words.iter().map(|w| Self::escape(w.as_ref())).collect();
        format!(
            "(?i:(?:(?<![A-Za-z0-9])|(?-i:(?<=[a-z0-9])(?=[A-Z])))({})(?:(?![A-Za-z0-9])|(?-i:(?=[A-Z0-9]))))",
            words.join("|")
        )
    }

    /// The text with each match of `re` replaced by what `with` makes of it; a match that fails to run is left as it is
    fn replace_all(re: &Regex, text: &str, with: impl Fn(&Captures) -> String) -> String {
        let (mut out, mut from) = (String::new(), 0);
        for found in re.captures_iter(text).map_while(Result::ok) {
            let all = found.get(0).unwrap();
            out += &text[from..all.start()];
            out += &with(&found);
            from = all.end();
        }
        out + &text[from..]
    }

    /// The text with its ticket keys and real words made neutral
    pub fn swap(text: &str, pairs: &[Pair]) -> String {
        static KEY: OnceLock<Regex> = OnceLock::new();
        // XYZ-3937, XYZ-023
        let key = KEY.get_or_init(|| {
            Regex::new(r"(?<![\p{L}\p{N}_-])([A-Z][A-Z0-9]{1,9})-(\p{Nd}+)(?![\p{L}\p{N}_])")
                .unwrap()
        });
        let text = Self::replace_all(key, text, |c| {
            if KEPT.contains(&&c[1]) {
                c[0].to_string()
            } else {
                format!("API-{}", &c[2])
            }
        });
        let mut lookup: HashMap<String, &str> = HashMap::new();
        let mut reals: Vec<String> = Vec::new();
        for (real, neutral) in pairs {
            if lookup.insert(real.to_lowercase(), neutral).is_none() {
                reals.push(real.to_lowercase());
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

    /// The page with neutral names in its text and its pictures blurred
    pub fn page(html: &str, pairs: &[Pair]) -> String {
        static TAG: OnceLock<regex::Regex> = OnceLock::new();
        static SHOWN: OnceLock<regex::Regex> = OnceLock::new();
        static NAME: OnceLock<regex::Regex> = OnceLock::new();
        let tag = TAG.get_or_init(|| regex::Regex::new(r"<[^>]*>").unwrap());
        let shown = SHOWN.get_or_init(|| {
            regex::Regex::new(r#"(?i)(\b(?:value|placeholder)\s*=\s*")([^"]*)(")"#).unwrap()
        }); // a tag's words that show on screen
        let name = NAME.get_or_init(|| regex::Regex::new(r"^</?\s*([\p{L}\p{N}_]+)").unwrap());
        let mut made = String::new();
        let mut inside: Option<String> = None; // a style or a script's text is not the page's text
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

    /// PR Watch's config: $NEUTRAL_CONFIG names the tests' own; else the clone's, whose dev/ `tools` is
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
        } // {} when there is none, or it is broken
    }

    /// Every pair of neutral-words.txt (in git: its form, and no real word), then this Mac's neutral-words.local.txt ($NEUTRAL_WORDS
    /// names another), when it has one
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

    /// Each login and name in PR Watch's authors.json (in the config's state_dir) with a gallery one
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

    /// Every real word with its neutral one: the word lists', the config's and authors.json's
    pub fn pairs(tools: &Path, config: &Path) -> Result<Vec<Pair>, Error> {
        let mut all = Self::known(tools)?;
        all.extend(Self::configured(&Self::read_json(config)));
        all.extend(Self::authors_of(config));
        Ok(all)
    }

    /// authors.json's "names", in the file's order; the sorted ones when the file is not read that way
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

/// authors.json's "names" as they stand in the file: serde_json's own maps sort their keys, and the first of two logins that
/// differ in case wins (so the order is the file's)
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
