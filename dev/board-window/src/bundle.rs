// `prw-dev app`: installs PR Watch (Devboard).app in /Applications and writes state/Devboard.dmg.
// `prw-dev open`: installs the app when it is missing or its link is dead, then opens it.
// The app's program is a link to this clone's release build, so it always runs the latest build and knows its clone.
use icns::{IconFamily, IconType, PixelFormat};
use image::imageops::{resize, FilterType};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const NAME: &str = "PR Watch (Devboard)";
const ID: &str = "local.pr-watch.devboard";
const ICON: &[u8] = include_bytes!("../assets/devboard-app-icon.png");

const TYPES: &[(IconType, u32)] = &[
    (IconType::RGBA32_16x16, 16),
    (IconType::RGBA32_16x16_2x, 32),
    (IconType::RGBA32_32x32, 32),
    (IconType::RGBA32_32x32_2x, 64),
    (IconType::RGBA32_128x128, 128),
    (IconType::RGBA32_128x128_2x, 256),
    (IconType::RGBA32_256x256, 256),
    (IconType::RGBA32_256x256_2x, 512),
    (IconType::RGBA32_512x512, 512),
    (IconType::RGBA32_512x512_2x, 1024),
];

/// Where the built program is, from the tools folder: every part it starts of its own, and every reader that finds one in ps
pub const PROGRAM: &str = "board-window/target/release/prw-dev";

/// The built program of that tools folder
pub fn program_of(tools: &Path) -> PathBuf {
    tools.join(PROGRAM)
}

/// The start of every command line that names a part: "<program> run" (a tmux session, a hook, a merge driver)
pub fn run_line(tools: &Path) -> String {
    format!("{} run", program_of(tools).display())
}

/// One part of the program as a process of its own in that tools folder: `prw-dev run`, its words still to add
pub fn part(tools: &Path) -> Command {
    let mut part = Command::new(program_of(tools));
    part.arg("run").env("PR_WATCH_TOOLS", tools);
    part
}

/// cargo by its path, never through PATH (a hook's or a LaunchAgent's PATH has none)
pub fn cargo() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cargo/bin/cargo")
}

/// The same part from that folder's own code, built first (a landing checks a worktree whose program is not built yet):
/// `cargo run ... -- run`, its words still to add
pub fn cargo_run(tools: &Path) -> Command {
    let mut part = Command::new(cargo());
    part.args(["run", "-q", "--release", "--manifest-path"]).arg(tools.join("board-window/Cargo.toml")).args(["--bin", "prw-dev", "--", "run"]);
    part
}

/// The tools folder of a program at <tools>/board-window/target/release/prw-dev (a link is followed); none when that folder
/// holds no board-window/Cargo.toml, the mark of a tools folder
pub fn tools_of(exe: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(exe).ok()?;
    let tools = real.ancestors().nth(4)?;
    tools.join("board-window/Cargo.toml").is_file().then(|| tools.to_path_buf())
}

