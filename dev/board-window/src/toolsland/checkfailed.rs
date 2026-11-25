/// Why the check did not pass; `clash`: a clash with main, which no fix session mends
#[derive(Clone, Debug, PartialEq)]
pub struct CheckFailed {
    pub why: String,
    pub clash: bool,
}

impl CheckFailed {
    pub fn because(why: String) -> Result<(), CheckFailed> {
        Err(CheckFailed { why, clash: false })
    }

    /// The board's word for what failed, from the check's why ("the check failed (tests types)"): "tests, type check"
    pub fn what(why: &str) -> String {
        let all = why.trim_end();
        let named = if all.ends_with(')') {
            &all[why.rfind('(').map_or(0, |at| at + 1)..all.len() - 1]
        } else {
            ""
        };
        let words: Vec<&str> = named
            .split_whitespace()
            .map(|part| if part == "types" { "type check" } else { part })
            .collect();
        if words.is_empty() {
            "check".to_string()
        } else {
            words.join(", ")
        }
    }

    /// Every "FAILED: <checks>" of the check's output joined (the check runs twice)
    pub fn checks(log: &str) -> String {
        let named: Vec<&str> = log
            .lines()
            .filter_map(|line| line.strip_prefix("FAILED:"))
            .map(str::trim)
            .collect();
        named.join(" ")
    }
}
