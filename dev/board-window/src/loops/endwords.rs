use crate::session::End;
use regex::Regex;
use std::sync::LazyLock;

pub struct EndWords<'a>(pub &'a str);

impl EndWords<'_> {
    fn after(&self, pattern: &Regex) -> String {
        pattern
            .captures(self.0)
            .map_or(String::new(), |found| found[1].trim().to_string())
    }

    pub fn wrong_plan(&self) -> String {
        static PLAN_WRONG: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)plan wrong:(.*)$").expect("a fixed pattern"));
        self.after(&PLAN_WRONG)
    }

    pub fn cannot_check(&self) -> String {
        static CANNOT_CHECK: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)cannot check here:(.*)$").expect("a fixed pattern"));
        self.after(&CANNOT_CHECK)
    }

    pub fn crate_cycle(&self) -> String {
        static CYCLE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)(crate cycle [^·]*?)\s*(?:·\s*(who must answer:.*))?$")
                .expect("a fixed pattern")
        });
        CYCLE
            .captures(self.0)
            .map_or(String::new(), |c| match c.get(2) {
                Some(who) => format!("{}; {}", who.as_str().trim(), c[1].trim()),
                None => c[1].trim().to_string(),
            })
    }

    pub fn already_built(&self) -> bool {
        static ALREADY: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)already (?:fixed|built|done) at base").expect("a fixed pattern")
        });
        ALREADY.is_match(self.0)
    }

    pub fn no_flake(&self) -> String {
        static NO_FLAKE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)no flake:(.*)$").expect("a fixed pattern"));
        self.after(&NO_FLAKE)
    }

    pub fn failed(end: &End) -> bool {
        let words = EndWords(&end.result);
        let cut = end.stopped || end.limited || end.offline || end.login || end.credit;
        let answered = end.result.starts_with("READY ") || end.result.starts_with("WAITING ");
        !cut && !answered
            && words.cannot_check().is_empty()
            && words.crate_cycle().is_empty()
            && !words.already_built()
            && words.no_flake().is_empty()
    }

    pub fn finds(&self) -> Option<usize> {
        static FINDS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^READY (\d+) finds?\b").expect("a fixed pattern"));
        FINDS
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }

    pub(super) fn fixed(&self) -> Option<usize> {
        static FIXED: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"fixed (\d+)").expect("a fixed pattern"));
        FIXED
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }
}
