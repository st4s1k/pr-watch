pub struct FileNames;

fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')
}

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
