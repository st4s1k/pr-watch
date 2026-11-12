// What the tests job runs on a release (the maintainer, 2026-10-13: "yes" to "test only what changed on each release with the
// full suite nightly"). The night's run: the whole workspace, once a night, from 02:00 (the first look after it: on a new
// release, or on the newest one when none came). Else the crates the files changed since the last release tested belong to, and
// the crates that depend on them, by `cargo nextest run -p`. Twin of runner/ts/testpick.ts and of the read in pickworld.mjs,
// which are gone.
use super::TestsWorld;
use jiff::{Timestamp, Zoned};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub const NIGHT_HOUR: i8 = 2; // the night's run is due from 02:00

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Changed,
    Nightly,
}

impl Kind {
    /// As tests-job.json names it
    pub fn as_str(self) -> &'static str {
        if self == Kind::Changed { "changed" } else { "nightly" }
    }
}

/// A workspace package: its name, its folder from the workspace root, whether it has a lib (doctests), its dependencies' names
#[derive(Clone, Debug, PartialEq)]
pub struct Pkg {
    pub name: String,
    pub dir: String,
    pub lib: bool,
    pub deps: Vec<String>,
}

/// One run: its kind, the crates it takes (none: the whole workspace; an empty list with changed: no test covers the files) and
/// what the tests job says of it in queue.log ("tests vX: <said>, beside the builds")
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    pub packages: Option<Vec<String>>,
    pub said: String,
}

/// The workspace packages in what `cargo metadata --format-version 1 --no-deps` printed for the workspace at `root`; none when
/// it does not read
pub fn packages_of(metadata: &str, root: &Path) -> Option<Vec<Pkg>> {
    let json: Value = serde_json::from_str(metadata).ok()?;
    let package = |p: &Value| {
        let folder = Path::new(p["manifest_path"].as_str()?).parent()?;
        let lib = p["targets"].as_array()?.iter().any(|target| target["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|kind| kind == "lib")));
        let deps = p["dependencies"].as_array()?.iter().filter_map(|dep| dep["name"].as_str().map(String::from)).collect();
        Some(Pkg { name: p["name"].as_str()?.to_string(), dir: folder.strip_prefix(root).unwrap_or(folder).display().to_string(), lib, deps })
    };
    json["packages"].as_array()?.iter().map(package).collect()
}

/// The last 02:00 at or before `now`
pub fn last_night(now: &Zoned) -> Zoned {
    let at = |day: jiff::civil::Date| day.at(NIGHT_HOUR, 0, 0, 0).to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let today = at(now.date());
    if today > *now { now.date().yesterday().map_or(today, at) } else { today }
}

/// The night's run is due: none ran since the last 02:00 (none ever: due)
pub fn night_due(now: &Zoned, ran: Option<Timestamp>) -> bool {
    ran.is_none_or(|ran| ran < last_night(now).timestamp())
}

/// Paths outside crates/ that the prw crate's tests read (grepped 2026-11-07), each with the tests that read it
pub const PRW_READS: [&str; 8] = [
    "skills-prw/",                // writing_tells, skills, session_surface, python_gone
    "dashboard/",                 // serve, settings_look, page_rules, controls, switch_app, confirm_dangerous
    "bin/release.sh",             // release_cut, switch_app, python_gone
    "bin/build-app.sh",           // the same
    "docs/",                      // python_gone: no document names a deleted file
    ".github/",                   // the same
    "README.md",                  // the same
    "dev/notes/controls-list.md", // controls
];
const PRW_DIR: &str = "crates/prw";

fn read_by_prw(file: &str) -> bool {
    PRW_READS.iter().any(|read| if read.ends_with('/') { file.starts_with(read) } else { file == *read })
}

/// The crates `files` touch and the crates that depend on them, sorted; none: the whole workspace (the root Cargo.toml or
/// Cargo.lock changed, a file under crates/ is in no package, or the packages are not known). Files outside crates/ add none,
/// but those in PRW_READS add prw
pub fn crates_of(files: &[String], pkgs: Option<&[Pkg]>) -> Option<Vec<String>> {
    let pkgs = pkgs?;
    let mut hit: BTreeSet<&str> = BTreeSet::new();
    for file in files {
        if file == "Cargo.toml" || file == "Cargo.lock" {
            return None;
        }
        let path = if read_by_prw(file) { PRW_DIR } else { file.as_str() };
        if !path.starts_with("crates/") {
            continue;
        }
        let owner = pkgs.iter().find(|p| path == p.dir || path.strip_prefix(p.dir.as_str()).is_some_and(|rest| rest.starts_with('/')))?;
        hit.insert(&owner.name);
    }
    loop {
        let more: Vec<&str> = pkgs.iter().filter(|p| !hit.contains(p.name.as_str()) && p.deps.iter().any(|d| hit.contains(d.as_str()))).map(|p| p.name.as_str()).collect();
        if more.is_empty() {
            break; // the dependents, as far as they go
        }
        hit.extend(more);
    }
    Some(hit.into_iter().map(String::from).collect())
}

/// The run of `sha`: the night's when it is due or nothing was tested yet (no release to diff against), else the crates of the
/// files changed since `since`
pub fn plan_run(w: &mut dyn TestsWorld, sha: &str, since: &str, night: bool) -> Plan {
    if night || since.is_empty() {
        return Plan { kind: Kind::Nightly, packages: None, said: "the full suite, the night's run".to_string() };
    }
    let head = "the changed files' tests";
    let Some(files) = w.changed_since(since, sha) else {
        return Plan { kind: Kind::Changed, packages: None, said: format!("{head} (git could not tell what changed since {since}: the whole workspace)") };
    };
    let packages = crates_of(&files, w.packages().as_deref());
    let count = format!("{} file{} since {since}", files.len(), if files.len() == 1 { "" } else { "s" });
    let which = match &packages {
        None => ": the whole workspace".to_string(),
        Some(list) if list.is_empty() => String::new(),
        Some(list) => format!(": {}", list.join(" ")),
    };
    Plan { kind: Kind::Changed, packages, said: format!("{head} ({count}{which})") }
}
