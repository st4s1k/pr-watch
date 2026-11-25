// `prw-dev app`: installs PR Watch (Devboard).app in /Applications and writes state/Devboard.dmg.
// `prw-dev open`: installs the app when it is missing or its link is dead, then opens it.
// The app's program is a link to this clone's release build, so it always runs the latest build and knows its clone.
use crate::cmds::devhome::DevHome;
use crate::program::Program;
use crate::Error;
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

/// The PR Watch (Devboard) app: made, staged for the DMG, installed and opened
pub struct Bundle;

impl Bundle {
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
        let body: String = pairs
            .iter()
            .map(|(k, v)| format!("<key>{k}</key><string>{v}</string>\n"))
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n{body}<key>NSHighResolutionCapable</key><true/>\n</dict>\n</plist>\n"
        )
    }

    fn icns() -> Result<Vec<u8>, Error> {
        static CACHED: OnceLock<Vec<u8>> = OnceLock::new();
        if let Some(bytes) = CACHED.get() {
            return Ok(bytes.clone());
        }
        let base = image::load_from_memory(ICON)
            .map_err(|e| Error::Failed(e.to_string()))?
            .to_rgba8();
        let mut family = IconFamily::new();
        for &(kind, px) in TYPES {
            let scaled = resize(&base, px, px, FilterType::Lanczos3);
            let pic = icns::Image::from_data(PixelFormat::RGBA, px, px, scaled.into_raw())?;
            family.add_icon_with_type(&pic, kind)?;
        }
        let mut out = Vec::new();
        family.write(&mut out)?;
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
    pub fn make(tools: &Path, apps: &Path) -> Result<PathBuf, Error> {
        let app = apps.join(format!("{NAME}.app"));
        if app.exists() {
            let own =
                fs::read_to_string(app.join("Contents/Info.plist")).is_ok_and(|p| p.contains(ID));
            if !own {
                return Err(Error::Refused(format!(
                    "{} is not the devboard's: left as it is.",
                    app.display()
                )));
            }
            fs::remove_dir_all(&app)?;
        }
        let (macos, res) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
        for d in [&macos, &res] {
            fs::create_dir_all(d)?;
        }
        fs::write(app.join("Contents/Info.plist"), Self::plist())?;
        fs::write(res.join("devboard.icns"), Self::icns()?)?;
        std::os::unix::fs::symlink(Program::of(tools), macos.join("prw-dev"))?;
        Ok(app)
    }

    /// Stages `<NAME>.app` and an `Applications` link in `dir` for the DMG
    pub fn stage(tools: &Path, dir: &Path) -> Result<PathBuf, Error> {
        fs::create_dir_all(dir)?;
        let app = Self::make(tools, dir)?;
        let link = dir.join("Applications");
        if link.symlink_metadata().is_ok() {
            let _ = fs::remove_file(&link);
        }
        std::os::unix::fs::symlink("/Applications", link)?;
        Ok(app)
    }

    /// Makes the app in `apps` when its program is missing or a dead link, then calls `launch`
    pub fn open_app(
        tools: &Path,
        apps: &Path,
        mut launch: impl FnMut(&Path) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let home = std::env::var("HOME").unwrap_or_default();
        let home_apps = Path::new(&home).join("Applications");
        Self::remove_old(&[&home_apps, apps]);
        let app = apps.join(format!("{NAME}.app"));
        let made = fs::metadata(app.join("Contents/MacOS/prw-dev")).is_err();
        if made {
            Self::make(tools, apps)?;
        }
        launch(&app)?;
        Ok(made)
    }

    fn make_dmg(tools: &Path) -> Result<(PathBuf, PathBuf), Error> {
        let home = std::env::var("HOME").unwrap_or_default();
        Self::remove_old(&[
            &Path::new(&home).join("Applications"),
            Path::new("/Applications"),
        ]);
        let app = Self::make(tools, Path::new("/Applications"))?;
        let stage_dir = DevHome::of(&tools).join("state/devboard-dmg");
        if stage_dir.exists() {
            fs::remove_dir_all(&stage_dir)?;
        }
        Self::stage(tools, &stage_dir)?;
        let dmg = DevHome::of(&tools).join("state/Devboard.dmg");
        let _ = fs::remove_file(&dmg);
        let created = Command::new("hdiutil")
            .args(["create", "-quiet", "-volname", NAME, "-srcfolder"])
            .arg(&stage_dir)
            .args(["-fs", "HFS+", "-format", "UDZO", "-ov"])
            .arg(&dmg)
            .status()?;
        if !created.success() {
            return Err(Error::Failed("hdiutil create failed.".into()));
        }
        let verified = Command::new("hdiutil")
            .arg("verify")
            .arg(&dmg)
            .stdout(Stdio::null())
            .status()?;
        if !verified.success() {
            let _ = fs::remove_file(&dmg);
            return Err(Error::Failed("hdiutil verify failed.".into()));
        }
        Ok((app, dmg))
    }

    /// Installs the app when it is missing, then opens it; says what it did
    pub fn open(tools: &Path) -> Result<String, Error> {
        let apps = Path::new("/Applications");
        let made = Self::open_app(tools, apps, |app| {
            let ok = Command::new("/usr/bin/open")
                .arg(app)
                .status()
                .is_ok_and(|s| s.success());
            ok.then_some(())
                .ok_or_else(|| Error::Failed(format!("could not open {}.", app.display())))
        })?;
        let app = apps.join(format!("{NAME}.app"));
        let verb = if made {
            "Installed and opened"
        } else {
            "Opened"
        };
        Ok(format!("{verb} {} ({}).", app.display(), tools.display()))
    }

    pub fn main(args: &[String]) -> i32 {
        let word = args.first().map(String::as_str).unwrap_or("app");
        let Some(tools) = std::env::current_exe()
            .ok()
            .and_then(|e| Program::tools_of(&e))
        else {
            eprintln!("prw-dev {word}: run it from the clone's target/release.");
            return 1;
        };
        let done = if word == "open" {
            Self::open(&tools)
        } else {
            Self::make_dmg(&tools).map(|(app, dmg)| {
                format!("Installed {} and wrote {}.", app.display(), dmg.display())
            })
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
}
