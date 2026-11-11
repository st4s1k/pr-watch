//! The tickets folder: where each ticket's Jira export sits, which story folder it belongs to, and what an export
//! says. One listing of the whole folder per read (Facts::files), walked top-down: a folder's own files first, then
//! its sub-folders by name, dot folders left out.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prw_jira::xml;

use crate::facts::Facts;
use crate::words::{basename, is_key};

/// What a Jira XML export says of its ticket: the first item's own fields.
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
    /// The export read. No XML parser: the export's fields are flat, and the description and comments inside it are
    /// escaped, so a tag is found by its name. None when it has no item.
    pub fn read(text: Option<&str>) -> Option<Xml> {
        let text = text.filter(|t| t.contains("<item>"))?;
        let item = xml::item_of(text);
        let tag = |name: &str| xml::decode(xml::field(item, name)).trim().to_string();
        Some(Xml {
            key: tag("key"),
            summary: tag("summary"),
            kind: tag("type"),
            parent: tag("parent"),
            status: tag("status"),
            subtasks: xml::subtasks(item),
            updated: tag("updated"),
        })
    }
}

/// The tickets folder as folder to its file names, and its folders in walk order.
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
                .push(basename(&path));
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

    /// A folder, then its sub-folders by name, each the same way.
    fn walk(dir: &Path, kids: &mut BTreeMap<PathBuf, Vec<PathBuf>>, order: &mut Vec<PathBuf>) {
        order.push(dir.to_path_buf());
        let mut below = kids.remove(dir).unwrap_or_default();
        below.sort_by_key(|k| basename(k));
        for kid in below {
            Self::walk(&kid, kids, order);
        }
    }

    pub fn has(&self, dir: &Path, name: &str) -> bool {
        self.files
            .get(dir)
            .is_some_and(|names| names.iter().any(|n| n == name))
    }

    /// The folder holding `<key>.xml`, the first in walk order.
    pub fn find_xml(&self, key: &str) -> Option<&Path> {
        let name = format!("{key}.xml");
        self.order
            .iter()
            .find(|d| self.has(d, &name))
            .map(PathBuf::as_path)
    }

    /// The story folder of an export in `dir`: the nearest folder at or above it, below the root, with a WORK.md; else `dir`.
    fn story_of(&self, dir: &Path) -> PathBuf {
        let found = dir
            .ancestors()
            .take_while(|d| d.starts_with(&self.root) && *d != self.root)
            .find(|d| self.has(d, "WORK.md"));
        found.unwrap_or(dir).to_path_buf()
    }

    /// The story folder for a story or subtask key: the XML's folder, or the nearest one above it with a WORK.md.
    pub fn story_folder(&self, key: &str) -> Option<PathBuf> {
        self.find_xml(key).map(|dir| self.story_of(dir))
    }

    /// Every ticket export: its key and the story folder it belongs to, as `story_folder` finds it.
    pub fn story_index(&self) -> BTreeMap<String, PathBuf> {
        let mut out = BTreeMap::new();
        for dir in &self.order {
            for file in self.files.get(dir).into_iter().flatten() {
                let key = file.strip_suffix(".xml").unwrap_or("");
                if !key.is_empty() && is_key(key) && !out.contains_key(key) {
                    out.insert(key.to_string(), self.story_of(dir));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, TICKETS};

    #[test]
    fn an_export_says_its_ticket() {
        let fake = Fake::new();
        let text = fake.read(Path::new(
            "/fixture/tickets/acme-invoices/ABC-100/ABC-100.xml",
        ));
        let xml = Xml::read(text.as_deref()).expect("the export has an item");
        assert_eq!(
            (
                xml.key.as_str(),
                xml.kind.as_str(),
                xml.parent.as_str(),
                xml.status.as_str()
            ),
            ("ABC-100", "Story", "ABC-90", "In Progress")
        );
        assert_eq!(xml.subtasks, ["ABC-101", "ABC-102", "ABC-103"]);
        let escaped = Xml::read(Some(
            "<item><key>ABC-1</key><summary>A &amp; B &lt;c&gt;</summary></item>",
        ))
        .expect("an item");
        assert_eq!(escaped.summary, "A & B <c>");
        assert!(Xml::read(Some("<rss></rss>")).is_none() && Xml::read(None).is_none());
    }

    #[test]
    fn the_folder_is_walked_top_down_and_a_story_folder_is_the_nearest_with_a_work_md() {
        let fake = Fake::new();
        let tickets = Tickets::read(&fake, Path::new(TICKETS));
        let names: Vec<&str> = tickets
            .order
            .iter()
            .map(|d| d.strip_prefix(TICKETS).unwrap_or(d).to_str().unwrap_or(""))
            .collect();
        assert_eq!(&names[..3], ["", "acme-invoices", "acme-invoices/ABC-100"]);
        let story = Path::new(TICKETS).join("acme-invoices/ABC-100");
        assert_eq!(tickets.story_folder("ABC-103"), Some(story.clone()));
        assert_eq!(tickets.story_folder("ABC-999"), None);
        assert_eq!(tickets.story_index().get("ABC-102"), Some(&story)); // a subtask: its story's folder
                                                                        // no WORK.md above it: the export's own folder
        assert_eq!(
            tickets.story_folder("ABC-111"),
            Some(Path::new(TICKETS).join("acme-invoices/ABC-90/ABC-110"))
        );
    }
}
