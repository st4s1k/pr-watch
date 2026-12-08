use super::{DocsPictures, Scenes};
use crate::reader::stuck::{self, Tone};
use crate::Error;
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PICTURE: &str = "docs/using/picture.png";

struct Folders {
    root: PathBuf,
    drawn: PathBuf,
    repo: PathBuf,
}

impl Folders {
    fn new(name: &str) -> Folders {
        let root =
            std::env::temp_dir().join(format!("docs-pictures-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folders = Folders {
            drawn: root.join("drawn"),
            repo: root.join("repo"),
            root,
        };
        for side in [&folders.drawn, &folders.repo] {
            fs::create_dir_all(side.join(PICTURE).parent().unwrap()).unwrap();
        }
        folders
    }

    fn kept(&self) -> Vec<u8> {
        fs::read(self.repo.join(PICTURE)).unwrap()
    }

    fn git(&self, args: &[&str]) -> Vec<u8> {
        let run = Command::new("git")
            .args(args)
            .current_dir(&self.repo)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(run.status.success(), "git {args:?}: {run:?}");
        run.stdout
    }

    fn step(&self, scenes: &dyn Scenes) -> Vec<(String, Tone, String)> {
        assert_eq!(DocsPictures::step(&self.root, &self.repo, scenes), 0);
        stuck::failed_marks(&self.root.join("state"))
            .into_iter()
            .map(|row| (row.key, row.tone, row.what))
            .collect()
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Draws(u8);

impl Scenes for Draws {
    fn draw(&self, _repo: &Path, into: &Path) -> Result<(), Error> {
        fs::create_dir_all(into.join(PICTURE).parent().unwrap())?;
        shade(self.0).save(into.join(PICTURE)).unwrap();
        Ok(())
    }
}

struct Fails;

impl Scenes for Fails {
    fn draw(&self, _repo: &Path, _into: &Path) -> Result<(), Error> {
        Err(Error::Failed("no test to run".into()))
    }
}

fn not_redrawn(why: &str) -> bool {
    why.starts_with("docs pictures not redrawn: ")
}

fn shade(red: u8) -> RgbaImage {
    RgbaImage::from_pixel(4, 3, Rgba([red, 20, 30, 255]))
}

#[test]
fn a_picture_whose_pixels_changed_is_copied_and_named() {
    let folders = Folders::new("changed");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    shade(200).save(folders.drawn.join(PICTURE)).unwrap();

    let changed = DocsPictures::changed(&folders.drawn, &folders.repo).unwrap();

    assert_eq!(changed, [PICTURE]);
    assert_eq!(
        folders.kept(),
        fs::read(folders.drawn.join(PICTURE)).unwrap()
    );
}

#[test]
fn a_picture_with_the_same_pixels_in_other_bytes_is_left() {
    let folders = Folders::new("other-bytes");
    RgbImage::from_pixel(4, 3, Rgb([10, 20, 30]))
        .save(folders.repo.join(PICTURE))
        .unwrap();
    shade(10).save(folders.drawn.join(PICTURE)).unwrap();
    let before = folders.kept();
    assert_ne!(before, fs::read(folders.drawn.join(PICTURE)).unwrap());

    let changed = DocsPictures::changed(&folders.drawn, &folders.repo).unwrap();

    assert!(changed.is_empty(), "{changed:?}");
    assert_eq!(folders.kept(), before);
}

#[test]
fn a_picture_with_the_same_bytes_is_left() {
    let folders = Folders::new("same");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    shade(10).save(folders.drawn.join(PICTURE)).unwrap();

    let changed = DocsPictures::changed(&folders.drawn, &folders.repo).unwrap();

    assert!(changed.is_empty(), "{changed:?}");
}

#[test]
fn the_step_stages_a_docs_picture_whose_pixels_changed() {
    let folders = Folders::new("staged");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    folders.git(&["init", "--quiet"]);
    folders.git(&["add", PICTURE]);

    let rows = folders.step(&Draws(200));

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(
        folders.git(&["show", &format!(":{PICTURE}")]),
        folders.kept()
    );
    assert_eq!(
        image::open(folders.repo.join(PICTURE)).unwrap().to_rgba8(),
        shade(200)
    );
}

#[test]
fn a_failed_draw_is_a_stuck_row_until_a_draw_works() {
    let folders = Folders::new("draw-fails");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();

    let rows = folders.step(&Fails);

    let [(key, tone, what)] = rows.as_slice() else {
        panic!("{rows:?}");
    };
    assert_eq!((key.as_str(), *tone), ("docs-pictures-failed", Tone::Error));
    assert!(
        not_redrawn(what) && what.contains("no test to run"),
        "{what}"
    );
    let rows = folders.step(&Draws(10));
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn a_changed_picture_that_cannot_be_staged_is_a_stuck_row() {
    let folders = Folders::new("add-fails");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    fs::write(folders.repo.join(".git"), "gitdir: nowhere\n").unwrap();

    let rows = folders.step(&Draws(200));

    assert!(
        matches!(rows.as_slice(), [(_, _, what)] if not_redrawn(what) && what.contains("git add")),
        "{rows:?}"
    );
}
