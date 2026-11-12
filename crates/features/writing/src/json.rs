//! A JSON file is checked as prose by its string values: each value is its own text (a blank line between them),
//! and the keys and the syntax around them are left out.

/// The prose of a `.json` file and where each value came from.
pub struct Prose {
    pub text: String,
    /// For each value: the line it starts on in the prose, and in the file.
    starts: Vec<(usize, usize)>,
}

impl Prose {
    /// The file's line for a line of the prose.
    pub fn file_line(&self, line: usize) -> usize {
        self.starts
            .iter()
            .rev()
            .find(|(prose, _)| *prose <= line)
            .map_or(line, |(prose, file)| file + (line - prose))
    }
}

/// The string values of a `.json` file that parses as JSON. `None` for any other file.
pub fn prose(path: &str, text: &str) -> Option<Prose> {
    if !path.ends_with(".json") || serde_json::from_str::<serde_json::Value>(text).is_err() {
        return None;
    }
    let mut found = Prose {
        text: String::new(),
        starts: Vec::new(),
    };
    let (mut file_line, mut prose_line) = (1usize, 1usize);
    let mut chars = text.char_indices();
    while let Some((start, c)) = chars.next() {
        if c == '\n' {
            file_line += 1;
        } else if c == '"' {
            let (mut end, mut escaped) = (start + 1, false);
            for (i, d) in chars.by_ref() {
                end = i + 1;
                if escaped {
                    escaped = false;
                } else if d == '\\' {
                    escaped = true;
                } else if d == '"' {
                    break;
                }
            }
            let is_key = text[end..].trim_start().starts_with(':');
            if let (false, Ok(value)) = (is_key, serde_json::from_str::<String>(&text[start..end]))
            {
                found.starts.push((prose_line, file_line));
                found.text.push_str(&value);
                found.text.push_str("\n\n");
                prose_line += 2 + value.matches('\n').count();
            }
        }
    }
    Some(found)
}
