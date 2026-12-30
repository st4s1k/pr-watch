#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobAtom {
    Literal(u8),
    Raw(u8),
}

impl GlobAtom {
    pub fn byte(self) -> u8 {
        match self {
            Self::Literal(b) | Self::Raw(b) => b,
        }
    }

    pub fn is_raw_meta(self) -> bool {
        matches!(self, Self::Raw(b'*' | b'?' | b'['))
    }

    pub fn from_raw(text: &str) -> Vec<Self> {
        text.bytes().map(Self::Raw).collect()
    }

    pub fn from_escaped(text: &str) -> Vec<Self> {
        let mut atoms = Vec::with_capacity(text.len());
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                atoms.push(Self::Literal(bytes[i + 1]));
                i += 2;
            } else {
                atoms.push(Self::Raw(bytes[i]));
                i += 1;
            }
        }
        atoms
    }

    pub fn has_traversal_glob(atoms: &[Self]) -> bool {
        Self::split_segments(atoms, true)
            .into_iter()
            .any(Self::is_traversal_glob_segment)
    }

    pub fn has_parent_or_glob_traversal(atoms: &[Self]) -> bool {
        Self::split_segments(atoms, true)
            .into_iter()
            .any(|part| Self::is_parent_segment(part) || Self::is_traversal_glob_segment(part))
    }

    pub fn pattern_has_traversal(pattern: &str) -> bool {
        let raw = Self::from_raw(pattern);
        if Self::has_parent_or_glob_traversal(&raw) {
            return true;
        }
        if pattern.contains('\\') {
            let escaped = Self::from_escaped(pattern);
            if Self::split_segments(&escaped, false)
                .into_iter()
                .any(|part| Self::is_parent_segment(part) || Self::is_traversal_glob_segment(part))
            {
                return true;
            }
        }
        false
    }

    pub fn tokens_tail_suffix(pattern: &str) -> Option<String> {
        let raw = Self::from_raw(pattern);
        if let Some(suffix) = Self::tail_suffix_for_segments(&Self::split_segments(&raw, true)) {
            return Some(suffix);
        }
        if pattern.contains('\\') {
            let escaped = Self::from_escaped(pattern);
            if let Some(suffix) =
                Self::tail_suffix_for_segments(&Self::split_segments(&escaped, false))
            {
                return Some(suffix);
            }
        }
        None
    }

    fn tail_suffix_for_segments(segments: &[&[Self]]) -> Option<String> {
        let first_meta = segments
            .iter()
            .position(|seg| seg.iter().copied().any(Self::is_raw_meta))?;
        let mut literal_prefix: Vec<String> = Vec::new();
        for seg in &segments[first_meta..] {
            if Self::is_tokens_segment(seg) {
                literal_prefix.push("tokens".to_string());
                return Some(literal_prefix.join("/"));
            }
            if !seg.is_empty() && !seg.iter().copied().any(Self::is_raw_meta) {
                let bytes: Vec<u8> = seg.iter().map(|atom| atom.byte()).collect();
                let text = String::from_utf8_lossy(&bytes);
                if text != "." {
                    literal_prefix.push(text.into_owned());
                }
            }
        }
        None
    }

    fn is_tokens_segment(part: &[Self]) -> bool {
        if part.is_empty() {
            return false;
        }
        let has_meta = part.iter().copied().any(Self::is_raw_meta);
        if !has_meta {
            return part.len() == 6
                && part
                    .iter()
                    .zip(b"tokens")
                    .all(|(atom, expected)| atom.byte().eq_ignore_ascii_case(expected));
        }
        let has_star = part.contains(&Self::Raw(b'*'));
        let concrete = Self::concrete_positions(part);
        if has_star {
            if concrete < 3 {
                return false;
            }
        } else if concrete == 0 {
            return false;
        }
        Self::glob_atoms_match(part, b"tokens", true)
    }

    fn concrete_positions(part: &[Self]) -> usize {
        let mut count = 0;
        let mut i = 0;
        while i < part.len() {
            match part[i] {
                Self::Raw(b'*' | b'?') => i += 1,
                Self::Raw(b'[') => {
                    if let Some(end) = Self::bracket_end(&part[i + 1..]) {
                        count += 1;
                        i += 1 + end + 1;
                    } else {
                        count += 1;
                        i += 1;
                    }
                }
                Self::Literal(_) | Self::Raw(_) => {
                    count += 1;
                    i += 1;
                }
            }
        }
        count
    }

    fn split_segments(atoms: &[Self], split_backslash: bool) -> Vec<&[Self]> {
        let mut parts = Vec::new();
        let mut start = 0;
        let mut i = 0;
        while i < atoms.len() {
            if atoms[i] == Self::Raw(b'[') {
                if let Some(end) = Self::bracket_end(&atoms[i + 1..]) {
                    i += 1 + end + 1;
                    continue;
                }
            }
            let is_sep = atoms[i].byte() == b'/' || (split_backslash && atoms[i].byte() == b'\\');
            if is_sep {
                parts.push(&atoms[start..i]);
                start = i + 1;
            }
            i += 1;
        }
        parts.push(&atoms[start..]);
        parts
    }

    fn bracket_end(atoms: &[Self]) -> Option<usize> {
        let start = match atoms.first() {
            Some(Self::Raw(b'!' | b'^')) => 1,
            _ => 0,
        };
        let mut i = start;
        while i < atoms.len() {
            if atoms[i] == Self::Raw(b']') && i > start {
                return Some(i);
            }
            if atoms[i] == Self::Raw(b'[') && atoms.get(i + 1) == Some(&Self::Raw(b':')) {
                if let Some(rel) = Self::find_posix_class_end(&atoms[i + 2..]) {
                    i += 2 + rel + 2;
                    continue;
                }
            }
            i += 1;
        }
        None
    }

    fn is_parent_segment(part: &[Self]) -> bool {
        part.len() == 2 && part[0].byte() == b'.' && part[1].byte() == b'.'
    }

    fn is_traversal_glob_segment(part: &[Self]) -> bool {
        if !part.iter().copied().any(Self::is_raw_meta) {
            return false;
        }
        let starts_dot = part.first().is_some_and(|atom| atom.byte() == b'.');
        let ends_dot = part.last().is_some_and(|atom| atom.byte() == b'.');
        let has_bracket = part.contains(&Self::Raw(b'['));
        if !(starts_dot || ends_dot || has_bracket) {
            return false;
        }
        Self::glob_atoms_match(part, b".", false) || Self::glob_atoms_match(part, b"..", false)
    }

    fn glob_atoms_match(pat: &[Self], target: &[u8], case_insensitive: bool) -> bool {
        match pat {
            [] => target.is_empty(),
            [Self::Raw(b'*'), rest @ ..] => {
                Self::glob_atoms_match(rest, target, case_insensitive)
                    || (!target.is_empty()
                        && Self::glob_atoms_match(pat, &target[1..], case_insensitive))
            }
            [Self::Raw(b'?'), rest @ ..] => {
                !target.is_empty() && Self::glob_atoms_match(rest, &target[1..], case_insensitive)
            }
            [Self::Raw(b'['), rest @ ..] => {
                let Some((&ch, tail)) = target.split_first() else {
                    return false;
                };
                match Self::bracket_matches(rest, ch, case_insensitive) {
                    Some((matched, after)) => {
                        matched && Self::glob_atoms_match(after, tail, case_insensitive)
                    }
                    None => {
                        Self::byte_matches(b'[', ch, case_insensitive)
                            && Self::glob_atoms_match(rest, tail, case_insensitive)
                    }
                }
            }
            [atom, rest @ ..] => matches!(
                target.split_first(),
                Some((&ch, tail))
                    if Self::byte_matches(atom.byte(), ch, case_insensitive)
                        && Self::glob_atoms_match(rest, tail, case_insensitive)
            ),
        }
    }

    fn byte_matches(pattern_byte: u8, ch: u8, case_insensitive: bool) -> bool {
        if case_insensitive {
            pattern_byte.eq_ignore_ascii_case(&ch)
        } else {
            pattern_byte == ch
        }
    }

    fn bracket_matches(atoms: &[Self], ch: u8, case_insensitive: bool) -> Option<(bool, &[Self])> {
        let (negated, mut i) = match atoms.first() {
            Some(Self::Raw(b'!' | b'^')) => (true, 1),
            _ => (false, 0),
        };
        let start = i;
        let mut hit = false;
        while i < atoms.len() {
            if atoms[i] == Self::Raw(b']') && i > start {
                let matched = if negated { !hit } else { hit };
                return Some((matched, &atoms[i + 1..]));
            }
            if atoms[i] == Self::Raw(b'[') && atoms.get(i + 1) == Some(&Self::Raw(b':')) {
                if let Some(rel) = Self::find_posix_class_end(&atoms[i + 2..]) {
                    let class: Vec<u8> = atoms[i + 2..i + 2 + rel]
                        .iter()
                        .copied()
                        .map(Self::byte)
                        .collect();
                    if Self::posix_class_matches(&class, ch, case_insensitive) {
                        hit = true;
                    }
                    i += 2 + rel + 2;
                    continue;
                }
            }
            if i + 2 < atoms.len()
                && atoms[i + 1] == Self::Raw(b'-')
                && atoms[i + 2] != Self::Raw(b']')
            {
                let range = atoms[i].byte()..=atoms[i + 2].byte();
                if range.contains(&ch)
                    || (case_insensitive
                        && (range.contains(&ch.to_ascii_lowercase())
                            || range.contains(&ch.to_ascii_uppercase())))
                {
                    hit = true;
                }
                i += 3;
            } else {
                if Self::byte_matches(atoms[i].byte(), ch, case_insensitive) {
                    hit = true;
                }
                i += 1;
            }
        }
        None
    }

    fn find_posix_class_end(atoms: &[Self]) -> Option<usize> {
        atoms
            .windows(2)
            .position(|pair| pair == [Self::Raw(b':'), Self::Raw(b']')])
    }

    fn posix_class_matches(class: &[u8], ch: u8, case_insensitive: bool) -> bool {
        match class {
            b"alnum" => ch.is_ascii_alphanumeric(),
            b"alpha" => ch.is_ascii_alphabetic(),
            b"ascii" => ch.is_ascii(),
            b"blank" => matches!(ch, b' ' | b'\t'),
            b"cntrl" => ch.is_ascii_control(),
            b"digit" => ch.is_ascii_digit(),
            b"graph" => ch.is_ascii_graphic(),
            b"lower" => ch.is_ascii_lowercase() || (case_insensitive && ch.is_ascii_uppercase()),
            b"print" => ch.is_ascii_graphic() || ch == b' ',
            b"punct" => ch.is_ascii_punctuation(),
            b"space" => ch.is_ascii_whitespace(),
            b"upper" => ch.is_ascii_uppercase() || (case_insensitive && ch.is_ascii_lowercase()),
            b"word" => ch.is_ascii_alphanumeric() || ch == b'_',
            b"xdigit" => ch.is_ascii_hexdigit(),
            _ => true,
        }
    }
}
