use eframe::egui::{Context, OpenUrl};
use prw_core::open::Target;
use prw_types::computer::Computer;
use std::path::PathBuf;

pub struct ChatAddress<'a>(pub &'a str);

impl ChatAddress<'_> {
    pub fn path(&self) -> Option<PathBuf> {
        let address = self.0.strip_prefix("file://").unwrap_or(self.0);
        if let Some(rest) = address.strip_prefix("~/") {
            return Computer::user_dir().map(|home| home.join(rest));
        }
        address.starts_with('/').then(|| PathBuf::from(address))
    }

    pub fn open(&self, ctx: &Context) {
        match self.path() {
            Some(path) => {
                let _ = Target(&path).open();
            }
            None => ctx.open_url(OpenUrl::new_tab(self.0)),
        }
    }
}
