//! The review's best fix: each finding's "fix" is checked to close the problem. A fix that only narrows it is never
//! offered as the fix, and a fallback ("name it in the CHANGELOG", "out of scope") goes only beside the full fix, saying
//! what it leaves open. The findings file's words are in the pr-review skill; `self-end` checks them here.
use crate::findings::Found;

const NARROWS: &str = "a fix that only narrows the problem is not the fix: write the one that closes it in \"fix\" (a smaller one may go in \"fallback\", with what it leaves open in \"stays\")";
const NO_STAYS: &str = "a \"fallback\" needs \"stays\": what it leaves open";
const ALONE: &str = "a \"fallback\" goes only beside the full fix: write that in \"fix\"";

/// Why a finding of the findings file breaks the rule, or none when it keeps it.
pub fn problem(one: &Found) -> Option<&'static str> {
    let (fallback, fix) = (!one.fallback.trim().is_empty(), !one.fix.trim().is_empty());
    if one.closes == Some(false) {
        Some(NARROWS)
    } else if fallback && !fix {
        Some(ALONE)
    } else if fallback && one.stays.trim().is_empty() {
        Some(NO_STAYS)
    } else {
        None
    }
}
