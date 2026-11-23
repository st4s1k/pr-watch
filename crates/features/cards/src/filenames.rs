//! A line of words with each path cut to the file's name ("on src/a/b/x.ts" is "on x.ts"); "owner/name" stays. The
//! page's `fileNames` in `dashboard/index.html` does the same for Recent's lines.

/// A line of words as it is shown: its paths cut to their files.
pub struct FileNames;

/// A word of a line: letters, digits, `_`, `.`, `/` and `-`.
fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')
}

/// Whether a segment of a path names a file: it has a `.` and a word character after its first character, and (when it is not
/// the last) more `.` or `-` after that.
fn is_file(segment: &str, last: bool) -> bool {
    let tail: Vec<char> = segment.chars().skip(1).collect();
    let Some(dot) = tail
        .windows(2)
        .position(|pair| pair[0] == '.' && (pair[1].is_ascii_alphanumeric() || pair[1] == '_'))
    else {
        return false;
    };
    !segment.starts_with('.') && (last || tail[dot + 2..].iter().any(|c| matches!(c, '.' | '-')))
}

impl FileNames {
    /// `text` with each path of it cut to its file's name.
    pub fn of(text: &str) -> String {
        let mut out = String::new();
        let mut word = String::new();
        for c in text.chars() {
            if in_word(c) {
                word.push(c);
            } else {
                out.push_str(&Self::run(&word));
                word.clear();
                out.push(c);
            }
        }
        out.push_str(&Self::run(&word));
        out
    }

    /// One run of word characters: each stretch of non-empty segments keeps its last file and what follows it.
    fn run(word: &str) -> String {
        let parts: Vec<&str> = word.split('/').collect();
        let mut kept: Vec<&str> = Vec::new();
        let mut start = 0;
        while start < parts.len() {
            let mut count = 0;
            while start + count < parts.len() - 1 && !parts[start + count].is_empty() {
                count += 1;
            }
            let mut file = start + count;
            while file > start && !is_file(parts[file], file == parts.len() - 1) {
                file -= 1;
            }
            let from = if file > start { file } else { start };
            kept.extend(&parts[from..=start + count]);
            start += count + 1;
        }
        kept.join("/")
    }
}
