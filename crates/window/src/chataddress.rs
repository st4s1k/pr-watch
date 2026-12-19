use eframe::egui::{Context, OpenUrl};
use prw_core::open::Target;
use prw_types::computer::Computer;
use std::path::{Path, PathBuf};

const PLAIN_TYPES: [&str; 15] = [
    "md", "txt", "log", "json", "yaml", "yml", "toml", "csv", "png", "jpg", "jpeg", "gif", "webp",
    "svg", "pdf",
];
const BUNDLE_TYPES: [&str; 12] = [
    "app",
    "bundle",
    "framework",
    "pkg",
    "workflow",
    "plugin",
    "prefpane",
    "appex",
    "kext",
    "xpc",
    "saver",
    "action",
];

pub struct ChatAddress<'a>(pub &'a str);

impl ChatAddress<'_> {
    pub fn path(&self) -> Option<PathBuf> {
        let address = self.0.strip_prefix("file://").unwrap_or(self.0);
        if let Some(rest) = address.strip_prefix("~/") {
            return Computer::user_dir().map(|home| home.join(rest));
        }
        address.starts_with('/').then(|| PathBuf::from(address))
    }

    pub fn opens(&self) -> bool {
        self.path()
            .and_then(|path| path.canonicalize().ok())
            .is_some_and(|real| Self::plain(&real))
    }

    pub fn open(&self, ctx: &Context) {
        match self.path() {
            Some(path) if self.opens() => {
                let _ = Target(&path).open();
            }
            Some(path) => {
                let _ = Target(&path).reveal();
            }
            None => ctx.open_url(OpenUrl::new_tab(self.0)),
        }
    }

    fn plain(real: &Path) -> bool {
        let kind = real
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase());
        let kind = kind.as_deref().unwrap_or("");
        if real.is_dir() {
            return !BUNDLE_TYPES.contains(&kind);
        }
        real.is_file() && PLAIN_TYPES.contains(&kind) && !Self::executable(real)
    }

    #[cfg(unix)]
    fn executable(real: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        real.metadata()
            .map_or(true, |meta| meta.permissions().mode() & 0o111 != 0)
    }

    #[cfg(not(unix))]
    fn executable(_real: &Path) -> bool {
        false
    }
}
