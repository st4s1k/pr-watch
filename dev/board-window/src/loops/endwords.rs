// What a session's result line says (plan.rs and the lanes read them): plan wrong, cannot check here, a crate cycle, already built,
// the review's finds and the fix's count.
use crate::session::End;
use regex::Regex;
use std::sync::LazyLock;

/// A session's result line
pub struct EndWords<'a>(pub &'a str);

impl EndWords<'_> {
    /// What follows `pattern`'s words in the line, trimmed; "" when it has none
    fn after(&self, pattern: &Regex) -> String {
        pattern
            .captures(self.0)
            .map_or(String::new(), |found| found[1].trim().to_string())
    }

    /// The why of a build that ends "plan wrong: <why>", "" when it does not
    pub fn wrong_plan(&self) -> String {
        static PLAN_WRONG: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)plan wrong:(.*)$").expect("a fixed pattern"));
        self.after(&PLAN_WRONG)
    }

    /// A build's end that says it cannot check the item here (the engine it needs is not on the runner): its why, "" when not
    pub fn cannot_check(&self) -> String {
        static CANNOT_CHECK: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)cannot check here:(.*)$").expect("a fixed pattern"));
        self.after(&CANNOT_CHECK)
    }

    /// A refactor build that ends "crate cycle <a> -> <b>": its park's why, "" when not. It starts with the line "who must answer:
    /// <who>" when the end has one, then the cycle (no title: the row has it)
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

    /// A build or plan that ends "already fixed/built at base": the item is in its base. No failure while its ship runs; else parked
    pub fn already_built(&self) -> bool {
        static ALREADY: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)already (?:fixed|built|done) at base").expect("a fixed pattern")
        });
        ALREADY.is_match(self.0)
    }

    /// A tests build that ends "no flake: <proof>": its proof, "" when it does not. Nothing to fix: the item goes to Later, no park
    pub fn no_flake(&self) -> String {
        static NO_FLAKE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)no flake:(.*)$").expect("a fixed pattern"));
        self.after(&NO_FLAKE)
    }

    /// A session that failed: not cut off, and its answer no READY, WAITING, "cannot check here", "crate cycle", "no flake" or "already built at base" (no
    /// Opus retry for those: it would repeat the same checks, 2026-10-23)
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

    /// The count of finds in a review's answer, `READY <N> finds`; none when it says no such thing
    pub fn finds(&self) -> Option<usize> {
        static FINDS: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^READY (\d+) finds?\b").expect("a fixed pattern"));
        FINDS
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }

    /// How many finds the fix says it fixed, `fixed <M>` (`fixed <M> of <N>`); none when it does not say
    pub(super) fn fixed(&self) -> Option<usize> {
        static FIXED: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"fixed (\d+)").expect("a fixed pattern"));
        FIXED
            .captures(self.0)
            .and_then(|found| found[1].parse().ok())
    }
}
