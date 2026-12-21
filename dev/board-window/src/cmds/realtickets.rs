use crate::Error;
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Display;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const PIECE: usize = 4;
const TITLE: &str = "words of a real ticket title";
const NUMBER: &str = "a real ticket number";
const OWN: [&str; 4] = ["pr watch", "pr-watch", "devboard", "dev board"];
const STANDARDS: [&str; 6] = ["rfc", "iso", "cve", "cwe", "utf", "sha"];
const READS: [&str; 2] = [
    "SELECT value FROM serve WHERE name IN ('tickets-read', 'history-found')",
    "SELECT facts FROM pictures",
];
const LINKS: &str = "SELECT ticket FROM pr_links UNION SELECT story FROM pr_links";
const PLAIN: &str = " a an the of to in on for and or is are be by with from as at it its not no new add added when if that this then than has have had was were will can one two all any each per via into out up so do does did get set use uses used only also more same other after before while there their them they he she you your we our us but which who what where how pr prs ticket tickets jira github branch merge review reviews check checks main error errors ";

#[derive(Debug, Default)]
pub struct RealTickets {
    pieces: HashSet<u64>,
    numbers: HashSet<String>,
}

impl RealTickets {
    pub fn read(app: &Path) -> Result<RealTickets, Error> {
        let mut real = RealTickets::default();
        if !app.is_dir() {
            return Ok(real);
        }
        let app = StateDir::new(app);
        for file in Self::exports(&app)? {
            if let Ok(bytes) = std::fs::read(&file) {
                real.learn_export(&String::from_utf8_lossy(&bytes));
            }
        }
        real.learn_db(&app.db())?;
        Ok(real)
    }

    fn unread(file: &Path, why: impl Display) -> Error {
        Error::Failed(format!("strings: cannot read {}: {why}", file.display()))
    }

