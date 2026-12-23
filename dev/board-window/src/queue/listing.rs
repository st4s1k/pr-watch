use super::found::Found;
use super::pairs::Pairs;
use super::text::{no_dots, title_of_text};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub items: Vec<Found>,
    pub unread: Vec<String>,
}

pub(crate) struct Listing<'a> {
    pairs: &'a Pairs,
    dir: &'a str,
}

impl<'a> Listing<'a> {
    pub(crate) fn of(pairs: &'a Pairs, dir: &'a str) -> Listing<'a> {
        Listing { pairs, dir }
    }

    fn is_item(file: &str) -> bool {
        !file.starts_with('.')
            && Path::new(file)
                .extension()
                .is_some_and(|e| e == "json" || e == "item")
    }

    fn stem(file: &str) -> String {
        file.strip_suffix(".json")
            .or_else(|| file.strip_suffix(".item"))
            .unwrap_or(file)
            .to_string()
    }

    fn title_of(&self, file: &str) -> Option<String> {
        let rel = format!("{}/{file}", self.dir);
        if Path::new(file).extension().is_some_and(|e| e == "json") {
            return self.pairs.read(&rel).ok().map(|item| item.title);
        }
        let text = fs::read_to_string(self.pairs.root.join(rel)).ok()?;
        Some(title_of_text(&text))
    }

    pub(crate) fn read(&self) -> Option<Listed> {
        let entries = match fs::read_dir(self.pairs.root.join(self.dir)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Some(Listed::default()),
            Err(_) => return None,
        };
        let mut listed = Listed::default();
        for entry in entries {
            let Ok(entry) = entry else {
                return None;
            };
            let file = entry.file_name().to_string_lossy().into_owned();
            if !Listing::is_item(&file) {
                continue;
            }
            let name = Listing::stem(&file);
            match self.title_of(&file) {
                Some(title) => listed.items.push(Found { name, title }),
                None => listed.unread.push(name),
            }
        }
        listed.items.sort_by(|a, b| a.name.cmp(&b.name));
        listed.unread.sort();
        Some(listed)
    }

    pub(crate) fn has(&self, title: &str) -> Option<bool> {
        let listed = self.read()?;
        let want = no_dots(title);
        if listed.items.iter().any(|item| no_dots(&item.title) == want) {
            return Some(true);
        }
        listed.unread.is_empty().then_some(false)
    }
}
