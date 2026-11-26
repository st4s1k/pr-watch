use super::pngdpi::PngDpi;
use crate::error::IoAt;
use crate::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct Chrome;

impl Chrome {
    fn own() -> PathBuf {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        home.join(".cache")
            .join("chrome-headless-shell")
            .join("current")
    }

    fn program() -> PathBuf {
        std::env::var_os("CHROME")
            .filter(|c| !c.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(Self::own)
    }

    pub fn export() {
        use std::os::unix::fs::PermissionsExt;
        let shell = Self::own();
        if std::fs::metadata(&shell).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
            std::env::set_var("CHROME", shell);
        }
    }

    fn written(png: &Path) -> bool {
        std::fs::metadata(png).is_ok_and(|m| m.len() > 0)
    }

    pub fn shoot(html: &Path, png: &Path, width: u32, height: u32) -> Result<(), Error> {
        let _ = std::fs::remove_file(png);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let profile =
            std::env::temp_dir().join(format!("mock-chrome-{}-{nanos}", std::process::id()));
        let _ = std::fs::create_dir_all(&profile);
        let child = Command::new(Self::program())
            .args([
                "--headless=new",
                "--disable-gpu",
                "--use-mock-keychain",
                "--password-store=basic",
            ])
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
                if Self::written(png) || !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            std::thread::sleep(Duration::from_secs(1));
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = Command::new("pkill")
            .arg("-f")
            .arg(format!("user-data-dir={}", profile.display()))
            .status();
        let _ = std::fs::remove_dir_all(&profile);
        let data = std::fs::read(png).map_err(|_| Error::Failed("no screenshot written".into()))?;
        std::fs::write(png, PngDpi::with_dpi(&data, 144)).at(png.display().to_string())
    }
}
