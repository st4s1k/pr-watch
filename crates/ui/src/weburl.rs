pub struct WebUrl;

impl WebUrl {
    pub fn is_allowed(url: &str) -> bool {
        let trimmed = url.trim();
        Self::has_scheme(trimmed, "https://") || Self::has_scheme(trimmed, "http://")
    }

    pub fn open(ctx: &egui::Context, url: &str) -> bool {
        let trimmed = url.trim();
        if !Self::is_allowed(trimmed) {
            return false;
        }
        ctx.open_url(egui::OpenUrl::new_tab(trimmed));
        true
    }

    fn has_scheme(url: &str, scheme: &str) -> bool {
        url.get(..scheme.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
            && url.len() > scheme.len()
    }
}
