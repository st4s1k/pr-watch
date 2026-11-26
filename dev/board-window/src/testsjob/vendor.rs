use super::item::Item;
use super::JobWorld;
use crate::cmds::files::pretty;
use crate::Error;
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Vendored {
    pub file: String,
    pub package: String,
    pub version: String,
}

impl Vendored {
    pub fn unlisted(files: &[String], listed: &[Vendored]) -> Vec<String> {
        files
            .iter()
            .filter(|f| {
                !f.starts_with("LICENSE")
                    && *f != "VENDORED.json"
                    && !listed.iter().any(|l| l.file == **f)
            })
            .cloned()
            .collect()
    }

    pub fn lock_of(listed: &[Vendored]) -> String {
        let packages: Map<String, Value> = listed
            .iter()
            .map(|l| {
                (
                    format!("node_modules/{}", l.package),
                    json!({ "version": l.version }),
                )
            })
            .collect();
        pretty(&json!({ "lockfileVersion": 3, "packages": packages }))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub package: String,
    pub version: String,
    pub fixed: String,
    pub id: String,
    pub summary: String,
}

impl Hole {
    pub fn all_of(answer: &str) -> Result<Vec<Hole>, Error> {
        let json: Value = serde_json::from_str(answer)
            .map_err(|e| Error::Unread(format!("OSV-Scanner's answer is no JSON: {e}")))?;
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let text = |value: &Value| value.as_str().unwrap_or("").to_string();
        let mut holes = vec![];
        for package in list(&json["results"])
            .iter()
            .flat_map(|result| list(&result["packages"]))
        {
            for hole in list(&package["vulnerabilities"]) {
                let events = list(&hole["affected"])
                    .into_iter()
                    .flat_map(|a| list(&a["ranges"]))
                    .flat_map(|range| list(&range["events"]));
                let fixed = events
                    .map(|event| text(&event["fixed"]))
                    .find(|fixed| !fixed.is_empty());
                let (name, version) = (
                    text(&package["package"]["name"]),
                    text(&package["package"]["version"]),
                );
                holes.push(Hole {
                    package: name,
                    version,
                    fixed: fixed.unwrap_or("none yet".to_string()),
                    id: text(&hole["id"]),
                    summary: text(&hole["summary"]),
                });
            }
        }
        Ok(holes)
    }

    pub fn item(&self, tag: &str) -> Item {
        let title = format!(
            "{} {} has a known security hole ({}).",
            self.package, self.version, self.id
        );
        let text = format!(
            "**{title}** *(S · bug)* Found by the tests job on release {tag}: OSV-Scanner on dashboard/vendor/. {} Fixed in {}. Replace \
             the bundled file and its line in dashboard/vendor/VENDORED.json.\n",
            self.summary, self.fixed
        );
        Item {
            name: Item::name_of(
                "osv",
                &format!("{}-{}-{}", self.package, self.version, self.id),
            ),
            title,
            text,
        }
    }
}

pub enum Osv {
    Missing,
    Json(String),
    Failed(String),
}

pub trait VendorWorld: JobWorld {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), Error>;
    fn osv(&mut self, lock: &str) -> Osv;
}

pub struct VendorLook;

impl VendorLook {
    pub fn run(w: &mut dyn VendorWorld, tag: &str) {
        if let Err(why) = Self::looked(w, tag) {
            w.say(&format!(
                "osv {tag}: failed, {}",
                why.to_string().lines().next().unwrap_or("")
            ));
        }
    }

    fn looked(w: &mut dyn VendorWorld, tag: &str) -> Result<(), Error> {
        let (listed, files) = w.vendor_files()?;
        if listed.is_empty() && files.is_empty() {
            return Ok(());
        }
        let left = Vendored::unlisted(&files, &listed);
        if !left.is_empty() {
            w.say(&format!(
                "osv {tag}: not in dashboard/vendor/VENDORED.json: {}",
                left.join(", ")
            ));
        }
        let answer = match w.osv(&Vendored::lock_of(&listed)) {
            Osv::Missing => {
                w.say(&format!(
                    "osv {tag}: OSV-Scanner is not installed, vendor files not checked"
                ));
                return Ok(());
            }
            Osv::Failed(why) => return Err(Error::Failed(why)),
            Osv::Json(answer) => answer,
        };
        for hole in Hole::all_of(&answer)? {
            let (_, said) = w.add(&hole.item(tag), "bugs");
            w.say(&format!(
                "  osv {tag}: {} {} {}: {said}",
                hole.package, hole.version, hole.id
            ));
        }
        Ok(())
    }
}
