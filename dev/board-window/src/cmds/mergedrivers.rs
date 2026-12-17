use crate::error::{Error, IoAt};
use std::fs;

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

    pub fn changelog_merge(base: &str, ours: &str, theirs: &str) -> Result<String, Error> {
        let (ours, theirs) =
            if Self::unreleased_head(base).is_some() && Self::unreleased_head(theirs).is_none() {
                (theirs, ours)
            } else {
                (ours, theirs)
            };
        let known: Vec<String> = Self::unreleased(base)
            .into_iter()
            .map(|(title, _)| title)
            .collect();
        let added: String = Self::unreleased(theirs)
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
