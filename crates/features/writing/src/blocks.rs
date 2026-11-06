//! The runs of prose in a Markdown text: a paragraph, a list item, a heading or a table cell, each with the line it
//! starts on. Front matter, HTML comments, code blocks and block quotes are not prose.

/// What a line that opens something to skip opened: the front matter, a comment, or a fence (as long, or longer).
enum Open {
    FrontMatter,
    Comment,
    Fence(char, usize),
}

impl Open {
    /// Whether this line ends what was opened.
    fn closes(&self, stripped: &str) -> bool {
        match self {
            Open::FrontMatter => stripped == "---",
            Open::Comment => stripped.contains("-->"),
            Open::Fence(mark, length) => {
                stripped.chars().count() >= *length && stripped.chars().all(|c| c == *mark)
            }
        }
    }
}

/// The fence a line opens: three or more backticks or tildes after any spaces.
fn fence(line: &str) -> Option<Open> {
    let rest = line.trim_start();
    let mark = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let length = rest.chars().take_while(|c| *c == mark).count();
    (length >= 3).then_some(Open::Fence(mark, length))
}

/// A list item's marker and the spaces after it: `-`, `*`, `+`, `1.` or `1)`; the line without it.
fn item(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let after = if digits > 0 {
        let mark = rest[digits..]
            .chars()
            .next()
            .filter(|c| ".)".contains(*c))?;
        &rest[digits + mark.len_utf8()..]
    } else {
        let mark = rest.chars().next().filter(|c| "-*+".contains(*c))?;
        &rest[mark.len_utf8()..]
    };
    after
        .starts_with(char::is_whitespace)
        .then(|| after.trim_start())
}

/// `(line, text)` of each run of prose, with its line breaks.
pub fn blocks(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let front_matter =
        lines[0].trim() == "---" && lines[1..].iter().any(|line| line.trim() == "---");
    let mut opened = front_matter.then_some(Open::FrontMatter);
    let mut out = Vec::new();
    let (mut start, mut buffer): (usize, Vec<&str>) = (0, Vec::new());
    let flush = |out: &mut Vec<(usize, String)>, start: usize, buffer: &mut Vec<&str>| {
        if !buffer.is_empty() {
            out.push((start, buffer.join("\n")));
            buffer.clear();
        }
    };
    for (index, line) in lines.iter().enumerate() {
        let (number, stripped) = (index + 1, line.trim());
        if let Some(open) = &opened {
            if number > 1 && open.closes(stripped) {
                opened = None;
            }
            continue;
        }
        let fenced = fence(line);
        if fenced.is_some() || stripped.starts_with("<!--") {
            flush(&mut out, start, &mut buffer);
            opened = fenced.or_else(|| (!stripped.contains("-->")).then_some(Open::Comment));
            continue;
        }
        if stripped.is_empty() || stripped.starts_with('>') {
            flush(&mut out, start, &mut buffer);
            continue;
        }
        if stripped.starts_with('|') {
            flush(&mut out, start, &mut buffer);
            for cell in stripped.trim_matches('|').split('|') {
                if !cell
                    .chars()
                    .all(|c| c.is_whitespace() || c == ':' || c == '-')
                {
                    out.push((number, cell.to_string()));
                }
            }
            continue;
        }
        if stripped.starts_with('#') {
            flush(&mut out, start, &mut buffer);
            out.push((number, stripped.trim_start_matches('#').to_string()));
            continue;
        }
        if let Some(rest) = item(line) {
            flush(&mut out, start, &mut buffer);
            (start, buffer) = (number, vec![rest]);
        } else {
            if buffer.is_empty() {
                start = number;
            }
            buffer.push(line);
        }
    }
    flush(&mut out, start, &mut buffer);
    out
}
