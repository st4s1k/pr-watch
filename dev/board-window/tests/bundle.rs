// The PR Watch (Devboard) app (bundle.rs): made in a temp apps folder from a made-up tools folder; no window opens.
use icns::{IconFamily, IconType};
use prw_dev::bundle::{Bundle, NAME};
use prw_dev::program::Program;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// The temp folder of one test, removed when the test ends
struct Root(PathBuf);
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_tools(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir.join("board-window/target/release")).unwrap();
    fs::write(dir.join("board-window/Cargo.toml"), "").unwrap(); // the mark of a tools folder
    fs::write(dir.join("board-window/target/release/prw-dev"), "x").unwrap();
    dir.to_path_buf()
}

fn world(name: &str) -> (Root, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("bundle-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tools = make_tools(&root.join("tools"));
    let apps = root.join("Applications");
    fs::create_dir_all(&apps).unwrap();
    (Root(root), tools, apps)
}

#[test]
fn the_app_is_named_pr_watch_devboard_and_links_the_clones_build() {
    let (_root, tools, apps) = world("make");
    let app = Bundle::make(&tools, &apps).unwrap();
    assert_eq!(app, apps.join(format!("{NAME}.app")));
    let plist = fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
    assert!(plist.contains("<key>CFBundleName</key><string>PR Watch (Devboard)</string>"));
    assert!(plist.contains("<key>CFBundleDisplayName</key><string>PR Watch (Devboard)</string>"));
    assert!(plist.contains("<key>CFBundleExecutable</key><string>prw-dev</string>"));
    assert!(plist.contains("local.pr-watch.devboard"));
    let link = app.join("Contents/MacOS/prw-dev");
    assert_eq!(
        fs::canonicalize(&link).unwrap(),
        fs::canonicalize(tools.join("board-window/target/release/prw-dev")).unwrap()
    );
    Bundle::make(&tools, &apps).unwrap(); // its own app is replaced
}

#[test]
fn the_icon_holds_every_size_16_to_1024() {
    let (_root, tools, apps) = world("icon");
    let app = Bundle::make(&tools, &apps).unwrap();
    let family =
        IconFamily::read(File::open(app.join("Contents/Resources/devboard.icns")).unwrap())
            .unwrap();
    let got = family.available_icons();
    for want in [
        IconType::RGBA32_16x16,
        IconType::RGBA32_16x16_2x,
        IconType::RGBA32_32x32,
        IconType::RGBA32_32x32_2x,
        IconType::RGBA32_128x128,
        IconType::RGBA32_128x128_2x,
        IconType::RGBA32_256x256,
        IconType::RGBA32_256x256_2x,
        IconType::RGBA32_512x512,
        IconType::RGBA32_512x512_2x,
    ] {
        assert!(got.contains(&want), "missing {want:?} in {got:?}");
    }
}

#[test]
fn open_makes_a_missing_app_then_launches() {
    let (_root, tools, apps) = world("open-missing");
    let mut launched = vec![];
    let made = Bundle::open_app(&tools, &apps, |app| {
        launched.push(app.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert!(made);
    assert_eq!(launched, vec![apps.join("PR Watch (Devboard).app")]);
    assert!(apps
        .join("PR Watch (Devboard).app/Contents/MacOS/prw-dev")
        .exists());
}

#[test]
fn open_leaves_a_present_app() {
    let (_root, tools, apps) = world("open-present");
    let app = Bundle::make(&tools, &apps).unwrap();
    let marker = app.join("Contents/marker");
    fs::write(&marker, "keep").unwrap();
    let mut launched = vec![];
    let made = Bundle::open_app(&tools, &apps, |a| {
        launched.push(a.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert!(!made);
    assert!(marker.exists(), "the present app was remade");
    assert_eq!(launched, vec![app]);
}

#[test]
fn open_remakes_a_dead_link() {
    let (root, tools_a, apps) = world("open-dead");
    let tools_b = make_tools(&root.0.join("tools-b"));
    let app = Bundle::make(&tools_a, &apps).unwrap();
    fs::remove_dir_all(&tools_a).unwrap();
    assert!(fs::metadata(app.join("Contents/MacOS/prw-dev")).is_err());
    let mut launched = vec![];
    let made = Bundle::open_app(&tools_b, &apps, |a| {
        launched.push(a.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert!(made);
    assert_eq!(
        fs::canonicalize(app.join("Contents/MacOS/prw-dev")).unwrap(),
        fs::canonicalize(tools_b.join("board-window/target/release/prw-dev")).unwrap()
    );
    assert_eq!(launched, vec![app]);
}

#[test]
fn an_old_devboard_app_is_removed_another_is_kept() {
    let (root, _tools, apps) = world("remove-old");
    let home_apps = root.0.join("home-apps");
    let own_old = apps.join("Devboard.app/Contents");
    fs::create_dir_all(&own_old).unwrap();
    fs::write(
        own_old.join("Info.plist"),
        "<string>local.pr-watch.devboard</string>",
    )
    .unwrap();
    let other_old = home_apps.join("Devboard.app/Contents");
    fs::create_dir_all(&other_old).unwrap();
    fs::write(
        other_old.join("Info.plist"),
        "<string>com.other.devboard</string>",
    )
    .unwrap();
    Bundle::remove_old(&[&apps, &home_apps]);
    assert!(
        !apps.join("Devboard.app").exists(),
        "old Devboard.app stayed"
    );
    assert!(
        home_apps.join("Devboard.app").exists(),
        "another Devboard.app was removed"
    );
}

#[test]
fn stage_holds_the_app_and_an_applications_link() {
    let (root, tools, _apps) = world("stage");
    let dir = root.0.join("dmg-stage");
    let app = Bundle::stage(&tools, &dir).unwrap();
    assert_eq!(app, dir.join("PR Watch (Devboard).app"));
    assert!(app.join("Contents/MacOS/prw-dev").exists());
    assert_eq!(
        fs::read_link(dir.join("Applications")).unwrap(),
        Path::new("/Applications")
    );
}

#[test]
fn tools_of_finds_the_clone_from_the_link() {
    let (_root, tools, apps) = world("tools");
    let app = Bundle::make(&tools, &apps).unwrap();
    let found = Program::tools_of(&app.join("Contents/MacOS/prw-dev")).unwrap();
    assert_eq!(found, fs::canonicalize(&tools).unwrap());
    fs::remove_file(tools.join("board-window/Cargo.toml")).unwrap();
    assert!(Program::tools_of(&app.join("Contents/MacOS/prw-dev")).is_none());
    assert!(Program::tools_of(Path::new("/nonexistent/x")).is_none());
}

#[test]
fn another_apps_folder_is_left_alone() {
    let (_root, tools, apps) = world("other");
    let other = apps.join("PR Watch (Devboard).app/Contents");
    fs::create_dir_all(&other).unwrap();
    fs::write(
        other.join("Info.plist"),
        "<string>com.someone.else</string>",
    )
    .unwrap();
    let err = Bundle::make(&tools, &apps).unwrap_err().to_string();
    assert!(
        err.contains("is not the devboard's") && err.contains(&apps.display().to_string()),
        "{err}"
    );
    assert!(other.join("Info.plist").exists());
}
