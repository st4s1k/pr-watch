use crate::cmds::devhome::DevHome;
use crate::error::IoAt;
use crate::program::Program;
use crate::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SCENES: &str = "test(=docs::docs_pictures)";
const DRAWN: &str = "target/docs-pictures";
pub const PICTURES_FAILED: &str = "docs-pictures.failed";

pub trait Scenes {
    fn draw(&self, repo: &Path, into: &Path) -> Result<(), Error>;
}

struct WindowTests;

impl Scenes for WindowTests {
    fn draw(&self, repo: &Path, into: &Path) -> Result<(), Error> {
        let tests = Command::new(Program::cargo_of_env())
            .args(["nextest", "run", "-p", "prw-window", "-E", SCENES])
            .current_dir(repo)
            .env("PRW_PICTURES", into)
            .status()?;
        if !tests.success() {
            return Err(Error::Failed(format!("the scenes failed ({tests})")));
        }
        Ok(())
    }
}

pub struct DocsPictures;

impl DocsPictures {
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let [repo] = args else {
            eprintln!("usage: prw-dev run docs-pictures <repo>");
            return 2;
        };
        Self::step(tools, Path::new(repo), &WindowTests)
    }

    pub fn step(tools: &Path, repo: &Path, scenes: &dyn Scenes) -> i32 {
        let began = Instant::now();
        let redrawn = Self::redraw(repo, scenes);
        Self::mark(tools, redrawn.as_ref().err());
        let took = began.elapsed().as_secs();
        match redrawn {
            Ok(changed) if changed.is_empty() => {
                println!("docs pictures: no docs picture changed ({took} s)");
            }
            Ok(changed) => println!(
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

    fn redraw(repo: &Path, scenes: &dyn Scenes) -> Result<Vec<String>, Error> {
        let repo = fs::canonicalize(repo).at(repo.display().to_string())?;
        let drawn = repo.join(DRAWN);
        if drawn.exists() {
            fs::remove_dir_all(&drawn).at(drawn.display().to_string())?;
        }
        scenes.draw(&repo, &drawn)?;
        let changed = Self::changed(&drawn, &repo)?;
        if !changed.is_empty() {
            let added = Command::new("git")
                .args(["add", "--"])
                .args(&changed)
                .current_dir(&repo)
                .status()?;
            if !added.success() {
                return Err(Error::Failed(format!("git add failed ({added})")));
            }
        }
        Ok(changed)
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
            changed.push(path.display().to_string());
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

#[cfg(test)]
#[path = "tests/pictures.rs"]
mod tests;
