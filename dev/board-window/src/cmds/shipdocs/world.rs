// The World of ship-docs, read and written for real: the build folder's files, what the build adds (diff.rs, git in that
// folder), its side-by-side pictures' words (pictures/realwords.rs by the Swift tools) and the installed prw's writing
// check, run in the caller's folder. It was runner/ts/shipdocsworld.mjs.
use super::diff::{Added, Diff};
use super::{Ran, World};
use crate::error::IoAt;
use crate::pictures::neutral::{Neutral, Pair};
use crate::pictures::realwords::{RealWords, Shown};
use crate::pictures::swifttool::SwiftTool;
use crate::Error;
use std::io::{ErrorKind, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

const PNG: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

/// The ship-docs World on a real build folder
pub struct Real {
    tools: PathBuf,
    wt: PathBuf,
    pairs: Option<Vec<Pair>>, // the real words, read once, only when there is a picture to read
}

impl Real {
    /// The build folder `wt`, for the tools folder `tools`
    pub fn at(tools: &Path, wt: &str) -> Real {
        Real {
            tools: tools.to_path_buf(),
            wt: PathBuf::from(wt),
            pairs: None,
        }
    }

    /// Whether the file starts as a PNG does; not one the build deleted
    fn is_png(path: &Path) -> bool {
        let mut head = [0u8; 8];
        std::fs::File::open(path)
            .is_ok_and(|mut file| file.read_exact(&mut head).is_ok() && head == PNG)
    }
}

impl World for Real {
    fn tools(&self) -> String {
        self.tools.display().to_string()
    }

    fn folder(&self) -> String {
        let mut whole = PathBuf::new();
        for part in std::path::absolute(&self.wt)
            .unwrap_or_else(|_| self.wt.clone())
            .components()
        {
            if part == Component::ParentDir {
                whole.pop(); // "..": the folder above, so its last name is a folder's own
            } else {
                whole.push(part);
            }
        }
        whole.display().to_string()
    }

    fn read(&mut self, path: &str) -> Result<String, Error> {
        let bytes = std::fs::read(path).at(path)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned()) // bad bytes read as node read them
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), Error> {
        std::fs::write(path, text).at(path)
    }

    fn added(&mut self, paths: &[&str]) -> Vec<Added> {
        Diff::added(&self.wt, paths)
    }

    fn pictures(&mut self) -> Vec<String> {
        Diff::looks(&self.wt)
            .into_iter()
            .filter(|name| Real::is_png(&self.wt.join(name)))
            .collect() // sorted: a set
    }

    fn shows(&mut self, picture: &str) -> Result<Vec<Shown>, Error> {
        let tools = self.tools.clone();
        if self.pairs.is_none() {
            self.pairs = Some(Neutral::pairs(&tools, &Neutral::config(&tools))?);
        }
        let swift =
            |name: &str, args: &[String], given: &str| SwiftTool::run(&tools, name, args, given);
        RealWords::check(
            &swift,
            &self.wt.join(picture),
            self.pairs.as_deref().unwrap_or_default(),
            None,
            false,
        )
    }

    fn writing(&mut self, section: &str) -> Option<Ran> {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        match Command::new("prw")
            .args(["writing", "check", section])
            .output()
        {
            Err(e) if e.kind() == ErrorKind::NotFound => None, // no prw on the PATH
            Err(e) => Some(Ran {
                status: 1,
                out: String::new(),
                err: e.to_string(),
            }),
            Ok(ran) => {
                let status = ran
                    .status
                    .code()
                    .or(ran.status.signal().map(|signal| -signal))
                    .unwrap_or(1);
                Some(Ran {
                    status,
                    out: text(&ran.stdout),
                    err: text(&ran.stderr),
                })
            }
        }
    }
}
