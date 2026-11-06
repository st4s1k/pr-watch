//! What each switch did in the act step, one line per PR it moved: told from the lines the step wrote in the actions
//! log. A new switch is a new row of `SWITCHES`.

/// The words, and whether they need a look (amber).
pub type Said = (String, bool);

/// The logs of the act step, one per switch, in the order of `SWITCHES`.
pub type Logs = [Vec<String>; 4];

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
        said: |lines, _| each(lines, rebase),
    },
    Switch {
        name: "Reviews",
        nothing: "nothing new",
        said: reviews,
    },
    Switch {
        name: "Auto-merge",
        nothing: "nothing new",
        said: |lines, _| each(lines, merge),
    },
    Switch {
        name: "Auto-push",
        nothing: "nothing new",
        said: |lines, _| each(lines, push),
    },
];

/// "orders#12: rebased" as ("orders #12", "rebased"); a line that is no PR's gives nothing.
fn split(line: &str) -> Option<(String, &str)> {
    let (key, said) = line.split_once(": ")?;
    let (repo, number) = key.split_once('#')?;
    (!repo.contains(' ') && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .then(|| (format!("{repo} #{number}"), said))
}

fn each(lines: &[String], rule: fn(&str, &str) -> Option<Said>) -> Vec<Said> {
    lines
        .iter()
        .filter_map(|line| split(line))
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
        .filter_map(|line| split(line))
        .filter(|(_, said)| said.starts_with("the review session ") && said.ends_with(" started"))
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

/// One line per switch and PR: "Auto-rebase: orders #12 pushed", amber for one that needs a look; a switch that did
/// nothing says so. `queued`: the reviews waiting in line.
pub fn lines(logs: &Logs, queued: usize) -> Vec<Said> {
    let mut found = Vec::new();
    for (switch, log) in SWITCHES.iter().zip(logs) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn logs(rebase: &[&str], reviews: &[&str], merge: &[&str], push: &[&str]) -> Logs {
        let own = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect();
        [own(rebase), own(reviews), own(merge), own(push)]
    }

    #[test]
    fn a_switch_that_did_nothing_says_so() {
        let said: Vec<String> = lines(&logs(&[], &[], &[], &[]), 0)
            .into_iter()
            .map(|(text, _)| text)
            .collect();
        assert_eq!(
            said,
            [
                "Auto-rebase: nothing to move",
                "Reviews: nothing new",
                "Auto-merge: nothing new",
                "Auto-push: nothing new"
            ]
        );
    }

    #[test]
    fn each_switch_tells_what_it_pushed_started_merged_or_waits_for() {
        let said = lines(
            &logs(
                &[
                    "orders#1: rebased",
                    "orders#2: rebase lease lost",
                    "orders#9: no comment after the push: x",
                ],
                &["api#3: the review session s1 started"],
                &[
                    "orders#4: merged #4 · squash",
                    "orders#5: not merged: blocked",
                ],
                &["orders#6: pushed", "orders#7: lease_lost"],
            ),
            2,
        );
        let at = |text: &str| {
            said.iter()
                .find(|(line, _)| line == text)
                .map(|(_, amber)| *amber)
        };
        assert_eq!(at("Auto-rebase: orders #1 pushed"), Some(false));
        assert_eq!(
            at("Auto-rebase: orders #2 skipped: rebase lease lost"),
            Some(true)
        );
        assert_eq!(at("Reviews: api #3 started · 2 in line"), Some(false));
        assert_eq!(at("Auto-merge: orders #4 merged · squash"), Some(false));
        assert_eq!(at("Auto-merge: orders #5 not merged: blocked"), Some(true));
        assert_eq!(at("Auto-push: orders #6 pushed"), Some(false));
        assert_eq!(
            at("Auto-push: orders #7 waits: the branch moved"),
            Some(true)
        );
        assert!(said.iter().all(|(text, _)| !text.contains("orders #9")));
    }
}
