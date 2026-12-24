use image::{Rgb, RgbImage, Rgba, RgbaImage};
use prw_dev::reader::stuck::{self, Tone};
use prw_dev::ship::pictures::{DocsPictures, Entry, Manifest, RunArgs, Scenes, Version, MANIFEST};
use prw_dev::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const PICTURE: &str = "docs/using/picture.png";
const STANDARD_PICTURE: &str = "docs/using/pr-watch-standard.png";
const DEV_PICTURE: &str = "docs/development/devboard.png";
const HAND_PICTURE: &str = "docs/how-it-works/ticket-states/states.svg";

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

    fn init_git(&self) {
        self.git(&["init", "--quiet"]);
        self.git(&["add", PICTURE]);
    }

    fn seed_manifest(&self, entries: &[(&str, &str, &str)]) {
        let mut manifest = Manifest::new();
        for (path, version, scene) in entries {
            let full = self.repo.join(path);
            let sha256 = DocsPictures::sha256_file(&full).unwrap();
            manifest.insert(
                (*path).to_string(),
                Entry {
                    version: (*version).to_string(),
                    scene: (*scene).to_string(),
                    sha256,
                },
            );
        }
        DocsPictures::write_manifest(&self.repo, &manifest).unwrap();
    }

    fn step(&self, scenes: &dyn Scenes) -> Vec<(String, Tone, String)> {
        self.step_with(None, false, scenes)
    }

    fn step_with(
        &self,
        version: Option<&str>,
        force: bool,
        scenes: &dyn Scenes,
    ) -> Vec<(String, Tone, String)> {
        let args = RunArgs {
            repo: self.repo.clone(),
            version: version.map(String::from),
            force,
        };
        assert_eq!(DocsPictures::step_with(&self.root, &args, scenes), 0);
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

struct CountingDraws {
    red: u8,
    standard_red: Option<u8>,
    dev_red: Option<u8>,
    calls: AtomicUsize,
}

impl CountingDraws {
    fn new(red: u8) -> Self {
        Self {
            red,
            standard_red: None,
            dev_red: None,
            calls: AtomicUsize::new(0),
        }
    }

    fn with_standard(mut self, standard_red: u8) -> Self {
        self.standard_red = Some(standard_red);
        self
    }

    fn with_dev(mut self, dev_red: u8) -> Self {
        self.dev_red = Some(dev_red);
        self
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Scenes for CountingDraws {
    fn draw(&self, _repo: &Path, into: &Path) -> Result<(), Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        fs::create_dir_all(into.join(PICTURE).parent().unwrap())?;
        shade(self.red).save(into.join(PICTURE)).unwrap();
        if let Some(standard_red) = self.standard_red {
            fs::create_dir_all(into.join(STANDARD_PICTURE).parent().unwrap())?;
            shade(standard_red)
                .save(into.join(STANDARD_PICTURE))
                .unwrap();
        }
        if let Some(dev_red) = self.dev_red {
            fs::create_dir_all(into.join(DEV_PICTURE).parent().unwrap())?;
            shade(dev_red).save(into.join(DEV_PICTURE)).unwrap();
        }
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
    folders.init_git();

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
    folders.init_git();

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

#[test]
fn full_release_redraws_and_updates_manifest() {
    let folders = Folders::new("full-release");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    fs::create_dir_all(folders.repo.join(DEV_PICTURE).parent().unwrap()).unwrap();
    shade(20).save(folders.repo.join(DEV_PICTURE)).unwrap();
    fs::create_dir_all(folders.repo.join(HAND_PICTURE).parent().unwrap()).unwrap();
    fs::write(folders.repo.join(HAND_PICTURE), "<svg/>").unwrap();
    folders.seed_manifest(&[
        (PICTURE, "v1.432.0", "app"),
        (DEV_PICTURE, "v1.432.0", "dev"),
        (HAND_PICTURE, "v1.400.0", "hand"),
    ]);
    folders.init_git();

    let scenes = CountingDraws::new(200).with_dev(150);
    let rows = folders.step_with(Some("v1.433.0"), false, &scenes);

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(scenes.calls(), 1);
    let manifest = DocsPictures::read_manifest(&folders.repo).unwrap().unwrap();
    assert_eq!(manifest[PICTURE].version, "v1.433.0");
    assert_eq!(manifest[PICTURE].scene, "app");
    assert_eq!(
        manifest[PICTURE].sha256,
        DocsPictures::sha256_file(&folders.repo.join(PICTURE)).unwrap()
    );
    assert_eq!(manifest[DEV_PICTURE].version, "v1.433.0");
    assert_eq!(manifest[DEV_PICTURE].scene, "dev");
    assert_eq!(
        manifest[DEV_PICTURE].sha256,
        DocsPictures::sha256_file(&folders.repo.join(DEV_PICTURE)).unwrap()
    );
    assert_eq!(manifest[HAND_PICTURE].version, "v1.400.0");
    assert_eq!(manifest[HAND_PICTURE].scene, "hand");
    assert_eq!(
        folders.git(&["show", &format!(":{MANIFEST}")]),
        fs::read(folders.repo.join(MANIFEST)).unwrap()
    );
}

#[test]
fn patch_release_skips_redraw_when_manifest_is_up_to_date() {
    let folders = Folders::new("patch-skip");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    fs::create_dir_all(folders.repo.join(HAND_PICTURE).parent().unwrap()).unwrap();
    fs::write(folders.repo.join(HAND_PICTURE), "<svg/>").unwrap();
    folders.seed_manifest(&[
        (PICTURE, "v1.433.0", "app"),
        (HAND_PICTURE, "v1.400.0", "hand"),
    ]);

    let scenes = CountingDraws::new(200);
    let rows = folders.step_with(Some("v1.433.1"), false, &scenes);

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(scenes.calls(), 0);
    assert_eq!(
        image::open(folders.repo.join(PICTURE)).unwrap().to_rgba8(),
        shade(10)
    );
}

#[test]
fn force_flag_redraws_on_patch_release() {
    let folders = Folders::new("patch-force");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    folders.seed_manifest(&[(PICTURE, "v1.433.0", "app")]);
    folders.init_git();

    let scenes = CountingDraws::new(200);
    let rows = folders.step_with(Some("v1.433.1"), true, &scenes);

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(scenes.calls(), 1);
    let manifest = DocsPictures::read_manifest(&folders.repo).unwrap().unwrap();
    assert_eq!(manifest[PICTURE].version, "v1.433.1");
}

#[test]
fn patch_release_redraws_when_an_entry_is_stale_or_missing() {
    let folders = Folders::new("patch-stale");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    folders.seed_manifest(&[(PICTURE, "v1.432.0", "app")]);
    folders.init_git();

    let scenes = CountingDraws::new(200);
    let rows = folders.step_with(Some("v1.433.1"), false, &scenes);

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(scenes.calls(), 1);
    let manifest = DocsPictures::read_manifest(&folders.repo).unwrap().unwrap();
    assert_eq!(manifest[PICTURE].version, "v1.433.1");

    fs::create_dir_all(folders.repo.join(DEV_PICTURE).parent().unwrap()).unwrap();
    shade(30).save(folders.repo.join(DEV_PICTURE)).unwrap();
    let scenes_missing = CountingDraws::new(200).with_dev(180);
    let rows = folders.step_with(Some("v1.433.2"), false, &scenes_missing);

    assert!(rows.is_empty(), "{rows:?}");
    assert_eq!(scenes_missing.calls(), 1);
    let manifest = DocsPictures::read_manifest(&folders.repo).unwrap().unwrap();
    assert_eq!(manifest[DEV_PICTURE].version, "v1.433.2");
    assert_eq!(manifest[DEV_PICTURE].scene, "dev");
}

#[test]
fn version_and_arg_parsing_handle_valid_and_invalid_forms() {
    assert_eq!(
        Version::parse("v1.433.0"),
        Some(Version {
            major: 1,
            minor: 433,
            patch: 0
        })
    );
    assert!(Version::parse("v1.433.0").unwrap().is_full());
    assert!(!Version::parse("v1.433.1").unwrap().is_full());
    assert_eq!(
        Version::parse("v1.433.7").unwrap().minor_base().tag(),
        "v1.433.0"
    );
    assert_eq!(Version::parse("bad"), None);

    let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    assert_eq!(
        DocsPictures::parse_args(&s(&["/repo", "--version", "v1.433.0", "--force"])),
        Some(RunArgs {
            repo: PathBuf::from("/repo"),
            version: Some("v1.433.0".into()),
            force: true,
        })
    );
    assert_eq!(DocsPictures::parse_args(&s(&[])), None);
    assert_eq!(DocsPictures::parse_args(&s(&["/repo", "--version"])), None);
    assert_eq!(DocsPictures::parse_args(&s(&["/repo", "--unknown"])), None);
}

#[test]
fn window_tests_takes_cargo_slot_only_during_draw_when_unheld() {
    use prw_dev::ship::cargo::Cargo;
    use prw_dev::ship::pictures::WindowTests;
    use std::os::unix::fs::PermissionsExt;

    let folders = Folders::new("window-slot");
    let cargo_home = folders.root.join("cargo-home");
    fs::create_dir_all(&cargo_home).unwrap();
    let slot = Cargo::slots_in(&cargo_home)[0].clone();
    let log = folders.root.join("cargo.log");
    let fake_cargo = folders.root.join("fake-cargo.sh");
    fs::write(
        &fake_cargo,
        format!(
            "#!/bin/sh\n\
             if [ -d \"{}\" ]; then locked=yes; else locked=no; fi\n\
             printf '%s:%s\\n' \"$locked\" \"${{PRW_CARGO_SLOT_HELD-unset}}\" >> \"{}\"\n",
            slot.display(),
            log.display(),
        ),
    )
    .unwrap();
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(0o755)).unwrap();

    WindowTests::draw_in(
        &folders.repo,
        &folders.drawn,
        &cargo_home,
        &fake_cargo,
        false,
    )
    .unwrap();
    assert!(!slot.exists());
    assert_eq!(fs::read_to_string(&log).unwrap(), "yes:1\nyes:1\nyes:1\n");

    fs::write(&log, "").unwrap();
    WindowTests::draw_in(
        &folders.repo,
        &folders.drawn,
        &cargo_home,
        &fake_cargo,
        true,
    )
    .unwrap();
    assert!(!slot.exists());
    assert_eq!(fs::read_to_string(&log).unwrap(), "no:1\nno:1\nno:1\n");
}

#[test]
fn standard_picture_is_recorded_with_standard_scene() {
    let folders = Folders::new("standard-scene");
    shade(10).save(folders.repo.join(PICTURE)).unwrap();
    shade(25).save(folders.repo.join(STANDARD_PICTURE)).unwrap();
    folders.init_git();
    folders.git(&["add", STANDARD_PICTURE]);

    let scenes = CountingDraws::new(200).with_standard(180);
    let rows = folders.step_with(Some("v1.462.0"), false, &scenes);

    assert!(rows.is_empty(), "{rows:?}");
    let manifest = DocsPictures::read_manifest(&folders.repo).unwrap().unwrap();
    assert_eq!(manifest[STANDARD_PICTURE].scene, "standard");
    assert_eq!(manifest[STANDARD_PICTURE].version, "v1.462.0");
    assert_eq!(
        manifest[STANDARD_PICTURE].sha256,
        DocsPictures::sha256_file(&folders.repo.join(STANDARD_PICTURE)).unwrap()
    );
}
