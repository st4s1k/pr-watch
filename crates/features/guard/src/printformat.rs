pub(crate) struct PrintFormat;

impl PrintFormat {
    pub(crate) fn prints_text_only(format: &str) -> bool {
        let mut rest = format;
        while let Some(at) = rest.find(['%', '\\']) {
            let (mark, after) = rest[at..].split_at(1);
            let next = if mark == "%" {
                after_text_conversion(after)
            } else {
                after_escape(after)
            };
            let Some(next) = next else {
                return false;
            };
            rest = next;
        }
        true
    }
}

fn after_text_conversion(text: &str) -> Option<&str> {
    if let Some(rest) = text.strip_prefix('%') {
        return Some(rest);
    }
    let rest = after_argument_number(text).trim_start_matches(['-', '+', ' ', '#', '0']);
    let rest = after_digits(rest);
    let rest = rest.strip_prefix('.').map_or(rest, after_digits);
    rest.strip_prefix(['s', 'b', 'c', 'q'])
}

fn after_argument_number(text: &str) -> &str {
    let rest = after_digits(text);
    if rest.len() == text.len() {
        return text;
    }
    rest.strip_prefix('$').unwrap_or(text)
}

fn after_digits(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_ascii_digit())
}

fn after_escape(text: &str) -> Option<&str> {
    let (rest, most_digits) = if let Some(rest) = text.strip_prefix('u') {
        (rest, 4)
    } else if let Some(rest) = text.strip_prefix('U') {
        (rest, 8)
    } else {
        return Some(text.strip_prefix('\\').unwrap_or(text));
    };
    let digits = rest
        .bytes()
        .take(most_digits)
        .take_while(u8::is_ascii_hexdigit)
        .count();
    let (code, rest) = rest.split_at(digits);
    let is_percent = u32::from_str_radix(code, 16) == Ok(u32::from('%'));
    (!is_percent).then_some(rest)
}

#[cfg(test)]
#[path = "tests/printformat.rs"]
mod tests;
