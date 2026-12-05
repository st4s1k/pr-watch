use super::all::All;
use crate::cmds::files::put_beside;
use crate::error::IoAt;
use crate::reader::items::{check, lanes, Item};
use crate::Error;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Pairs {
    pub root: PathBuf,
}

impl Pairs {
    pub const FOLDERS: [&'static str; 4] = ["", "parked/", "later/", "done/"];

    pub fn at(root: impl Into<PathBuf>) -> Pairs {
        Pairs { root: root.into() }
    }

    pub fn rel_of(state: &str, lane: &str, id: &str) -> String {
        if state == "queued" {
            format!("{lane}/{id}.json")
        } else {
            format!("{state}/{lane}/{id}.json")
        }
    }

    pub fn read(&self, rel: &str) -> Result<Item, Error> {
        let text = fs::read_to_string(self.root.join(rel)).at(rel)?;
        let lane = rel.rsplit('/').nth(1).unwrap_or("");
        check(&text, rel, lane)
    }

    pub fn to_json(item: &Item) -> String {
        format!(
            "{}\n",
            serde_json::to_string_pretty(item).unwrap_or_default()
        )
    }

    fn fault_of(state: &str, item: &Item) -> Option<Error> {
        check(
            &Pairs::to_json(item),
            &Pairs::rel_of(state, &item.lane, &item.id),
            &item.lane,
        )
        .err()
    }

    pub fn write_whole(path: &Path, text: &str) -> Result<(), Error> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).at(dir.display().to_string())?;
        }
        put_beside(path, text)
    }

    pub fn write(&self, state: &str, item: &Item) -> Result<String, Error> {
        if let Some(bad) = Pairs::fault_of(state, item) {
            return Err(bad);
        }
        let rel = Pairs::rel_of(state, &item.lane, &item.id);
        Pairs::write_whole(&self.root.join(&rel), &Pairs::to_json(item))?;
        Ok(rel)
    }

    pub fn move_to(
        &self,
        from: &str,
        to: &str,
        change: impl FnOnce(Item) -> Item,
    ) -> Result<String, Error> {
        let item = self.read(from)?;
        let there = Pairs::rel_of(to, &item.lane, &item.id);
        if there != from && self.root.join(&there).exists() {
            return Err(Error::Refused(format!("{there}: already there")));
        }
        let wrote = self.write(to, &change(item).modern())?;
        if wrote == from {
            return Ok(wrote);
        }
        if let Err(source) = fs::remove_file(self.root.join(from)) {
            let _ = fs::remove_file(self.root.join(&wrote));
            return Err(Error::IoAt {
                at: format!("{from}: not moved"),
                source,
            });
        }
        Ok(wrote)
    }

    pub fn files_of(rel: &str, item: &Item) -> Vec<String> {
        let steps = item
            .steps
            .iter()
            .flat_map(|s| s.content.iter().flatten().cloned());
        std::iter::once(rel.to_string())
            .chain(item.content.iter().cloned())
            .chain(steps)
            .collect()
    }

    pub fn delete(&self, rel: &str) {
        let files = self.read(rel).map_or_else(
            |_| vec![rel.to_string()],
            |item| Pairs::files_of(rel, &item),
        );
        for file in files {
            let _ = fs::remove_file(self.root.join(file));
        }
    }

    pub fn in_dir(&self, dir: &str) -> Vec<Item> {
        let mut names: Vec<String> = fs::read_dir(self.root.join(dir))
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.retain(|n| {
            Path::new(n).extension().is_some_and(|e| e == "json") && !n.starts_with('.')
        });
        names.sort();
        names
            .iter()
            .filter_map(|n| {
                self.read(&if dir.is_empty() {
                    n.clone()
                } else {
                    format!("{dir}/{n}")
                })
                .ok()
            })
            .collect()
    }

    pub fn md(&self, item: &Item) -> String {
        item.content
            .first()
            .and_then(|p| fs::read_to_string(self.root.join(p)).ok())
            .unwrap_or_default()
    }

    pub fn write_pair(&self, state: &str, item: &Item, md: &str) -> Result<String, Error> {
        if let Some(bad) = Pairs::fault_of(state, item) {
            return Err(bad);
        }
        Pairs::write_whole(&self.root.join(&item.content[0]), md)?;
        self.write(state, item)
    }

    pub fn all(&self) -> All {
        let (mut items, mut refused) = (vec![], vec![]);
        for folder in Pairs::FOLDERS {
            for (lane, _) in lanes() {
                for name in Pairs::jsons_in(&self.root.join(format!("{folder}{lane}"))) {
                    let rel = format!("{folder}{lane}/{name}");
                    match self.read(&rel) {
                        Ok(item) => items.push((rel, item)),
                        Err(fault) => refused.push(fault.to_string()),
                    }
                }
            }
        }
        let mut mds = vec![];
        Pairs::mds_under(&self.root, &self.root.join("items"), &mut mds);
        mds.sort();
        let orphans = All::orphans(&items, &mds);
        All {
            items,
            refused,
            orphans,
        }
    }

    pub fn fix_lanes(&self) {
        for folder in Pairs::FOLDERS {
            for (lane, _) in lanes() {
                for name in Pairs::jsons_in(&self.root.join(format!("{folder}{lane}"))) {
                    let rel = format!("{folder}{lane}/{name}");
                    if !self
                        .read(&rel)
                        .is_err_and(|f| matches!(f, Error::WrongLane { .. }))
                    {
                        continue;
                    }
                    let Some(mut json) = fs::read_to_string(self.root.join(&rel))
                        .ok()
                        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    else {
                        continue;
                    };
                    json["lane"] = Value::String(lane.to_string());
                    if let Ok(fixed) = check(&json.to_string(), &rel, lane) {
                        let _ = fs::write(self.root.join(&rel), Pairs::to_json(&fixed));
                    }
                }
            }
        }
    }

    pub fn has_unknown_folder(&self) -> bool {
        let top = Pairs::dirs_in(&self.root).into_iter().filter(|n| {
            !n.starts_with('.')
                && n != "items"
                && n != "digs"
                && !Pairs::FOLDERS.contains(&format!("{n}/").as_str())
        });
        let states = Pairs::FOLDERS
            .iter()
            .filter(|f| !f.is_empty())
            .flat_map(|f| Pairs::dirs_in(&self.root.join(f)));
        top.chain(states).any(|n| !lanes().any(|(l, _)| l == n))
    }

    pub fn named_by(&self, rel: &str) -> Vec<String> {
        let json: Value = fs::read_to_string(self.root.join(rel))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        json["content"]
            .as_array()
            .map(|c| {
                c.iter()
                    .filter_map(|p| p.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn jsons_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .map(|e| {
                e.flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.retain(|n| Path::new(n).extension().is_some_and(|e| e == "json"));
        names.sort();
        names
    }

    fn dirs_in(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .map(|e| {
                e.flatten()
                    .filter(|d| d.path().is_dir())
                    .filter_map(|d| d.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn mds_under(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                Pairs::mds_under(base, &path, out);
            } else if path.extension().is_some_and(|e| e == "md") {
                out.push(
                    path.strip_prefix(base)
                        .map_or_else(|_| String::new(), |p| p.display().to_string()),
                );
            }
        }
    }
}
