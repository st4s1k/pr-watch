const QUESTION: &str = "Is this a project you created or one you trust?";
const YES: &str = "Yes, I trust this folder";
const NO: &str = "No, exit";
const DOWN: &[u8] = b"\x1b[B";
const UP: &[u8] = b"\x1b[A";
const ENTER: &[u8] = b"\r";

pub(crate) struct Trust;

impl Trust {
    fn is_option(line: &str) -> bool {
        let trimmed = line.trim_start();
        trimmed.starts_with('❯')
            || (trimmed.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && trimmed.contains(". "))
            || line.contains(YES)
            || line.contains(NO)
    }

    pub(crate) fn answer_keys(lines: &[String]) -> Option<Vec<u8>> {
        let q = lines.iter().position(|line| line.contains(QUESTION))?;
        let options: Vec<&String> = lines
            .iter()
            .skip(q + 1)
            .filter(|line| Self::is_option(line))
            .collect();
        let yes = options.iter().position(|line| line.contains(YES))?;
        let selected = options
            .iter()
            .position(|line| line.contains('❯'))
            .unwrap_or(0);
        let mut keys = match yes.cmp(&selected) {
            std::cmp::Ordering::Greater => DOWN.repeat(yes - selected),
            std::cmp::Ordering::Less => UP.repeat(selected - yes),
            std::cmp::Ordering::Equal => Vec::new(),
        };
        keys.extend_from_slice(ENTER);
        Some(keys)
    }
}
