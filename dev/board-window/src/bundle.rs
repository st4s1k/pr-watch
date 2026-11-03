// `board-window app`: puts the Devboard app in ~/Applications (the maintainer, 2026-11-01: "App, no DMG, but only by
// choice"). The app's program is a link to this clone's release build, so it always runs the latest build and knows
// its clone. dev/setup.sh never makes it.
use std::fs;
use std::path::{Path, PathBuf};

const ID: &str = "local.pr-watch.devboard";
const ICON: &[u8] = include_bytes!("../assets/devboard-icon.png");

/// The tools folder of a program at <tools>/board-window/target/release/board-window (a link is followed); none if not
pub fn tools_of(exe: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(exe).ok()?;
    let tools = real.ancestors().nth(4)?;
    tools.join("run-queue.sh").is_file().then(|| tools.to_path_buf())
}

fn plist() -> String {
    let pairs = [
        ("CFBundleName", "Devboard"),
        ("CFBundleDisplayName", "Devboard"),
        ("CFBundleIdentifier", ID),
        ("CFBundleExecutable", "board-window"),
        ("CFBundleIconFile", "devboard.icns"),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleVersion", "1"),
    ];
    let body: String = pairs.iter().map(|(k, v)| format!("<key>{k}</key><string>{v}</string>\n")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n{body}<key>NSHighResolutionCapable</key><true/>\n</dict>\n</plist>\n"
    )
}

fn icns() -> Result<Vec<u8>, String> {
    let pic = icns::Image::read_png(ICON).map_err(|e| e.to_string())?;
    let mut family = icns::IconFamily::new();
    family.add_icon(&pic).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    family.write(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Writes <apps>/Devboard.app; replaces one only when it is the devboard's own
pub fn make(tools: &Path, apps: &Path) -> Result<PathBuf, String> {
    let app = apps.join("Devboard.app");
    if app.exists() {
        let own = fs::read_to_string(app.join("Contents/Info.plist")).is_ok_and(|p| p.contains(ID));
        if !own {
            return Err("~/Applications/Devboard.app is not the devboard's: left as it is.".into());
        }
        fs::remove_dir_all(&app).map_err(|e| e.to_string())?;
    }
    let (macos, res) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    for d in [&macos, &res] {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(app.join("Contents/Info.plist"), plist()).map_err(|e| e.to_string())?;
    fs::write(res.join("devboard.icns"), icns()?).map_err(|e| e.to_string())?;
    let program = tools.join("board-window/target/release/board-window");
    std::os::unix::fs::symlink(program, macos.join("board-window")).map_err(|e| e.to_string())?;
    Ok(app)
}

pub fn main(args: &[String]) -> i32 {
    let _ = args;
    let tools = std::env::current_exe().ok().and_then(|e| tools_of(&e));
    let home = std::env::var("HOME").unwrap_or_default();
    let done = tools
        .ok_or_else(|| "board-window app: run it from the clone's target/release.".to_string())
        .and_then(|t| make(&t, &Path::new(&home).join("Applications")));
    match done {
        Ok(_) => {
            println!("The Devboard app is in ~/Applications: open it from the Dock or Spotlight.");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
