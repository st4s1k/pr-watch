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
            .map_or_else(Self::own, PathBuf::from)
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
        if let Err(err) = std::fs::remove_file(png) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("chrome: could not remove {}: {err}", png.display());
            }
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let profile =
            std::env::temp_dir().join(format!("mock-chrome-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&profile).at(profile.display().to_string())?;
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
            if let Err(err) = child.kill() {
                if err.kind() != std::io::ErrorKind::InvalidInput {
                    eprintln!("chrome: could not kill browser: {err}");
                }
            }
            if let Err(err) = child.wait() {
                eprintln!("chrome: could not wait for browser: {err}");
            }
        }
        if let Err(err) = Command::new("pkill")
            .arg("-f")
            .arg(format!("user-data-dir={}", profile.display()))
            .status()
        {
            eprintln!("chrome: pkill failed: {err}");
        }
        if let Err(err) = std::fs::remove_dir_all(&profile) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("chrome: could not remove {}: {err}", profile.display());
            }
        }
        let data = std::fs::read(png).map_err(|_| Error::Failed("no screenshot written".into()))?;
        std::fs::write(png, PngDpi::with_dpi(&data, 144)).at(png.display().to_string())
    }
}
