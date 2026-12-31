pub(crate) struct SedScript;

impl SedScript {
    pub(crate) fn is_read_only(script: &str) -> bool {
        if script.is_empty() || script.contains('\n') {
            return false;
        }
        let bytes = script.as_bytes();
        let mut pos = 0usize;
        loop {
            while bytes.get(pos).is_some_and(|b| *b == b' ') {
                pos += 1;
            }
            let Some((after_addr, has_addr)) = parse_addr(bytes, pos) else {
                return false;
            };
            pos = after_addr;
            let has_range = if has_addr && bytes.get(pos) == Some(&b',') {
                let Some((after_second, true)) = parse_addr(bytes, pos + 1) else {
                    return false;
                };
                pos = after_second;
                true
            } else {
                false
            };
            while bytes.get(pos).is_some_and(|b| *b == b' ') {
                pos += 1;
            }
            match bytes.get(pos).copied() {
                Some(b'=') if !has_range => pos += 1,
                Some(b'p' | b'd' | b'q') => pos += 1,
                Some(b's') => {
                    let Some(next) = parse_substitute(bytes, pos + 1) else {
                        return false;
                    };
                    pos = next;
                }
                _ => return false,
            }
            while bytes.get(pos).is_some_and(|b| *b == b' ') {
                pos += 1;
            }
            match bytes.get(pos).copied() {
                None => return true,
                Some(b';') => {
                    pos += 1;
                    if pos >= bytes.len() {
                        return false;
                    }
                }
                Some(_) => return false,
            }
        }
    }
}

fn parse_addr(bytes: &[u8], start: usize) -> Option<(usize, bool)> {
    match bytes.get(start).copied()? {
        b'$' => Some((start + 1, true)),
        b'0'..=b'9' => {
            let mut pos = start;
            while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
                pos += 1;
            }
            Some((pos, true))
        }
        b'/' => scan_regex(bytes, start + 1, b'/', false).map(|pos| (pos, true)),
        _ => Some((start, false)),
    }
}

fn parse_substitute(bytes: &[u8], start: usize) -> Option<usize> {
    let delim = *bytes.get(start)?;
    if matches!(
        delim,
        b'\n' | b'\r' | b'\\' | b'[' | b']' | b';' | b'*' | b'?'
    ) {
        return None;
    }
    let after_pat = scan_regex(bytes, start + 1, delim, true)?;
    let mut pos = scan_delimited(bytes, after_pat, delim)?;
    while let Some(&b) = bytes.get(pos) {
        if b == b';' {
            break;
        }
        if matches!(b, b'g' | b'p' | b'i') || b.is_ascii_digit() {
            pos += 1;
        } else {
            return None;
        }
    }
    Some(pos)
}

fn scan_regex(bytes: &[u8], mut pos: usize, delim: u8, allow_escape: bool) -> Option<usize> {
    while let Some(&b) = bytes.get(pos) {
        if b == delim {
            return Some(pos + 1);
        }
        if b == b'\\' {
            if !allow_escape || pos + 1 >= bytes.len() {
                return None;
            }
            pos += 2;
        } else if b == b'[' {
            pos = scan_bracket(bytes, pos + 1, delim)?;
        } else {
            pos += 1;
        }
    }
    None
}

fn scan_bracket(bytes: &[u8], mut pos: usize, delim: u8) -> Option<usize> {
    if bytes.get(pos) == Some(&b'^') {
        pos += 1;
    }
    if bytes.get(pos) == Some(&b']') {
        pos += 1;
    }
    while let Some(&b) = bytes.get(pos) {
        if b == delim || b == b'\\' {
            return None;
        }
        if b == b']' {
            return Some(pos + 1);
        }
        if b == b'[' {
            if let Some(kind @ (b':' | b'.' | b'=')) = bytes.get(pos + 1).copied() {
                pos = scan_posix_class(bytes, pos + 2, kind, delim)?;
                continue;
            }
        }
        pos += 1;
    }
    None
}

fn scan_posix_class(bytes: &[u8], mut pos: usize, kind: u8, delim: u8) -> Option<usize> {
    while let Some(&b) = bytes.get(pos) {
        if b == delim || b == b'\\' {
            return None;
        }
        if b == kind && bytes.get(pos + 1) == Some(&b']') {
            return Some(pos + 2);
        }
        pos += 1;
    }
    None
}

fn scan_delimited(bytes: &[u8], mut pos: usize, delim: u8) -> Option<usize> {
    while let Some(&b) = bytes.get(pos) {
        if b == delim {
            return Some(pos + 1);
        }
        if b == b'\\' {
            if pos + 1 >= bytes.len() {
                return None;
            }
            pos += 2;
        } else {
            pos += 1;
        }
    }
    None
}