fn plist() -> String {
    let pairs = [
        ("CFBundleName", NAME),
        ("CFBundleDisplayName", NAME),
        ("CFBundleIdentifier", ID),
        ("CFBundleExecutable", "prw-dev"),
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
    static CACHED: OnceLock<Vec<u8>> = OnceLock::new();
    if let Some(bytes) = CACHED.get() {
        return Ok(bytes.clone());
    }
    let base = image::load_from_memory(ICON).map_err(|e| e.to_string())?.to_rgba8();
    let mut family = IconFamily::new();
    for &(kind, px) in TYPES {
        let scaled = resize(&base, px, px, FilterType::Lanczos3);
        let pic = icns::Image::from_data(PixelFormat::RGBA, px, px, scaled.into_raw()).map_err(|e| e.to_string())?;
        family.add_icon_with_type(&pic, kind).map_err(|e| e.to_string())?;
    }
    let mut out = Vec::new();
    family.write(&mut out).map_err(|e| e.to_string())?;
    let _ = CACHED.set(out.clone());
    Ok(out)
}

/// Removes `<dir>/Devboard.app` in each folder when its Info.plist holds `ID`
pub fn remove_old(dirs: &[&Path]) {
    for dir in dirs {
        let old = dir.join("Devboard.app");
        if fs::read_to_string(old.join("Contents/Info.plist")).is_ok_and(|p| p.contains(ID)) {
            let _ = fs::remove_dir_all(&old);
        }
    }
}

/// Writes `<apps>/<NAME>.app`; replaces one only when it is the devboard's own
pub fn make(tools: &Path, apps: &Path) -> Result<PathBuf, String> {
    let app = apps.join(format!("{NAME}.app"));
    if app.exists() {
        let own = fs::read_to_string(app.join("Contents/Info.plist")).is_ok_and(|p| p.contains(ID));
        if !own {
            return Err(format!("{} is not the devboard's: left as it is.", app.display()));
        }
        fs::remove_dir_all(&app).map_err(|e| e.to_string())?;
    }
    let (macos, res) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    for d in [&macos, &res] {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(app.join("Contents/Info.plist"), plist()).map_err(|e| e.to_string())?;
    fs::write(res.join("devboard.icns"), icns()?).map_err(|e| e.to_string())?;
    std::os::unix::fs::symlink(program_of(tools), macos.join("prw-dev")).map_err(|e| e.to_string())?;
    Ok(app)
}

/// Stages `<NAME>.app` and an `Applications` link in `dir` for the DMG
pub fn stage(tools: &Path, dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let app = make(tools, dir)?;
    let link = dir.join("Applications");
    if link.symlink_metadata().is_ok() {
        let _ = fs::remove_file(&link);
    }
    std::os::unix::fs::symlink("/Applications", link).map_err(|e| e.to_string())?;
    Ok(app)
}

/// Makes the app in `apps` when its program is missing or a dead link, then calls `launch`
pub fn open_app(
    tools: &Path,
    apps: &Path,
    mut launch: impl FnMut(&Path) -> Result<(), String>,
) -> Result<bool, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let home_apps = Path::new(&home).join("Applications");
    remove_old(&[&home_apps, apps]);
    let app = apps.join(format!("{NAME}.app"));
    let made = fs::metadata(app.join("Contents/MacOS/prw-dev")).is_err();
    if made {
        make(tools, apps)?;
    }
    launch(&app)?;
    Ok(made)
}

fn make_dmg(tools: &Path) -> Result<(PathBuf, PathBuf), String> {
    let home = std::env::var("HOME").unwrap_or_default();
    remove_old(&[&Path::new(&home).join("Applications"), Path::new("/Applications")]);
    let app = make(tools, Path::new("/Applications"))?;
    let stage_dir = tools.join("state/devboard-dmg");
    if stage_dir.exists() {
        fs::remove_dir_all(&stage_dir).map_err(|e| e.to_string())?;
    }
    stage(tools, &stage_dir)?;
    let dmg = tools.join("state/Devboard.dmg");
    let _ = fs::remove_file(&dmg);
    let created = Command::new("hdiutil")
        .args(["create", "-quiet", "-volname", NAME, "-srcfolder"])
        .arg(&stage_dir)
        .args(["-fs", "HFS+", "-format", "UDZO", "-ov"])
        .arg(&dmg)
        .status()
        .map_err(|e| e.to_string())?;
    if !created.success() {
        return Err("hdiutil create failed.".into());
    }
    let verified = Command::new("hdiutil")
        .arg("verify")
        .arg(&dmg)
        .stdout(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !verified.success() {
        let _ = fs::remove_file(&dmg);
        return Err("hdiutil verify failed.".into());
    }
    Ok((app, dmg))
}

pub fn main(args: &[String]) -> i32 {
    let word = args.first().map(String::as_str).unwrap_or("app");
    let Some(tools) = std::env::current_exe().ok().and_then(|e| tools_of(&e)) else {
        eprintln!("prw-dev {word}: run it from the clone's target/release.");
        return 1;
    };
    let done = if word == "open" {
        let apps = Path::new("/Applications");
        open_app(&tools, apps, |app| {
            let ok = Command::new("/usr/bin/open").arg(app).status().is_ok_and(|s| s.success());
            ok.then_some(()).ok_or_else(|| format!("could not open {}.", app.display()))
        })
        .map(|made| {
            let app = apps.join(format!("{NAME}.app"));
            let verb = if made { "Installed and opened" } else { "Opened" };
            format!("{verb} {} ({}).", app.display(), tools.display())
        })
    } else {
        make_dmg(&tools).map(|(app, dmg)| format!("Installed {} and wrote {}.", app.display(), dmg.display()))
    };
    match done {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
