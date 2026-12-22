use super::pairs::Pairs;
use super::text::{no_dots, title_of_text};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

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

    fn title_of(&self, file: &str) -> Option<String> {
        let rel = format!("{}/{file}", self.dir);
        if Path::new(file).extension().is_some_and(|e| e == "json") {
            return self.pairs.read(&rel).ok().map(|item| item.title);
        }
        let text = fs::read_to_string(self.pairs.root.join(rel)).ok()?;
        Some(title_of_text(&text))
    }

    pub(crate) fn has(&self, title: &str) -> Option<bool> {
        let entries = match fs::read_dir(self.pairs.root.join(self.dir)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Some(false),
            Err(_) => return None,
        };
        let want = no_dots(title);
        let mut all_read = true;
        for entry in entries {
            let Ok(entry) = entry else {
                all_read = false;
                continue;
            };
            let file = entry.file_name().to_string_lossy().into_owned();
            if !Listing::is_item(&file) {
                continue;
            }
            match self.title_of(&file) {
                Some(title) if no_dots(&title) == want => return Some(true),
                Some(_) => {}
                None => all_read = false,
            }
        }
        all_read.then_some(false)
    }
}
