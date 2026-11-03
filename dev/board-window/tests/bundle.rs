// The Devboard app (bundle.rs): made in a temp apps folder from a made-up tools folder; no window opens.
use board_window::bundle::{make, tools_of};
use std::fs;
use std::path::{Path, PathBuf};

/// The temp folder of one test, removed when the test ends
struct Root(PathBuf);
impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn world(name: &str) -> (Root, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("bundle-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tools = root.join("tools");
    fs::create_dir_all(tools.join("board-window/target/release")).unwrap();
    fs::write(tools.join("run-queue.sh"), "").unwrap();
    fs::write(tools.join("board-window/target/release/board-window"), "x").unwrap();
    let apps = root.join("Applications");
    fs::create_dir_all(&apps).unwrap();
    (Root(root), tools, apps)
}

#[test]
fn the_app_names_its_binary_and_links_the_clones_build() {
    let (_root, tools, apps) = world("make");
    let app = make(&tools, &apps).unwrap();
    let plist = fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
    assert!(plist.contains("<key>CFBundleExecutable</key><string>board-window</string>"));
    assert!(plist.contains("local.pr-watch.devboard"));
    let link = app.join("Contents/MacOS/board-window");
    assert_eq!(fs::canonicalize(&link).unwrap(), fs::canonicalize(tools.join("board-window/target/release/board-window")).unwrap());
    assert!(fs::metadata(app.join("Contents/Resources/devboard.icns")).unwrap().len() > 0);
    make(&tools, &apps).unwrap(); // its own app is replaced
}

#[test]
fn tools_of_finds_the_clone_from_the_link() {
    let (_root, tools, apps) = world("tools");
    let app = make(&tools, &apps).unwrap();
    let found = tools_of(&app.join("Contents/MacOS/board-window")).unwrap();
    assert_eq!(found, fs::canonicalize(&tools).unwrap());
    fs::remove_file(tools.join("run-queue.sh")).unwrap();
    assert!(tools_of(&app.join("Contents/MacOS/board-window")).is_none());
    assert!(tools_of(Path::new("/nonexistent/x")).is_none());
}

#[test]
fn another_apps_folder_is_left_alone() {
    let (_root, tools, apps) = world("other");
    let other = apps.join("Devboard.app/Contents");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("Info.plist"), "<string>com.someone.else</string>").unwrap();
    let err = make(&tools, &apps).unwrap_err();
    assert!(err.contains("is not the devboard's"), "{err}");
    assert!(other.join("Info.plist").exists());
}
