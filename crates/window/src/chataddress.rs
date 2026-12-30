use eframe::egui::Context;
use prw_core::open::Target;
use prw_core::OpenError;
use prw_types::computer::Computer;
use prw_types::hostpath::HostPath;
use prw_types::System;
use prw_ui::weburl::WebUrl;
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
        Self::path_for(System::current(), self.0)
    }

    pub fn path_for(system: System, raw: &str) -> Option<PathBuf> {
        let decoded;
        let address = match HostPath::from_local_file_uri(system, raw) {
            Some(rest) => {
                decoded = Self::percent_decode(&rest);
                decoded.as_str()
            }
            None => raw,
        };
        let address = Self::strip_line(address);
        if HostPath::is_network_share_text(address) {
            return None;
        }
        if let Some(rest) = HostPath::strip_home(system, address) {
            return Computer::user_dir().map(|home| home.join(rest));
        }
        if !HostPath::is_whole(system, address) {
            return None;
        }
        let path = PathBuf::from(address);
        (!HostPath::is_network_share_path(&path)).then_some(path)
    }

    fn strip_line(address: &str) -> &str {
        let Some((head, tail)) = address.rsplit_once(':') else {
            return address;
        };
        if tail.is_empty() || !tail.bytes().all(|byte| byte.is_ascii_digit()) {
            return address;
        }
        if let Some((before, line)) = head.rsplit_once(':') {
            if !line.is_empty()
                && line.bytes().all(|byte| byte.is_ascii_digit())
                && !before.is_empty()
            {
                return before;
            }
        }
        if head.is_empty() {
            address
        } else {
            head
        }
    }

    fn percent_decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'%' && at + 2 < bytes.len() {
                if let (Some(high), Some(low)) =
                    (Self::hex(bytes[at + 1]), Self::hex(bytes[at + 2]))
                {
                    out.push((high << 4) | low);
                    at += 3;
                    continue;
                }
            }
            out.push(bytes[at]);
            at += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }

    pub fn opens(&self) -> bool {
        self.path().is_some_and(|path| Self::opens_at(&path))
    }

    pub fn click(&self, ctx: &Context) -> Option<PathBuf> {
        let path = self.path();
        if path.is_none() {
            WebUrl::open(ctx, self.0);
        }
        path
    }

    pub fn open_file(path: &Path) -> Result<(), OpenError> {
        if HostPath::is_network_share_path(path) {
            return Err(OpenError::OpenerFailed(path.to_path_buf()));
        }
        if Self::opens_at(path) {
            Target(path).open()
        } else {
            Target(path).reveal()
        }
    }

    fn opens_at(path: &Path) -> bool {
        !HostPath::is_network_share_path(path)
            && HostPath::canonical(path).is_ok_and(|real| Self::plain(&real))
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
