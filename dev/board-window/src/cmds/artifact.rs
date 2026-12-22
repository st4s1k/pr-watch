use crate::actionsapi::HOST;
use crate::cmds::githubrelease::resolve_repo;
use crate::error::IoAt;
use crate::github::Github;
use crate::githubrun::COPY;
use crate::Error;
use serde_json::Value;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIST_TIMEOUT: Duration = Duration::from_mins(1);
const ARCHIVE_TIMEOUT: Duration = Duration::from_mins(15);
const ACCEPT: &str = "application/vnd.github+json";

pub const ARGS: &str = "<run-id> <name> <folder> [--host <host>] [--repo <owner/repo>]";
pub const HELP: &str = "downloads one result file set (artifact) of a GitHub Actions run with the Keychain token and unzips it into <folder>, which is created; the token goes to GitHub only, never to the download host, and is never printed. A zip entry that would land outside <folder> refuses the whole download. Default repo: this checkout's origin. Last line: the files written and the folder. Exit 0 ok, 1 not.";

pub struct Artifact {
    run_id: String,
    name: String,
    folder: PathBuf,
    host: Option<String>,
    repo: Option<String>,
}

impl Artifact {
    pub fn of_run(run_id: &str, name: &str, folder: &Path) -> Self {
        Self {
            run_id: run_id.to_string(),
            name: name.to_string(),
            folder: folder.to_path_buf(),
            host: Some(HOST.to_string()),
            repo: Some(COPY.to_string()),
        }
    }

    pub fn main(args: &[String]) -> i32 {
        match Self::parse(args).and_then(|artifact| artifact.run(&Github::new())) {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                why.exit_code()
            }
        }
    }

    fn parse(args: &[String]) -> Result<Self, Error> {
        let usage = || Error::Usage(format!("usage: prw-dev run artifact {ARGS}"));
        let mut host = None;
        let mut repo = None;
        let mut words = Vec::new();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--host" => host = Some(rest.next().ok_or_else(usage)?.clone()),
                "--repo" => repo = Some(rest.next().ok_or_else(usage)?.clone()),
                other if other.starts_with("--") => return Err(usage()),
                word => words.push(word.to_string()),
            }
        }
        let [run_id, name, folder] = <[String; 3]>::try_from(words).map_err(|_| usage())?;
        if run_id.is_empty() || !run_id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::Usage(format!(
                "run id must be a number, got {run_id}"
            )));
        }
        Ok(Self {
            run_id,
            name,
            folder: PathBuf::from(folder),
            host,
            repo,
        })
    }

    pub fn run(&self, gh: &Github) -> Result<String, Error> {
        let target = resolve_repo(self.host.clone(), self.repo.clone())?;
        let url = self.archive_url(gh, &target.host, &target.slug)?;
        let bytes = gh.get_bytes(&target.host, &url, ACCEPT, ARCHIVE_TIMEOUT)?;
        let written = Unzip::new(&self.folder).write(&bytes)?;
        Ok(format!(
            "{written} files written to {}",
            self.folder.display()
        ))
    }

    fn archive_url(&self, gh: &Github, host: &str, slug: &str) -> Result<String, Error> {
        let path = format!(
            "repos/{slug}/actions/runs/{}/artifacts?per_page=100",
            self.run_id
        );
        let raw = gh.get(host, &path, LIST_TIMEOUT)?;
        let listed: Value = serde_json::from_str(&raw)
            .map_err(|why| Error::Unread(format!("GitHub {path}: {why}")))?;
        let artifacts = listed["artifacts"].as_array().cloned().unwrap_or_default();
        let found = artifacts
            .iter()
            .find(|a| a["name"].as_str() == Some(self.name.as_str()))
            .ok_or_else(|| {
                let names: Vec<&str> = artifacts
                    .iter()
                    .filter_map(|a| a["name"].as_str())
                    .collect();
                Error::Failed(format!(
                    "run {} has no artifact named {}; present: {}",
                    self.run_id,
                    self.name,
                    if names.is_empty() {
                        "none".to_string()
                    } else {
                        names.join(", ")
                    }
                ))
            })?;
        if found["expired"].as_bool() == Some(true) {
            return Err(Error::Failed(format!(
                "artifact {} of run {} has expired",
                self.name, self.run_id
            )));
        }
        found["archive_download_url"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| {
                Error::Unread(format!(
                    "artifact {} has no archive_download_url",
                    self.name
                ))
            })
    }
}

struct Unzip<'a> {
    folder: &'a Path,
}

impl<'a> Unzip<'a> {
    fn new(folder: &'a Path) -> Self {
        Self { folder }
    }

    fn write(&self, bytes: &[u8]) -> Result<usize, Error> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|why| Error::Unread(format!("the download is not a zip: {why}")))?;
        let mut planned = Vec::new();
        for index in 0..archive.len() {
            let entry = archive
                .by_index(index)
                .map_err(|why| Error::Unread(format!("zip entry {index}: {why}")))?;
            let inside = entry.enclosed_name().ok_or_else(|| {
                Error::Refused(format!(
                    "zip entry {} would land outside the folder; nothing written",
                    String::from_utf8_lossy(entry.name_raw())
                ))
            })?;
            planned.push((index, self.folder.join(inside), entry.is_dir()));
        }
        fs::create_dir_all(self.folder).at(self.folder.display().to_string())?;
        let mut files = 0;
        for (index, path, is_dir) in planned {
            if is_dir {
                fs::create_dir_all(&path).at(path.display().to_string())?;
                continue;
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).at(parent.display().to_string())?;
            }
            let mut content = Vec::new();
            archive
                .by_index(index)
                .and_then(|mut entry| entry.read_to_end(&mut content).map_err(Into::into))
                .map_err(|why| Error::Unread(format!("zip entry {}: {why}", path.display())))?;
            fs::write(&path, content).at(path.display().to_string())?;
            files += 1;
        }
        Ok(files)
    }
}
