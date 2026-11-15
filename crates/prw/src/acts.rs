//! What each switch did in the act step, one line per PR it moved: told from the lines the step wrote in the actions
//! log. A new switch is a new row of `SWITCHES`, and its rule is a function of `Switch`.
use prw_core::prkey::PrKey;
use prw_pr::check::Said;

/// The logs of the act step, one per switch, in the order of `SWITCHES`.
pub struct Acts(pub [Vec<String>; 4]);

impl Acts {
    /// One line per switch and PR: "Auto-rebase: orders #12 pushed", amber for one that needs a look; a switch that did
    /// nothing says so. `queued`: the reviews waiting in line.
    pub fn lines(&self, queued: usize) -> Vec<Said> {
        let mut found = Vec::new();
        for (switch, log) in SWITCHES.iter().zip(&self.0) {
            let said = (switch.said)(log, queued);
            if said.is_empty() {
                found.push((format!("{}: {}", switch.name, switch.nothing), false));
            }
            found.extend(
                said.into_iter()
                    .map(|(text, amber)| (format!("{}: {text}", switch.name), amber)),
            );
        }
        found
    }
}

/// One row of `SWITCHES`: a switch, what it says when it did nothing, and how its log is told.
struct Switch {
    name: &'static str,
    /// What it says when it did nothing.
    nothing: &'static str,
    said: fn(&[String], usize) -> Vec<Said>,
}

const SWITCHES: [Switch; 4] = [
    Switch {
        name: "Auto-rebase",
        nothing: "nothing to move",
        said: |lines, _| Switch::each(lines, Switch::rebase),
    },
    Switch {
        name: "Reviews",
        nothing: "nothing new",
        said: Switch::reviews,
    },
    Switch {
        name: "Auto-merge",
        nothing: "nothing new",
        said: |lines, _| Switch::each(lines, Switch::merge),
    },
    Switch {
        name: "Auto-push",
        nothing: "nothing new",
        said: |lines, _| Switch::each(lines, Switch::push),
    },
];

impl Switch {
    /// "orders#12: rebased" as ("orders #12", "rebased"); a line that is no PR's gives nothing.
    fn split(line: &str) -> Option<(String, &str)> {
        let (key, said) = line.split_once(": ")?;
        let pr = key.parse::<PrKey>().ok()?;
        (!pr.repo().contains(' ')).then(|| (pr.shown(), said))
    }

    fn each(lines: &[String], rule: fn(&str, &str) -> Option<Said>) -> Vec<Said> {
        lines
            .iter()
            .filter_map(|line| Self::split(line))
            .filter_map(|(named, said)| rule(&named, said))
            .collect()
    }

    fn rebase(named: &str, said: &str) -> Option<Said> {
        if said == "rebased" || said == "solved" {
            Some((format!("{named} pushed"), false))
        } else if said.contains("lease lost")
            || said.starts_with("push failed")
            || said.starts_with("the rebase stopped")
            || said.starts_with("conflict: your call")
        {
            Some((format!("{named} skipped: {said}"), true))
        } else {
            None
        }
    }

    fn merge(named: &str, said: &str) -> Option<Said> {
        if let Some(how) = said.strip_prefix("merged #") {
            let how = how.split_once(" · ").map_or("", |(_, how)| how);
            Some((format!("{named} merged · {how}"), false))
        } else if said.starts_with("not merged") || said.starts_with("waits for") {
            Some((format!("{named} {said}"), true))
        } else {
            None
        }
    }

    fn push(named: &str, said: &str) -> Option<Said> {
        match said {
            "pushed" => Some((format!("{named} pushed"), false)),
            "lease_lost" => Some((format!("{named} waits: the branch moved"), true)),
            _ if said.starts_with("push failed") => Some((format!("{named} waits: {said}"), true)),
            _ => None,
        }
    }

    /// "orders #12, api #3 started · 2 in line".
    fn reviews(lines: &[String], queued: usize) -> Vec<Said> {
        let started: Vec<String> = lines
            .iter()
            .filter_map(|line| Self::split(line))
            .filter(|(_, said)| {
                said.starts_with("the review session ") && said.ends_with(" started")
            })
            .map(|(named, _)| named)
            .collect();
        let first = (!started.is_empty()).then(|| format!("{} started", started.join(", ")));
        let line = [first, (queued > 0).then(|| format!("{queued} in line"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ");
        if line.is_empty() {
            Vec::new()
        } else {
            vec![(line, false)]
        }
    }
}

#[cfg(test)]
#[path = "tests/acts.rs"]
mod tests;
