// What queue.log says of builds, pushes and releases (part 3 of the item): what they usually take, in minutes, and the
// item built and not pushed yet. Twin of the log-only functions in devboard/hooks/reader/shipping.ts.
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

/// A line's stamp ("2026-10-07 14:41 ...") in seconds, none for a line without one
fn stamp(line: &str) -> Option<i64> {
    let head = line.get(..16)?.replace(' ', "T");
    let at: DateTime = head.parse().ok()?;
    Some(at.to_zoned(TimeZone::UTC).ok()?.timestamp().as_second())
}

/// The middle one, or the mean of the middle two
pub(crate) fn median(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let mid = s.len() / 2;
    if s.len() % 2 == 1 {
        s[mid]
    } else {
        (s[mid - 1] + s[mid]) / 2.0
    }
}

/// The middle of the last 10 of `xs`, rounded to whole minutes
fn middle_of_last_ten(xs: &[f64]) -> f64 {
    median(&xs[xs.len().saturating_sub(10)..]).round_ties_even()
}

/// The middle length of the last 10 builds, in minutes: each start to its build session's READY
pub fn build_minutes(log: &[String]) -> Option<f64> {
    let mut took = Vec::new();
    let mut began = None;
    for l in log {
        let at = stamp(l);
        if l.contains(" start: ") && at.is_some() {
            began = at;
        } else if l.contains("build session: ") && at.is_some() && began.is_some() {
            if l.contains("build session: READY") {
                took.push((at.unwrap() - began.unwrap()) as f64 / 60.0);
            }
            began = None;
        }
    }
    (!took.is_empty()).then(|| middle_of_last_ten(&took))
}

/// The length of the word (letters, digits, _) at the start of `s`
fn word_len(s: &str) -> usize {
    s.chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .map(char::len_utf8)
        .sum()
}

/// Whether the line says an item's check or changed-file tests passed
fn passed(l: &str) -> bool {
    l.match_indices("  ").any(|(i, _)| {
        let r = &l[i + 2..];
        let w = word_len(r);
        let after = &r[w..];
        (r.starts_with("suite ") && word_len(&r[6..]) > 0 && {
            r[6 + word_len(&r[6..])..].starts_with(": ALL CHECKS PASSED")
        }) || (r.starts_with("quick checks ") && word_len(&r[13..]) > 0)
            || r.starts_with("flaky: ")
            || (w == 7 && (after.starts_with(" parses") || after.starts_with(" passes its changed files' tests")))
    })
}

/// The commit the line says was pushed to main: "  pushed <sha> to main" (not the queue); none for any other line
pub(crate) fn pushed_sha(l: &str) -> Option<&str> {
    l.match_indices("  pushed ").find_map(|(i, m)| {
        let r = &l[i + m.len()..];
        let w = word_len(r);
        (!r.starts_with("the queue") && w > 0 && r[w..].starts_with(" to main")).then(|| &r[..w])
    })
}

/// Whether the line says a commit was pushed to main
fn pushed(l: &str) -> bool {
    pushed_sha(l).is_some()
}

/// The lane tag of a log line ("[bugs]" in "2026-11-06 12:03 [bugs]  ..."), "" when it has none
fn lane_tag(l: &str) -> &str {
    l.get(17..).and_then(|r| r.split_whitespace().next()).filter(|w| w.starts_with('[')).unwrap_or("")
}

/// Each Release's length in minutes: a push to its "released v", or to a "main moved" recut, which ends one cut and starts
/// the next. Each lane's cuts are kept apart
fn release_times(log: &[String]) -> Vec<f64> {
    let mut cut_from: Vec<(&str, i64)> = vec![];
    let mut took = vec![];
    for l in log {
        let Some(at) = stamp(l) else { continue };
        let tag = lane_tag(l);
        let ends = l.contains("  released v") || l.contains("  main moved during the cut");
        if pushed(l) {
            cut_from.retain(|(t, _)| *t != tag);
            cut_from.push((tag, at));
        } else if ends {
            if let Some(i) = cut_from.iter().position(|(t, _)| *t == tag) {
                took.push((at - cut_from[i].1) as f64 / 60.0);
                if l.contains("main moved") {
                    cut_from[i].1 = at;
                } else {
                    cut_from.remove(i);
                }
            }
        }
    }
    took
}

/// The middle length, in minutes, of the last 10 pushes (check passed, to pushed) and releases (pushed to released). A lane
/// with no Release of its own takes the Releases of every lane in `all` (the whole log)
pub fn medians(log: &[String], all: &[String]) -> (f64, f64) {
    let (mut push, mut passed_at) = (Vec::new(), None);
    for l in log {
        let Some(at) = stamp(l) else { continue };
        if passed(l) {
            passed_at = Some(at);
        } else if pushed(l) {
            if let Some(p) = passed_at.take() {
                push.push((at - p) as f64 / 60.0);
            }
        }
    }
    let mut release = release_times(log);
    if release.is_empty() {
        release = release_times(all);
    }
    let middle = |xs: &[f64], least: f64| {
        if xs.is_empty() {
            least
        } else {
            least.max(middle_of_last_ten(xs))
        }
    };
    (middle(&push, 1.0), middle(&release, 3.0))
}

/// The text after the first `sep`, "" when it is not there
fn after<'a>(s: &'a str, sep: &str) -> &'a str {
    s.split_once(sep).map_or("", |(_, r)| r)
}

/// The item built and not pushed yet (its READY after the last push), while nothing builds
pub fn built_waiting(lines: &[String], building_now: bool, tested: &str) -> Option<String> {
    let last_push = lines.iter().rposition(|l| l.contains("pushed "));
    let from = last_push.map_or(0, |i| i + 1);
    let ready = lines[from..].iter().rev().find(|l| {
        l.contains("build session: READY")
            && after(l, "READY ").chars().take(7).collect::<String>() != tested
    })?;
    if building_now {
        return None;
    }
    let title = after(after(ready, "READY "), " ");
    Some(title.split(" · ").next().unwrap_or("").to_string())
}
