use lazy_regex::regex;
use regex::Regex;

pub struct EndWords<'a>(pub &'a str);

impl EndWords<'_> {
    fn after(&self, pattern: &Regex) -> String {
        pattern
            .captures(self.0)
            .map_or(String::new(), |found| found[1].trim().to_string())
    }

    pub fn wrong_plan(&self) -> String {
        self.after(regex!(r"(?i)plan wrong:(.*)$"))
    }

    pub fn cannot_check(&self) -> String {
        self.after(regex!(r"(?i)cannot check here:(.*)$"))
    }

    pub fn crate_cycle(&self) -> String {
        regex!(r"(?i)(crate cycle [^·]*?)\s*(?:·\s*(who must answer:.*))?$")
            .captures(self.0)
            .map_or(String::new(), |c| match c.get(2) {
                Some(who) => format!("{}; {}", who.as_str().trim(), c[1].trim()),
                None => c[1].trim().to_string(),
            })
    }

    pub fn already_built(&self) -> bool {
        regex!(r"(?i)already (?:fixed|built|done) at base").is_match(self.0)
    }

    pub fn no_flake(&self) -> String {
        self.after(regex!(r"(?i)no flake:(.*)$"))
    }

    pub fn finds(&self) -> Option<usize> {
        regex!(r"^READY (\d+) finds?\b")
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }

    pub(super) fn fixed(&self) -> Option<usize> {
        regex!(r"fixed (\d+)")
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }
}
