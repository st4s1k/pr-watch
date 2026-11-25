// The bundled third-party files (dashboard/vendor/) against known security holes (the maintainer, 2026-10-27: "Queue it").
// dashboard/vendor/VENDORED.json lists each file's library and version; the tests job gives that list to OSV-Scanner once per
// run, and a hole becomes one bug item. No OSV-Scanner: one queue.log line, no failure. The world comes in as a `VendorWorld`;
// the real one is world.rs. Twin of runner/ts/vendored.ts, which is gone; tests/sonarlook.rs.
use super::item::Item;
use super::JobWorld;
use crate::cmds::files::pretty;
use crate::Error;
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// One line of VENDORED.json: a bundled file, its library and its version
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Vendored {
    pub file: String,
    pub package: String,
    pub version: String,
}

impl Vendored {
    /// The bundled files the list does not name (licence files are not code)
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

    /// The list as an npm lock file: the form OSV-Scanner reads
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

/// One known hole: the library and version it is in, the version that fixes it, the advisory and its summary
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub package: String,
    pub version: String,
    pub fixed: String,
    pub id: String,
    pub summary: String,
}

impl Hole {
    /// The holes in OSV-Scanner's JSON answer: one per package, version and advisory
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

    /// The bug item of this hole, found on release `tag`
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

/// What OSV-Scanner gave: it is not installed, its JSON answer, or why it failed
pub enum Osv {
    Missing,
    Json(String),
    Failed(String),
}

pub trait VendorWorld: JobWorld {
    /// The list, and the files in dashboard/vendor/ (both empty: the release has no such folder); or why they did not read
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), Error>;
    /// OSV-Scanner on a package-lock.json text
    fn osv(&mut self, lock: &str) -> Osv;
}

/// The bundled files' look: one look after a run, on a `VendorWorld`
pub struct VendorLook;

impl VendorLook {
    /// One look after a run on release `tag`. A scanner that cannot run is a line, not a stop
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
            return Ok(()); // no dashboard/vendor/ in this release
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