    fn exports(app: &StateDir) -> Result<Vec<PathBuf>, Error> {
        let file = app.config();
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Self::unread(&file, e)),
        };
        let config: Value = serde_json::from_str(&text).map_err(|e| Self::unread(&file, e))?;
        let dir = config["tickets_dir"]
            .as_str()
            .filter(|dir| !dir.is_empty())
            .map(str::to_string);
        let Some(dir) = dir else {
            return Ok(Vec::new());
        };
        let dir = match (dir.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => Path::new(&home).join(rest),
            _ => PathBuf::from(dir),
        };
        let (mut files, mut folders) = (Vec::new(), vec![dir]);
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => folders.push(path),
                    Ok(_) if path.extension().is_some_and(|e| e == "xml") => files.push(path),
                    _ => {}
                }
            }
        }
        Ok(files)
    }

    fn learn_export(&mut self, xml: &str) {
        for tag in ["title", "summary"] {
            for text in Self::between(xml, &format!("<{tag}>"), &format!("</{tag}>")) {
                self.learn_title(text);
            }
        }
        for key in Self::between(xml, "<key ", "</key>") {
            self.learn_key(key);
        }
    }

    fn between<'a>(
        text: &'a str,
        open: &'a str,
        close: &'a str,
    ) -> impl Iterator<Item = &'a str> + 'a {
        text.split(open)
            .skip(1)
            .filter_map(move |rest| rest.split_once(close).map(|(inside, _)| inside))
    }

    fn learn_db(&mut self, file: &Path) -> Result<(), Error> {
        if !file.is_file() {
            return Ok(());
        }
        let db = Store::open_read(file).map_err(|e| {
            Self::unread(
                file,
                std::error::Error::source(&e).map_or(e.to_string(), ToString::to_string),
            )
        })?;
        let texts = |sql| {
            db.rx()
                .query_map(sql, [], |row| row.get::<_, String>(0))
                .map_err(|e| Self::unread(file, e))
        };
        for sql in READS {
            for text in texts(sql)? {
                if let Ok(value) = serde_json::from_str(&text) {
                    self.learn_value(&value);
                }
            }
        }
        for key in texts(LINKS)? {
            self.learn_key(&key);
        }
        Ok(())
    }

    fn learn_value(&mut self, value: &Value) {
        match value {
            Value::Object(fields) => {
                if let Some(title) = value["title"].as_str() {
                    self.learn_title(title);
                }
                if let Some(key) = value["key"].as_str() {
                    self.learn_key(key);
                }
                fields.values().for_each(|v| self.learn_value(v));
            }
            Value::Array(all) => all.iter().for_each(|v| self.learn_value(v)),
            _ => {}
        }
    }

    fn learn_title(&mut self, title: &str) {
        let title = title.to_ascii_lowercase();
        if OWN.iter().any(|own| title.contains(own)) {
            return;
        }
        let mut bare = title.clone();
        for (at, end, _) in Self::keys(&title).into_iter().rev() {
            bare.replace_range(at..end, " ");
        }
        for mark in ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;", "&#39;"] {
            bare = bare.replace(mark, " ");
        }
        let words: Vec<&str> = Self::words(&bare).into_iter().map(|(_, w)| w).collect();
        for piece in words.windows(PIECE) {
            if piece.iter().filter(|w| Self::plain(w)).count() <= 1 {
                self.pieces.insert(Self::mark(piece.iter().copied()));
            }
        }
    }

    fn learn_key(&mut self, text: &str) {
        for (_, _, number) in Self::keys(&text.to_ascii_lowercase()) {
            self.numbers.insert(number.to_string());
        }
    }

    pub fn hits(&self, text: &str) -> Vec<(usize, &'static str)> {
        let text = text.to_ascii_lowercase();
        let words = Self::words(&text);
        let mut hits: Vec<(usize, &'static str)> = Vec::new();
        let mut past = 0;
        for (n, piece) in words.windows(PIECE).enumerate() {
            if n >= past
                && self
                    .pieces
                    .contains(&Self::mark(piece.iter().map(|(_, w)| *w)))
            {
                hits.push((piece[0].0, TITLE));
                past = n + PIECE;
            }
        }
        for (at, _, number) in Self::keys(&text) {
            if self.numbers.contains(number) {
                hits.push((at, NUMBER));
            }
        }
        hits.sort_unstable();
        let (mut line, mut seen) = (1, 0);
        for (at, _) in &mut hits {
            line += text[seen..*at].matches('\n').count();
            seen = *at;
            *at = line;
        }
        hits
    }

    fn keys(text: &str) -> Vec<(usize, usize, &str)> {
        let bytes = text.as_bytes();
        text.match_indices('-')
            .filter_map(|(dash, _)| {
                let digits = bytes[dash + 1..]
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count();
                let letters = bytes[..dash]
                    .iter()
                    .rev()
                    .take_while(|b| b.is_ascii_alphabetic())
                    .count();
                let (start, end) = (dash - letters, dash + 1 + digits);
                let whole = bytes.get(end).is_none_or(|b| !b.is_ascii_alphanumeric())
                    && (start == 0 || !bytes[start - 1].is_ascii_digit());
                let prefix = &text[start..dash];
                (digits >= 4
                    && (2..=10).contains(&letters)
                    && whole
                    && !STANDARDS.contains(&prefix))
                .then(|| (start, end, &text[dash + 1..end]))
            })
            .collect()
    }

    fn words(text: &str) -> Vec<(usize, &str)> {
        let mut words = Vec::new();
        let mut from = None;
        for (at, b) in text.bytes().enumerate() {
            match (b.is_ascii_alphanumeric(), from) {
                (true, None) => from = Some(at),
                (false, Some(start)) => {
                    words.push((start, &text[start..at]));
                    from = None;
                }
                _ => {}
            }
        }
        if let Some(start) = from {
            words.push((start, &text[start..]));
        }
        words
    }

    fn plain(word: &str) -> bool {
        word.bytes().all(|b| b.is_ascii_digit()) || PLAIN.contains(&format!(" {word} "))
    }

    fn mark<'a>(piece: impl Iterator<Item = &'a str>) -> u64 {
        let mut hasher = DefaultHasher::new();
        piece.for_each(|word| word.hash(&mut hasher));
        hasher.finish()
    }
}
