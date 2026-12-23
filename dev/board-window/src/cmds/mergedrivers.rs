use crate::error::{Error, IoAt};
use std::fs;
use std::ops::Range;

struct Section {
    title: String,
    body: String,
    span: Range<usize>,
}

impl Section {
    fn lines_missing_from(&self, base: &Section) -> Vec<&str> {
        self.body
            .lines()
            .skip(1)
            .filter(|l| !l.is_empty() && !base.body.lines().any(|k| k == *l))
            .collect()
    }

    fn holds_all(&self, lines: &[&str]) -> bool {
        lines.iter().all(|l| self.body.lines().any(|m| m == *l))
    }

    fn holds_any(&self, lines: &[&str]) -> bool {
        lines.iter().any(|l| self.body.lines().any(|m| m == *l))
    }
}

pub struct MergeDriver;

impl MergeDriver {
    fn line_starts(text: &str) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .filter(move |&i| i < text.len())
    }

    fn unreleased_head(text: &str) -> Option<usize> {
        Self::line_starts(text).find(|&i| text[i..].starts_with("## Unreleased\n"))
    }

    fn unreleased(text: &str) -> Vec<Section> {
        let Some(head) = Self::unreleased_head(text) else {
            return Vec::new();
        };
        let from = head + "## Unreleased\n".len();
        let body = &text[from..];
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
                Section {
                    title: part.lines().next().unwrap_or("").to_string(),
                    body: format!("{}\n\n", part.trim_end_matches('\n')),
                    span: from + w[0]..from + w[1],
                }
            })
            .collect()
    }

    fn one_per_title(sections: Vec<Section>) -> Vec<Section> {
        let mut kept: Vec<Section> = Vec::new();
        for section in sections {
            let Some(first) = kept.iter_mut().find(|k| k.title == section.title) else {
                kept.push(section);
                continue;
            };
            for line in section.lines_missing_from(first) {
                if !first.holds_all(&[line]) {
                    first.body = format!("{}\n{line}\n\n", first.body.trim_end_matches('\n'));
                }
            }
        }
        kept
    }

    fn has_new_release(base: &str, theirs: &str) -> bool {
        theirs
            .lines()
            .any(|l| l.starts_with("- [v") && !base.lines().any(|b| b == l))
    }

    fn drop_removed<'a>(
        base: &str,
        theirs_text: &str,
        known: &[Section],
        mine: &'a [Section],
        theirs: &[Section],
        replaced: &mut Vec<(&'a Range<usize>, String)>,
    ) -> Result<(), Error> {
        if Self::has_new_release(base, theirs_text) {
            return Ok(());
        }
        for was in known {
            if theirs.iter().any(|t| t.title == was.title) {
                continue;
            }
            let Some(own) = mine.iter().find(|m| m.title == was.title) else {
                continue;
            };
            if own.body == was.body {
                replaced.push((&own.span, String::new()));
            } else {
                return Err(Error::Refused(format!(
                    "both sides changed the section {}",
                    was.title
                )));
            }
        }
        Ok(())
    }

    pub fn changelog_merge(base: &str, ours: &str, theirs: &str) -> Result<String, Error> {
        let (ours, theirs) =
            if Self::unreleased_head(base).is_some() && Self::unreleased_head(theirs).is_none() {
                (theirs, ours)
            } else {
                (ours, theirs)
            };
        let known = Self::one_per_title(Self::unreleased(base));
        let mine = Self::unreleased(ours);
        let incoming = Self::one_per_title(Self::unreleased(theirs));
        let mut added = String::new();
        let mut replaced: Vec<(&Range<usize>, String)> = Vec::new();
        for section in &incoming {
            let Some(was) = known.iter().find(|k| k.title == section.title) else {
                match mine.iter().find(|m| m.title == section.title) {
                    Some(own) => {
                        let late = section.lines_missing_from(own);
                        if !late.is_empty() {
                            let body = own.body.trim_end_matches('\n');
                            let both = format!("{body}\n{}\n\n", late.join("\n"));
                            replaced.push((&own.span, both));
                        }
                    }
                    None if !ours.lines().any(|l| l == section.title) => {
                        added.push_str(&section.body);
                    }
                    None => {}
                }
                continue;
            };
            let late = section.lines_missing_from(was);
            let dropped = was.lines_missing_from(section);
            if section.body == was.body {
                continue;
            }
            match mine.iter().find(|m| m.title == section.title) {
                None if !late.is_empty() => {
                    added = format!("{added}{}\n\n{}\n\n", section.title, late.join("\n"));
                }
                Some(own) if own.body == was.body => {
                    replaced.push((&own.span, section.body.clone()));
                }
                Some(own) if !own.holds_all(&late) || own.holds_any(&dropped) => {
                    return Err(Error::Refused(format!(
                        "both sides changed the section {}",
                        section.title
                    )))
                }
                _ => {}
            }
        }
        Self::drop_removed(base, theirs, &known, &mine, &incoming, &mut replaced)?;
        let mut ours = ours.to_string();
        replaced.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
        for (span, body) in replaced {
            ours.replace_range(span.clone(), &body);
        }
        let ours = ours.as_str();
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

    pub fn main(name: &str, args: &[String]) -> i32 {
        match Self::merge(args) {
            Ok(()) => 0,
            Err(why) => {
                eprintln!("{name}: {why}");
                1
            }
        }
    }

    fn merge(args: &[String]) -> Result<(), Error> {
        let [base, ours, theirs] = args else {
            return Err(Error::Refused("needs the three files %O %A %B".to_string()));
        };
        let read = |path: &String| fs::read_to_string(path).at(path.as_str());
        let (b, o, t) = (read(base)?, read(ours)?, read(theirs)?);
        let text = Self::changelog_merge(&b, &o, &t)?;
        fs::write(ours, text).at(ours.as_str())
    }
}
