pub struct Prose {
    pub text: String,
    starts: Vec<(usize, usize)>,
}

impl Prose {
    pub fn file_line(&self, line: usize) -> usize {
        self.starts
            .iter()
            .rev()
            .find(|(prose, _)| *prose <= line)
            .map_or(line, |(prose, file)| file + (line - prose))
    }
}

pub fn prose(path: &str, text: &str) -> Option<Prose> {
    if std::path::Path::new(path)
        .extension()
        .is_none_or(|e| e != "json")
        || serde_json::from_str::<serde_json::Value>(text).is_err()
    {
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
