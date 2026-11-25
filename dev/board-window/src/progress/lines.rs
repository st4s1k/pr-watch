// /progress laid out in named sections, one line per thing (the maintainer, 2026-10-07: "jumble of words, would be nice to have
// some formatting", then "yes" to specs/progress-format.txt): the header, Released, Running now, Needs your answer and Usage,
// a blank line between; a section with nothing in it is left out. A line is at most LINE columns, a title in it cut with "…".
// The words of the TypeScript reader's words.ts, needs.ts and text.ts; a column is a character.
use crate::reader::releases::Release;
use crate::reader::waiting::Need;
use jiff::tz::TimeZone;
use regex::Regex;
use std::sync::LazyLock;

pub const LINE: usize = 100;
pub const TITLE: usize = 60;

static LOWER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z]+(?-u:\b)").expect("a fixed pattern"));

/// The words of /progress laid out
pub struct Lines;

impl Lines {
    /// The columns a text takes
    pub fn width(s: &str) -> usize {
        s.chars().count()
    }

    /// A title without its closing dots
    pub fn plain(t: &str) -> String {
        t.trim_end_matches('.').to_string()
    }

    /// A text of at most `n` columns, cut with "…" when longer
    pub fn cut(s: &str, n: usize) -> String {
        if Lines::width(s) <= n {
            return s.to_string();
        }
        let head: String = s.chars().take(n.saturating_sub(1)).collect();
        format!("{}…", head.trim_end())
    }

    /// A title among other words, without its closing dots, cut to TITLE
    pub fn short(t: &str) -> String {
        Lines::cut(&Lines::plain(t), TITLE)
    }

    /// `before`, the title, `after` in `room` columns: the title cut to what the words around it leave, never under 20
    pub fn fit(before: &str, t: &str, after: &str, room: usize) -> String {
        let left = room.saturating_sub(Lines::width(before) + Lines::width(after));
        format!(
            "{before}{}{after}",
            Lines::cut(&Lines::plain(t), left.min(TITLE).max(20))
        )
    }

    /// A sentence: a first word of small letters made big, a full stop at the end unless it has one
    pub fn sentence(s: &str) -> String {
        let t = s.trim();
        if t.is_empty() {
            return String::new();
        }
        let mut out = t.to_string();
        if LOWER.is_match(t) {
            out = format!("{}{}", t[..1].to_uppercase(), &t[1..]);
        }
        if !t.ends_with(['.', '?', '!']) {
            out.push('.');
        }
        out
    }

    /// JavaScript's Math.round: halves go up
    pub fn round(n: f64) -> f64 {
        (n + 0.5).floor()
    }

    /// JavaScript's n.toFixed(1): one decimal, a tie going to the larger
    pub fn tenth(n: f64) -> String {
        if !n.is_finite() {
            return n.to_string();
        }
        let long = format!("{:.60}", n.abs());
        let (whole, frac) = long.split_once('.').unwrap_or((&long, ""));
        let first = frac.as_bytes().first().map_or(0, |d| d - b'0') as u64;
        let up = frac.as_bytes().get(1).is_some_and(|d| *d >= b'5'); // half goes up, as toFixed does
        let tenths = whole.parse::<u64>().unwrap_or(0) * 10 + first + u64::from(up);
        let sign = if n < 0.0 && tenths > 0 { "-" } else { "" };
        format!("{sign}{}.{}", tenths / 10, tenths % 10)
    }

    /// A time of day, "HH:MM", this Mac's
    pub fn hm(at: jiff::Timestamp) -> String {
        at.to_zoned(TimeZone::system())
            .strftime("%H:%M")
            .to_string()
    }

    /// Released: how many, from which to which; the last three newest first, time, version and title in columns. `from`: "today",
    /// or since --since and --all's time
    pub fn released(all: &[Release], from: &str) -> Vec<String> {
        let (Some(first), Some(last)) = (all.first(), all.last()) else {
            return vec![];
        };
        let span = if all.len() > 1 {
            format!("{} to {}", first.tag, last.tag)
        } else {
            first.tag.clone()
        };
        let newest: Vec<&Release> = all.iter().rev().take(3).collect();
        let wide = newest
            .iter()
            .map(|r| Lines::width(&r.tag))
            .max()
            .unwrap_or(0);
        let head = format!(
            "Released {from}: {} ({span}){}",
            all.len(),
            if all.len() > 3 {
                "; the last three:"
            } else {
                ":"
            }
        );
        let mut out = vec![head];
        for r in newest {
            let time = jiff::Timestamp::from_second(r.at).map_or(String::new(), Lines::hm);
            let lead = format!("  {time}  {:<wide$}  ", r.tag);
            out.push(
                format!(
                    "{lead}{}",
                    Lines::cut(
                        &r.titles.join("; "),
                        LINE.saturating_sub(Lines::width(&lead))
                    )
                )
                .trim_end()
                .to_string(),
            );
        }
        out
    }

    /// A parked item's noun by its lane
    fn parked_noun(lane: &str) -> &str {
        match lane {
            "queue" => "item",
            "bugs" => "bug",
            "testfix" => "test",
            "tools" => "tools item",
            _ => "Refactor item",
        }
    }

    /// Needs your answer, numbered: each its question and its proof, the proof on a line of its own when both do not fit. The
    /// parked items that wait on you (a cut item, and one that waits for the switch or for another item, are left out: waiting.rs); a parked item with no why points to its folder
    pub fn asked(needs: &[Need]) -> Vec<String> {
        let mut out = vec![];
        for (i, n) in needs.iter().enumerate() {
            let why = Lines::sentence(&n.why);
            let proof = if why.is_empty() {
                format!(
                    "See ~/.pr-watch-dev/queue/parked/{}/.",
                    crate::read::folder(&n.lane)
                )
            } else {
                why
            };
            let ask = format!(
                "Parked {} \"{}\":",
                Lines::parked_noun(&n.lane),
                Lines::short(&n.title)
            );
            let lead = format!("  {}. ", i + 1);
            let one = format!("{lead}{ask} {proof}");
            if Lines::width(&one) <= LINE {
                out.push(one);
            } else {
                out.push(Lines::cut(&format!("{lead}{ask}"), LINE));
                out.push(Lines::cut(
                    &format!("{}{proof}", " ".repeat(Lines::width(&lead))),
                    LINE,
                ));
            }
        }
        out
    }

    /// A heading and its lines; nothing when there are none
    pub fn section(head: &str, lines: Vec<String>) -> Vec<String> {
        if lines.is_empty() {
            return vec![];
        }
        std::iter::once(head.to_string()).chain(lines).collect()
    }

    /// The sections one under another with a blank line between, those with nothing left out
    pub fn text(parts: Vec<Vec<String>>) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for part in parts.into_iter().filter(|p| !p.is_empty()) {
            if !out.is_empty() {
                out.push(String::new());
            }
            out.extend(part);
        }
        out
    }
}
