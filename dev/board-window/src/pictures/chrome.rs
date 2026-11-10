// side-by-side's headless Chrome (pictures/chrome.mjs's twin): `shoot(html, png, width, height)` writes the page as a PNG at 2x
// and 144 dpi, so Preview shows it at real size. Chrome for Testing's headless shell ($CHROME, else
// ~/.cache/chrome-headless-shell/current: no updater). Its own profile, mock keychain, basic password store; killed as soon as
// the PNG is written (it does not always exit by itself). No window: nothing shows on the screen.
use super::pngdpi;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn program() -> PathBuf {
    std::env::var_os("CHROME").filter(|c| !c.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join(".cache").join("chrome-headless-shell").join("current")
    })
}

fn written(png: &Path) -> bool {
    std::fs::metadata(png).is_ok_and(|m| m.len() > 0)
}

/// Shoots file `html` at `width` x `height` CSS px into `png`; an error when Chrome wrote nothing
pub fn shoot(html: &Path, png: &Path, width: u32, height: u32) -> Result<(), String> {
    let _ = std::fs::remove_file(png);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let profile = std::env::temp_dir().join(format!("mock-chrome-{}-{nanos}", std::process::id()));
    let _ = std::fs::create_dir_all(&profile);
    let child = Command::new(program())
        .args(["--headless=new", "--disable-gpu", "--use-mock-keychain", "--password-store=basic"])
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(["--hide-scrollbars", "--force-device-scale-factor=2"])
        .arg(format!("--window-size={width},{height}"))
        .arg(format!("--screenshot={}", png.display()))
        .arg(format!("file://{}", html.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        for _ in 0..60 {
            // shot, or Chrome stopped with nothing written
            if written(png) || !matches!(child.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        std::thread::sleep(Duration::from_secs(1));
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = Command::new("pkill").arg("-f").arg(format!("user-data-dir={}", profile.display())).status();
    let _ = std::fs::remove_dir_all(&profile);
    let data = std::fs::read(png).map_err(|_| "no screenshot written".to_string())?;
    std::fs::write(png, pngdpi::with_dpi(&data, 144)).map_err(|e| format!("{}: {e}", png.display()))
}
