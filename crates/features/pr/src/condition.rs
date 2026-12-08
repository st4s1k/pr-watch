use prw_types::prkey::PrKey;

const LINE: &str = "- ";
const LINKS: [&str; 2] = ["http://", "https://"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub text: String,
    pub check: String,
    pub pr: Option<String>,
}

impl Condition {
    pub fn parse(line: &str) -> Option<Condition> {
        let rest = line.trim().strip_prefix(LINE)?;
        let (text, tail) = rest.split_once('|').unwrap_or((rest, ""));
        let text = Some(text.trim())
            .filter(|text| !text.is_empty())?
            .to_string();
        let (check, pr) = match tail.rsplit_once('|') {
            Some((check, pr)) if pr.trim().parse::<PrKey>().is_ok() => {
                (check, Some(pr.trim().to_string()))
            }
            _ => (tail, None),
        };
        Some(Condition {
            text,
            check: check.trim().to_string(),
            pr,
        })
    }

    pub fn all_in(what: &str) -> Vec<Condition> {
        what.lines().skip(1).filter_map(Self::parse).collect()
    }

    pub fn is_link(&self) -> bool {
        LINKS.iter().any(|start| self.check.starts_with(start))
    }

    pub fn named(&self) -> Vec<String> {
        self.text
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
            .map(|word| word.trim_end_matches(['.', ':', '!', '?']))
            .filter(|word| word.parse::<PrKey>().is_ok())
            .map(str::to_string)
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/condition.rs"]
mod tests;
