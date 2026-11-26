use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::facts::Facts;
use crate::words::Words;
use crate::xml::IssueXml;

#[derive(Clone, Default)]
pub struct Xml {
    pub key: String,
    pub summary: String,
    pub kind: String,
    pub parent: String,
    pub status: String,
    pub subtasks: Vec<String>,
    pub updated: String,
}

impl Xml {
    pub fn read(text: Option<&str>) -> Option<Xml> {
        let text = text.filter(|t| t.contains("<item>"))?;
        let item = IssueXml::of(text).item();
        let tag = |name: &str| IssueXml::decode(item.field(name)).trim().to_string();
        Some(Xml {
            key: tag("key"),
            summary: tag("summary"),
            kind: tag("type"),
            parent: tag("parent"),
            status: tag("status"),
            subtasks: item.subtasks(),
            updated: tag("updated"),
        })
    }
}

pub struct Tickets {
    pub root: PathBuf,
    pub files: BTreeMap<PathBuf, Vec<String>>,
    pub order: Vec<PathBuf>,
}

impl Tickets {
    pub fn read(facts: &dyn Facts, root: &Path) -> Tickets {
        let mut files: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        for path in facts.files(root) {
            let Some(dir) = path.parent() else { continue };
            files
                .entry(dir.to_path_buf())
                .or_default()
                .push(Words::basename(&path));
            for above in dir
                .ancestors()
                .skip(1)
                .take_while(|d| d.starts_with(root) && *d != root)
            {
                files.entry(above.to_path_buf()).or_default();
            }
        }
        files.entry(root.to_path_buf()).or_default();
        let mut kids: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for dir in files.keys().filter(|d| *d != root) {
            kids.entry(dir.parent().unwrap_or(root).to_path_buf())
                .or_default()
                .push(dir.clone());
        }
        let mut order = Vec::new();
        Self::walk(root, &mut kids, &mut order);
        Tickets {
            root: root.to_path_buf(),
            files,
            order,
        }
    }

    fn walk(dir: &Path, kids: &mut BTreeMap<PathBuf, Vec<PathBuf>>, order: &mut Vec<PathBuf>) {
        order.push(dir.to_path_buf());
        let mut below = kids.remove(dir).unwrap_or_default();
        below.sort_by_key(|k| Words::basename(k));
        for kid in below {
            Self::walk(&kid, kids, order);
        }
    }

    pub fn has(&self, dir: &Path, name: &str) -> bool {
        self.files
            .get(dir)
            .is_some_and(|names| names.iter().any(|n| n == name))
    }

    pub fn find_xml(&self, key: &str) -> Option<&Path> {
        let name = format!("{key}.xml");
        self.order
            .iter()
            .find(|d| self.has(d, &name))
            .map(PathBuf::as_path)
    }

    fn story_of(&self, dir: &Path) -> PathBuf {
        let found = dir
            .ancestors()
            .take_while(|d| d.starts_with(&self.root) && *d != self.root)
            .find(|d| self.has(d, "WORK.md"));
        found.unwrap_or(dir).to_path_buf()
    }

    pub fn story_folder(&self, key: &str) -> Option<PathBuf> {
        self.find_xml(key).map(|dir| self.story_of(dir))
    }

    pub fn story_index(&self) -> BTreeMap<String, PathBuf> {
        let mut out = BTreeMap::new();
        for dir in &self.order {
            for file in self.files.get(dir).into_iter().flatten() {
                let key = file.strip_suffix(".xml").unwrap_or("");
                if !key.is_empty() && Words::is_key(key) && !out.contains_key(key) {
                    out.insert(key.to_string(), self.story_of(dir));
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/tickets.rs"]
mod tests;
