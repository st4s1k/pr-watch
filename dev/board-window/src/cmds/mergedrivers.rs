// Two git merge drivers the runners' replays and parks pick with (`drivers` in ship/world.rs, runner/changelog.attributes),
// each run as `prw-dev run <name> %O %A %B`, the result written to %A.
use crate::error::{Error, IoAt};
use serde_json::{Map, Number, Value};
use std::fs;

/// The merge drivers, as one type
pub struct MergeDriver;

impl MergeDriver {
    /// JSON as Python's json.dumps writes it with indent and sort_keys: keys sorted at every level, every sign past ASCII as
    /// \uXXXX (the ratchet's file is written by PR Watch's Python tests too: the same bytes)
    pub fn python_json(v: Option<&Value>, indent: usize, level: usize) -> String {
        let ascii = |s: &str| {
            let quoted = serde_json::to_string(s).unwrap_or_default();
            quoted.chars().fold(String::new(), |mut out, c| {
                if c as u32 >= 0x7f {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        out.push_str(&format!("\\u{unit:04x}"));
                    }
                } else {
                    out.push(c);
                }
                out
            })
        };
        let pad = format!("\n{}", " ".repeat(indent * (level + 1)));
        let end = format!("\n{}", " ".repeat(indent * level));
        match v {
            None | Some(Value::Null) => "null".to_string(),
            Some(Value::String(s)) => ascii(s),
            Some(Value::Array(items)) if items.is_empty() => "[]".to_string(),
            Some(Value::Array(items)) => {
                let parts: Vec<String> = items
                    .iter()
                    .map(|x| Self::python_json(Some(x), indent, level + 1))
                    .collect();
                format!("[{pad}{}{end}]", parts.join(&format!(",{pad}")))
            }
            Some(Value::Object(map)) if map.is_empty() => "{}".to_string(),
            Some(Value::Object(map)) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                let parts: Vec<String> = keys
                    .iter()
                    .map(|k| {
                        format!(
                            "{}: {}",
                            ascii(k),
                            Self::python_json(map.get(*k), indent, level + 1)
                        )
                    })
                    .collect();
                format!("{{{pad}{}{end}}}", parts.join(&format!(",{pad}")))
            }
            Some(other) => other.to_string(),
        }
    }

    /// Python's ==: the same data, a missing key the same as null
    fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
        Self::python_json(a, 0, 0) == Self::python_json(b, 0, 0)
    }

    /// A number as a value: whole ones stay whole
    fn number(whole: Option<i64>, float: f64) -> Value {
        whole.map_or_else(
            || Number::from_f64(float).map_or(Value::Null, Value::Number),
            Value::from,
        )
    }

    /// Ours + theirs - base of three counts, or the larger of two when there is no base
    fn counts(o: &Number, t: &Number, b: Option<&Number>) -> Value {
        let (of, tf) = (o.as_f64().unwrap_or(0.0), t.as_f64().unwrap_or(0.0));
        match b {
            Some(b) => Self::number(
                o.as_i64()
                    .zip(t.as_i64())
                    .zip(b.as_i64())
                    .map(|((x, y), z)| x + y - z),
                of + tf - b.as_f64().unwrap_or(0.0),
            ),
            None => Self::number(
                o.as_i64().zip(t.as_i64()).map(|(x, y)| x.max(y)),
                of.max(tf),
            ),
        }
    }

    /// ratchet-merge %O %A %B: pr-watch's tests/architecture.json (the ratchet: counts that only go down, raised on purpose
    /// with --raise) when the two runners' items meet. Each number is a count (lines of a file, bytes, starts), so both
    /// sides' changes add up: ours + theirs - base; a key one side added or removed follows that side. `b` base, `o` ours,
    /// `t` theirs
    pub fn ratchet_merge(b: Option<&Value>, o: Option<&Value>, t: Option<&Value>) -> Option<Value> {
        let dict = |x: Option<&Value>| x.and_then(Value::as_object).cloned().unwrap_or_default();
        if o.is_some_and(Value::is_object) || t.is_some_and(Value::is_object) {
            let (bd, od, td) = (dict(b), dict(o), dict(t));
            let mut keys: Vec<&String> = od.keys().chain(td.keys()).collect();
            keys.sort();
            keys.dedup();
            let mut out = Map::new();
            for k in keys {
                let (base, ours, theirs) = (bd.get(k), od.get(k), td.get(k));
                if theirs.is_none() && base.is_some() && Self::same(ours, base) {
                    continue; // theirs removed it, ours left it as it was
                }
                if ours.is_none() && base.is_some() && Self::same(theirs, base) {
                    continue;
                }
                let merged = if ours.is_some() && theirs.is_some() {
                    Self::ratchet_merge(base, ours, theirs)
                } else {
                    ours.or(theirs).cloned()
                };
                out.insert(k.clone(), merged.unwrap_or(Value::Null));
            }
            return Some(Value::Object(out));
        }
        if let (Some(Value::Number(x)), Some(Value::Number(y))) = (o, t) {
            return Some(Self::counts(x, y, b.and_then(Value::as_number)));
        }
        if Self::same(t, b) {
            o.cloned()
        } else {
            t.cloned()
        }
    }

    /// The line starts of a text, as byte places
    fn line_starts(text: &str) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .filter(move |&i| i < text.len())
    }

    /// Where the line "## Unreleased" starts, when a newline follows it
    fn unreleased_head(text: &str) -> Option<usize> {
        Self::line_starts(text).find(|&i| text[i..].starts_with("## Unreleased\n"))
    }

    /// The '### ' sections under '## Unreleased', as (title, text) in order
    fn unreleased(text: &str) -> Vec<(String, String)> {
        let Some(head) = Self::unreleased_head(text) else {
            return Vec::new();
        };
        let body = &text[head + "## Unreleased\n".len()..];
        let end = Self::line_starts(body)
            .find(|&i| body[i..].starts_with("## "))
            .unwrap_or(body.len());
        let body = &body[..end];
        let mut cuts: Vec<usize> = Self::line_starts(body)
            .filter(|&i| body[i..].starts_with("### "))
            .collect();
        cuts.push(body.len());
        cuts.windows(2)
            .map(|w| {
                let part = &body[w[0]..w[1]];
                (
                    part.lines().next().unwrap_or("").to_string(),
                    format!("{}\n\n", part.trim_end_matches('\n')),
                )
            })
            .collect()
    }

    /// changelog-merge %O %A %B: pr-watch's CHANGELOG.md, when a queue item is replayed over a release commit. The result
    /// (written to %A) is the other side's file (%A: main, with the release) plus the "### " sections the item (%B) added
    /// under "## Unreleased" (those not in %O, and whose title is not already anywhere in %A), on top of Unreleased.
    pub fn changelog_merge(base: &str, ours: &str, theirs: &str) -> Result<String, Error> {
        let known: Vec<String> = Self::unreleased(base)
            .into_iter()
            .map(|(title, _)| title)
            .collect();
        let added: String = Self::unreleased(theirs) // a replay must not add it twice: a title anywhere in ours is skipped
            .into_iter()
            .filter(|(title, _)| !known.contains(title) && !ours.lines().any(|l| l == title))
            .map(|(_, body)| body)
            .collect();
        if added.is_empty() {
            return Ok(ours.to_string());
        }
        if let Some(head) = Self::unreleased_head(ours) {
            let mut at = head + "## Unreleased\n".len();
            if ours[at..].starts_with('\n') {
                at += 1;
            }
            return Ok(format!("{}{added}{}", &ours[..at], &ours[at..]));
        }
        let first = Self::line_starts(ours)
            .find(|&i| ours[i..].starts_with("## "))
            .ok_or_else(|| {
                Error::Refused("no \"## \" heading in the file to put Unreleased above".into())
            })?;
        Ok(format!(
            "{}## Unreleased\n\n{added}{}",
            &ours[..first],
            &ours[first..]
        ))
    }

    /// `prw-dev run ratchet-merge|changelog-merge %O %A %B`: the merged file written to %A. A failure says `<name>: <why>` on
    /// stderr and exits 1, which git reads as a conflict
    pub fn main(name: &str, args: &[String]) -> i32 {
        match Self::merge(name, args) {
            Ok(()) => 0,
            Err(why) => {
                eprintln!("{name}: {why}");
                1
            }
        }
    }

    fn merge(name: &str, args: &[String]) -> Result<(), Error> {
        let [base, ours, theirs] = args else {
            return Err(Error::Refused("needs the three files %O %A %B".to_string()));
        };
        let read = |path: &String| fs::read_to_string(path).at(path.as_str());
        let (b, o, t) = (read(base)?, read(ours)?, read(theirs)?);
        let text = if name == "ratchet-merge" {
            let json = |text: &str| serde_json::from_str::<Value>(text);
            let merged = Self::ratchet_merge(Some(&json(&b)?), Some(&json(&o)?), Some(&json(&t)?));
            Self::python_json(merged.as_ref(), 2, 0) + "\n"
        } else {
            Self::changelog_merge(&b, &o, &t)?
        };
        fs::write(ours, text).at(ours.as_str())
    }
}
