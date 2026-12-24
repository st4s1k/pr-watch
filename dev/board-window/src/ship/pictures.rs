use super::cargo::Cargo;
use super::hold::{Slot, Step};
use super::process::Process;
use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::program::Program;
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const APP_SCENES: &str = "test(=docs::docs_pictures)";
const STANDARD_SCENES: &str = "test(=docs::standard::standard_pictures)";
const DEV_SCENES: &str = "test(=docs::developer::dev_pictures)";
const DRAWN: &str = "target/docs-pictures";
pub const MANIFEST: &str = "docs/screenshots.json";
pub const PICTURES_FAILED: &str = "docs-pictures.failed";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub fn parse(tag: &str) -> Option<Self> {
        let stripped = tag.trim().strip_prefix('v').unwrap_or(tag.trim());
        let mut parts = stripped.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn is_full(self) -> bool {
        self.patch == 0
    }

    #[must_use]
    pub fn minor_base(self) -> Self {
        Self {
            major: self.major,
            minor: self.minor,
            patch: 0,
        }
    }

    pub fn tag(self) -> String {
        format!("v{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub version: String,
    pub scene: String,
    pub sha256: String,
}

pub type Manifest = BTreeMap<String, Entry>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunArgs {
    pub repo: PathBuf,
    pub version: Option<String>,
    pub force: bool,
}

pub enum Outcome {
    UpToDate(String),
    Redrawn {
        changed: Vec<String>,
        manifest_updated: bool,
    },
}

pub trait Scenes {
    fn draw(&self, repo: &Path, into: &Path) -> Result<(), Error>;
}

pub struct WindowTests;

impl WindowTests {
    pub fn draw_in(
        repo: &Path,
        into: &Path,
        cargo_home: &Path,
        cargo_bin: &Path,
        holds_slot: bool,
    ) -> Result<(), Error> {
        let _slot = (!holds_slot).then(|| {
            Slot::here(
                &Cargo::slots_in(cargo_home)[0],
                &Step {
                    who: "docs pictures",
                    what: "draws docs pictures",
                    next: "runs the docs pictures tests",
                },
            )
        });
        let mut app = Command::new(cargo_bin);
        app.args(["nextest", "run", "-p", "prw-window", "-E", APP_SCENES])
            .current_dir(repo)
            .env("PRW_PICTURES", into);
        Process::own_env(&mut app);
        let app = app.status()?;
        if !app.success() {
            return Err(Error::Failed(format!("the app scenes failed ({app})")));
        }
        let mut standard = Command::new(cargo_bin);
        standard
            .args([
                "nextest",
                "run",
                "-p",
                "prw-window",
                "--no-default-features",
                "-E",
                STANDARD_SCENES,
            ])
            .current_dir(repo)
            .env("PRW_PICTURES", into);
        Process::own_env(&mut standard);
        let standard = standard.status()?;
        if !standard.success() {
            return Err(Error::Failed(format!(
                "the standard scenes failed ({standard})"
            )));
        }
        let mut dev = Command::new(cargo_bin);
        dev.args([
            "nextest",
            "run",
            "-p",
            "prw-window",
            "--features",
            "dev",
            "-E",
            DEV_SCENES,
        ])
        .current_dir(repo)
        .env("PRW_PICTURES", into);
        Process::own_env(&mut dev);
        let dev = dev.status()?;
        if !dev.success() {
            return Err(Error::Failed(format!("the dev scenes failed ({dev})")));
        }
        Ok(())
    }
}

impl Scenes for WindowTests {
    fn draw(&self, repo: &Path, into: &Path) -> Result<(), Error> {
        Self::draw_in(
            repo,
            into,
            &Cargo::home(),
            &Program::cargo_of_env(),
            Process::holds_slot(),
        )
    }
}

pub struct DocsPictures;

impl DocsPictures {
    pub fn parse_args(args: &[String]) -> Option<RunArgs> {
        let mut repo: Option<PathBuf> = None;
        let mut version: Option<String> = None;
        let mut force = false;
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--force" => force = true,
                "--version" => {
                    let tag = iter.next()?;
                    if tag.is_empty() || tag.starts_with('-') || version.is_some() {
                        return None;
                    }
                    version = Some(tag.clone());
                }
                flag if flag.starts_with('-') => return None,
                path => {
                    if repo.is_some() {
                        return None;
                    }
                    repo = Some(PathBuf::from(path));
                }
            }
        }
        Some(RunArgs {
            repo: repo?,
            version,
            force,
        })
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some(parsed) = Self::parse_args(args) else {
            eprintln!("usage: prw-dev run docs-pictures <repo> [--version <tag>] [--force]");
            return 2;
        };
        Self::step_with(tools, &parsed, &WindowTests)
    }

    pub fn step_with(tools: &Path, args: &RunArgs, scenes: &dyn Scenes) -> i32 {
        let began = Instant::now();
        let outcome = Self::run(args, scenes);
        Self::mark(tools, outcome.as_ref().err());
        let took = began.elapsed().as_secs();
        match outcome {
            Ok(Outcome::UpToDate(minor)) => {
                println!("docs pictures: up to date for {minor} ({took} s)");
            }
            Ok(Outcome::Redrawn { changed, .. }) if changed.is_empty() => {
                println!("docs pictures: no docs picture changed ({took} s)");
            }
            Ok(Outcome::Redrawn { changed, .. }) => println!(
                "docs pictures: {} changed ({took} s): {}",
                changed.len(),
                changed.join(" ")
            ),
            Err(why) => println!("docs pictures: not redrawn ({took} s): {why}"),
        }
        0
    }

    fn mark(tools: &Path, failed: Option<&Error>) {
        let state = DevHome::of(tools).join("state");
        let file = state.join(PICTURES_FAILED);
        let marked = match failed {
            Some(why) => {
                fs::create_dir_all(&state).and_then(|()| fs::write(&file, why.to_string()))
            }
            None if file.exists() => fs::remove_file(&file),
            None => Ok(()),
        };
        if let Err(why) = marked {
            println!("docs pictures: {}: {why}", file.display());
        }
    }

    pub fn read_manifest(repo: &Path) -> Result<Option<Manifest>, Error> {
        let path = repo.join(MANIFEST);
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path).at(path.display().to_string())?;
        let parsed: Manifest = serde_json::from_str(&text)
            .map_err(|why| Error::Failed(format!("{}: {why}", path.display())))?;
        Ok(Some(parsed))
    }

    pub fn write_manifest(repo: &Path, manifest: &Manifest) -> Result<bool, Error> {
        let path = repo.join(MANIFEST);
        let mut serialized = serde_json::to_string_pretty(manifest)
            .map_err(|why| Error::Failed(format!("{}: {why}", path.display())))?;
        serialized.push('\n');
        let existing = fs::read_to_string(&path).ok();
        if existing.as_deref() == Some(serialized.as_str()) {
            return Ok(false);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).at(parent.display().to_string())?;
        }
        fs::write(&path, serialized).at(path.display().to_string())?;
        Ok(true)
    }

    pub fn sha256_file(path: &Path) -> Result<String, Error> {
        let bytes = fs::read(path).at(path.display().to_string())?;
        let digest = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(64);
        for byte in digest {
            let _ = write!(hex, "{byte:02x}");
        }
        Ok(hex)
    }

    fn docs_pictures_on_disk(repo: &Path) -> Result<BTreeSet<String>, Error> {
        let docs = repo.join("docs");
        if !docs.is_dir() {
            return Ok(BTreeSet::new());
        }
        let mut found = BTreeSet::new();
        for file in Self::files_under(&docs)? {
            let is_pic = file
                .extension()
                .is_some_and(|ext| ext == "png" || ext == "svg");
            if !is_pic {
                continue;
            }
            if let Ok(rel) = file.strip_prefix(repo) {
                found.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(found)
    }

    fn up_to_date_for(repo: &Path, target: Version) -> Option<String> {
        if target.is_full() {
            return None;
        }
        let minor = target.minor_base();
        let manifest = Self::read_manifest(repo).ok()??;
        let on_disk = Self::docs_pictures_on_disk(repo).ok()?;
        let listed: BTreeSet<String> = manifest.keys().cloned().collect();
        if on_disk != listed {
            return None;
        }
        for entry in manifest.values() {
            if entry.scene == "hand" {
                continue;
            }
            let entry_version = Version::parse(&entry.version)?;
            if entry_version < minor {
                return None;
            }
        }
        Some(minor.tag())
    }

    fn resolve_version(repo: &Path, given: Option<&str>) -> String {
        if let Some(tag) = given {
            return tag.to_string();
        }
        let described = Command::new("git")
            .args(["describe", "--tags", "--abbrev=0"])
            .current_dir(repo)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|tag| !tag.is_empty());
        described.unwrap_or_else(|| "v0.0.0".to_string())
    }

    fn relative_files(folder: &Path) -> Result<BTreeSet<String>, Error> {
        let mut files = BTreeSet::new();
        if !folder.is_dir() {
            return Ok(files);
        }
        for file in Self::files_under(folder)? {
            if let Ok(rel) = file.strip_prefix(folder) {
                files.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(files)
    }

    fn scene_for(path: &str, existing: Option<&Entry>, drawn: &BTreeSet<String>) -> String {
        if path == "docs/development/devboard.png" {
            return "dev".to_string();
        }
        if path == "docs/using/pr-watch-standard.png" {
            return "standard".to_string();
        }
        if let Some(entry) = existing {
            if matches!(entry.scene.as_str(), "app" | "standard" | "dev" | "hand") {
                return entry.scene.clone();
            }
        }
        if Path::new(path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
        {
            return "hand".to_string();
        }
        if drawn.contains(path) {
            return "app".to_string();
        }
        "hand".to_string()
    }

    fn update_manifest(
        repo: &Path,
        drawn: &BTreeSet<String>,
        version: &str,
    ) -> Result<bool, Error> {
        let existing = Self::read_manifest(repo).ok().flatten().unwrap_or_default();
        let on_disk = Self::docs_pictures_on_disk(repo)?;
        let mut updated = Manifest::new();
        for rel in on_disk {
            let prev = existing.get(&rel);
            let scene = Self::scene_for(&rel, prev, drawn);
            let entry_version = if scene == "hand" {
                prev.map_or_else(|| version.to_string(), |e| e.version.clone())
            } else {
                version.to_string()
            };
            let sha256 = Self::sha256_file(&repo.join(&rel))?;
            updated.insert(
                rel,
                Entry {
                    version: entry_version,
                    scene,
                    sha256,
                },
            );
        }
        Self::write_manifest(repo, &updated)
    }

    fn run(args: &RunArgs, scenes: &dyn Scenes) -> Result<Outcome, Error> {
        let repo = fs::canonicalize(&args.repo).at(args.repo.display().to_string())?;
        if !args.force {
            if let Some(ver) = args.version.as_deref().and_then(Version::parse) {
                if let Some(minor) = Self::up_to_date_for(&repo, ver) {
                    return Ok(Outcome::UpToDate(minor));
                }
            }
        }
        let drawn = repo.join(DRAWN);
        if drawn.exists() {
            fs::remove_dir_all(&drawn).at(drawn.display().to_string())?;
        }
        scenes.draw(&repo, &drawn)?;
        let drawn_paths = Self::relative_files(&drawn)?;
        let changed = Self::changed(&drawn, &repo)?;
        let version = Self::resolve_version(&repo, args.version.as_deref());
        let manifest_updated = Self::update_manifest(&repo, &drawn_paths, &version)?;
        let mut to_stage = changed.clone();
        if manifest_updated {
            to_stage.push(MANIFEST.to_string());
        }
        if !to_stage.is_empty() {
            let added = Command::new("git")
                .args(["add", "--"])
                .args(&to_stage)
                .current_dir(&repo)
                .status()?;
            if !added.success() {
                return Err(Error::Failed(format!("git add failed ({added})")));
            }
        }
        Ok(Outcome::Redrawn {
            changed,
            manifest_updated,
        })
    }

    pub fn changed(drawn: &Path, repo: &Path) -> Result<Vec<String>, Error> {
        let mut changed = Vec::new();
        for picture in Self::files_under(drawn)? {
            let Ok(path) = picture.strip_prefix(drawn) else {
                continue;
            };
            let kept = repo.join(path);
            if !kept.is_file() {
                println!("docs pictures: no {} in the repo, skipped", path.display());
                continue;
            }
            if Self::pixels(&picture)? == Self::pixels(&kept)? {
                continue;
            }
            fs::copy(&picture, &kept).at(kept.display().to_string())?;
            changed.push(path.to_string_lossy().replace('\\', "/"));
        }
        changed.sort();
        Ok(changed)
    }

    fn files_under(folder: &Path) -> Result<Vec<PathBuf>, Error> {
        let mut files = Vec::new();
        for entry in fs::read_dir(folder).at(folder.display().to_string())? {
            let path = entry?.path();
            if path.is_dir() {
                files.extend(Self::files_under(&path)?);
            } else {
                files.push(path);
            }
        }
        Ok(files)
    }

    fn pixels(picture: &Path) -> Result<image::RgbaImage, Error> {
        image::open(picture)
            .map(|read| read.to_rgba8())
            .map_err(|why| Error::Failed(format!("{}: {why}", picture.display())))
    }
}
