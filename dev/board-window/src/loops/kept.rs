#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub part: u32,
    pub round: usize,
    pub finds: usize,
    pub sha: String,
    pub text: String,
}

impl Kept {
    pub fn path(plan_file: &str) -> String {
        format!(
            "{}.kept",
            plan_file.strip_suffix(".md").unwrap_or(plan_file)
        )
    }

    pub fn line(&self) -> String {
        let Kept {
            part,
            round,
            finds,
            sha,
            text,
        } = self;
        format!("part {part} round {round} finds {finds} {sha}\n{text}")
    }

    pub fn of(text: &str, part: u32) -> Option<Kept> {
        let (first, rest) = text.split_once('\n')?;
        let words: Vec<&str> = first.split_whitespace().collect();
        let ["part", n, "round", round, "finds", finds, sha] = words[..] else {
            return None;
        };
        (n.parse() == Ok(part)).then_some(())?;
        Some(Kept {
            part,
            round: round.parse().ok()?,
            finds: finds.parse().ok()?,
            sha: sha.to_string(),
            text: rest.to_string(),
        })
    }
}

#[cfg(test)]
#[path = "tests/kept.rs"]
mod tests;
