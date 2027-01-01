#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobAtom {
    Literal(u8),
    Raw(u8),
}

#[derive(Clone, Copy)]
enum SplitMode {
    SlashOnly,
    SlashAndBackslash,
    BracketAwareBackslash {
        allow_posix: bool,
        escape_backslash: bool,
    },
}

const SLASH_ONLY_MODES: &[SplitMode] = &[SplitMode::SlashOnly];
const ALL_SPLIT_MODES: &[SplitMode] = &[
    SplitMode::SlashOnly,
    SplitMode::SlashAndBackslash,
    SplitMode::BracketAwareBackslash {
        allow_posix: false,
        escape_backslash: false,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: true,
        escape_backslash: false,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: false,
        escape_backslash: true,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: true,
        escape_backslash: true,
    },
];
const RAW_TAIL_MODES: &[SplitMode] = &[
    SplitMode::SlashAndBackslash,
    SplitMode::BracketAwareBackslash {
        allow_posix: false,
        escape_backslash: false,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: true,
        escape_backslash: false,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: false,
        escape_backslash: true,
    },
    SplitMode::BracketAwareBackslash {
        allow_posix: true,
        escape_backslash: true,
    },
    SplitMode::SlashOnly,
];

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

    pub fn text(atoms: &[Self]) -> String {
        let bytes: Vec<u8> = atoms.iter().map(|atom| atom.byte()).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn has_traversal_glob(atoms: &[Self]) -> bool {
        Self::split_modes(atoms, ALL_SPLIT_MODES)
            .iter()
            .copied()
            .any(|mode| {
                Self::split_segments(atoms, mode)
                    .into_iter()
                    .any(Self::is_traversal_glob_segment)
            })
    }

    pub fn has_parent_or_glob_traversal(atoms: &[Self]) -> bool {
        Self::split_modes(atoms, ALL_SPLIT_MODES)
            .iter()
            .copied()
            .any(|mode| {
                Self::split_segments(atoms, mode).into_iter().any(|part| {
                    Self::is_parent_segment(part) || Self::is_traversal_glob_segment(part)
                })
            })
    }

    pub fn pattern_has_traversal(pattern: &str) -> bool {
        let raw = Self::from_raw(pattern);
        if Self::has_parent_or_glob_traversal(&raw) {
            return true;
        }
        if pattern.contains('\\') {
            let escaped = Self::from_escaped(pattern);
            if Self::has_parent_or_glob_traversal(&escaped) {
                return true;
            }
        }
        false
    }

    pub fn tokens_tail_suffix(pattern: &str) -> Option<String> {
        let has_backslash = pattern.contains('\\');
        if has_backslash {
            let escaped = Self::from_escaped(pattern);
            if let Some(suffix) = Self::tail_suffix_across_modes(&escaped, ALL_SPLIT_MODES, true) {
                return Some(suffix);
            }
        }
        let raw = Self::from_raw(pattern);
        Self::tail_suffix_across_modes(&raw, RAW_TAIL_MODES, has_backslash)
    }

    fn tail_suffix_across_modes(
        atoms: &[Self],
        modes: &'static [SplitMode],
        allow_literal: bool,
    ) -> Option<String> {
        Self::split_modes(atoms, modes)
            .iter()
            .copied()
            .find_map(|mode| {
                Self::tail_suffix_for_segments(&Self::split_segments(atoms, mode), allow_literal)
            })
    }

    fn split_modes(atoms: &[Self], modes: &'static [SplitMode]) -> &'static [SplitMode] {
        if atoms.iter().any(|atom| atom.byte() == b'\\') {
            modes
        } else {
            SLASH_ONLY_MODES
        }
    }

    fn tail_suffix_for_segments(segments: &[&[Self]], allow_literal: bool) -> Option<String> {
        let has_meta = segments
            .iter()
            .any(|seg| seg.iter().copied().any(Self::is_raw_meta));
        if !has_meta && !allow_literal {
            return None;
        }
        let mut literal_prefix: Vec<String> = Vec::new();
        let mut seen_meta = false;
        for seg in segments {
            let matched = if has_meta {
                Self::is_tokens_segment(seg)
            } else {
                Self::glob_atoms_match(seg, b"tokens", true)
            };
            if matched {
                literal_prefix.push("tokens".to_string());
                return Some(literal_prefix.join("/"));
            }
            if seg.iter().copied().any(Self::is_raw_meta) {
                seen_meta = true;
            } else if !seen_meta && !seg.is_empty() {
                let text = Self::text(seg);
                if text != "." {
                    literal_prefix.push(text);
                }
            }
        }
        None
    }

    fn is_tokens_segment(part: &[Self]) -> bool {
        if part.is_empty() || matches!(part, [Self::Raw(b'*')] | [Self::Raw(b'*'), Self::Raw(b'*')])
        {
            return false;
        }
        let mut trimmed = part;
        while let [Self::Raw(b'*'), rest @ ..] = trimmed {
            trimmed = rest;
        }
        if trimmed.is_empty() {
            return false;
        }
        Self::glob_atoms_match(part, b"tokens", true)
            || Self::glob_atoms_match_prefix(trimmed, b"tokens", true)
    }

    fn split_segments(atoms: &[Self], mode: SplitMode) -> Vec<&[Self]> {
        match mode {
            SplitMode::SlashOnly => atoms.split(|atom| atom.byte() == b'/').collect(),
            SplitMode::SlashAndBackslash => atoms
                .split(|atom| matches!(atom.byte(), b'/' | b'\\'))
                .collect(),
            SplitMode::BracketAwareBackslash {
                allow_posix,
                escape_backslash,
            } => Self::split_segments_bracket_aware(atoms, allow_posix, escape_backslash),
        }
    }

    fn split_segments_bracket_aware(
        atoms: &[Self],
        allow_posix: bool,
        escape_backslash: bool,
    ) -> Vec<&[Self]> {
        let mut out = Vec::new();
        let mut seg_start = 0;
        let mut i = 0;
        while i < atoms.len() {
            let byte = atoms[i].byte();
            if byte == b'/' {
                out.push(&atoms[seg_start..i]);
                i += 1;
                seg_start = i;
                continue;
            }
            if atoms[i] == Self::Raw(b'[') {
                if let Some(close) =
                    Self::find_bracket_close(atoms, i, allow_posix, escape_backslash)
                {
                    i = close + 1;
                    continue;
                }
            }
            if byte == b'\\' {
                out.push(&atoms[seg_start..i]);
                i += 1;
                seg_start = i;
                continue;
            }
            i += 1;
        }
        out.push(&atoms[seg_start..]);
        out
    }

    fn find_bracket_close(
        atoms: &[Self],
        open: usize,
        allow_posix: bool,
        escape_backslash: bool,
    ) -> Option<usize> {
        let start = match atoms.get(open + 1) {
            Some(Self::Raw(b'!' | b'^')) => open + 2,
            _ => open + 1,
        };
        let mut j = start;
        while j < atoms.len() {
            if atoms[j].byte() == b'/' {
                return None;
            }
            if atoms[j] == Self::Raw(b']') && j > start {
                return Some(j);
            }
            if escape_backslash && atoms[j] == Self::Raw(b'\\') {
                if let Some(next) = atoms.get(j + 1) {
                    if next.byte() == b'/' {
                        return None;
                    }
                    j += 2;
                    continue;
                }
            }
            if allow_posix && atoms[j] == Self::Raw(b'[') {
                if let Some(&Self::Raw(delim @ (b':' | b'=' | b'.'))) = atoms.get(j + 1) {
                    if let Some(rel) = Self::find_posix_expr_end(&atoms[j + 2..], delim) {
                        j += 2 + rel + 2;
                        continue;
                    }
                }
            }
            j += 1;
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
        Self::match_atoms(pat, target, case_insensitive, false)
    }

    fn glob_atoms_match_prefix(pat: &[Self], target: &[u8], case_insensitive: bool) -> bool {
        Self::match_atoms(pat, target, case_insensitive, true)
    }

    fn match_atoms(pat: &[Self], target: &[u8], case_insensitive: bool, prefix: bool) -> bool {
        if prefix && target.is_empty() {
            return true;
        }
        match pat {
            [] => target.is_empty(),
            [Self::Raw(b'*'), Self::Raw(b'*'), ..] => {
                Self::match_atoms(&pat[1..], target, case_insensitive, prefix)
            }
            [Self::Raw(b'*'), rest @ ..] => {
                Self::match_atoms(rest, target, case_insensitive, prefix)
                    || (!target.is_empty()
                        && Self::match_atoms(pat, &target[1..], case_insensitive, prefix))
            }
            [Self::Raw(b'?'), rest @ ..] => {
                !target.is_empty()
                    && Self::match_atoms(rest, &target[1..], case_insensitive, prefix)
            }
            [Self::Raw(b'['), rest @ ..] => {
                let Some((&ch, tail)) = target.split_first() else {
                    return false;
                };
                let escape_modes: &[bool] = if rest.contains(&Self::Raw(b'\\')) {
                    &[false, true]
                } else {
                    &[false]
                };
                let mut any_closed = false;
                for &allow_posix in &[true, false] {
                    for &escape_backslash in escape_modes {
                        if let Some((hit, after)) = Self::bracket_matches(
                            rest,
                            ch,
                            case_insensitive,
                            allow_posix,
                            escape_backslash,
                        ) {
                            any_closed = true;
                            if hit && Self::match_atoms(after, tail, case_insensitive, prefix) {
                                return true;
                            }
                        }
                    }
                }
                !any_closed
                    && Self::byte_matches(b'[', ch, case_insensitive)
                    && Self::match_atoms(rest, tail, case_insensitive, prefix)
            }
            [atom, rest @ ..] => matches!(
                target.split_first(),
                Some((&ch, tail))
                    if Self::byte_matches(atom.byte(), ch, case_insensitive)
                        && Self::match_atoms(rest, tail, case_insensitive, prefix)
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

    fn bracket_matches(
        atoms: &[Self],
        ch: u8,
        case_insensitive: bool,
        allow_posix: bool,
        escape_backslash: bool,
    ) -> Option<(bool, &[Self])> {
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
            if atoms[i].byte() == b'/' {
                return None;
            }
            if let Some((lo, lo_len)) =
                Self::bracket_endpoint(&atoms[i..], allow_posix, escape_backslash)
            {
                let dash = i + lo_len;
                if atoms.get(dash) == Some(&Self::Raw(b'-'))
                    && atoms
                        .get(dash + 1)
                        .is_some_and(|next| *next != Self::Raw(b']') && next.byte() != b'/')
                {
                    if let Some((hi, hi_len)) =
                        Self::bracket_endpoint(&atoms[dash + 1..], allow_posix, escape_backslash)
                    {
                        let range = lo..=hi;
                        if range.contains(&ch)
                            || (case_insensitive
                                && (range.contains(&ch.to_ascii_lowercase())
                                    || range.contains(&ch.to_ascii_uppercase())))
                        {
                            hit = true;
                        }
                        i = dash + 1 + hi_len;
                        continue;
                    }
                }
                if Self::byte_matches(lo, ch, case_insensitive) {
                    hit = true;
                }
                i += lo_len;
                continue;
            }
            if allow_posix && atoms[i] == Self::Raw(b'[') {
                if let Some(&Self::Raw(delim @ (b':' | b'=' | b'.'))) = atoms.get(i + 1) {
                    if let Some(rel) = Self::find_posix_expr_end(&atoms[i + 2..], delim) {
                        let inner = &atoms[i + 2..i + 2 + rel];
                        let matched = if delim == b':' {
                            let class: Vec<u8> = inner.iter().copied().map(Self::byte).collect();
                            Self::posix_class_matches(&class, ch, case_insensitive)
                        } else {
                            Self::posix_symbol_matches(inner, ch, case_insensitive, negated)
                        };
                        if matched {
                            hit = true;
                        }
                        i += 2 + rel + 2;
                        continue;
                    }
                }
            }
            if Self::byte_matches(atoms[i].byte(), ch, case_insensitive) {
                hit = true;
            }
            i += 1;
        }
        None
    }

    fn bracket_endpoint(
        atoms: &[Self],
        allow_posix: bool,
        escape_backslash: bool,
    ) -> Option<(u8, usize)> {
        if escape_backslash && atoms.first() == Some(&Self::Raw(b'\\')) {
            if let Some(next) = atoms.get(1) {
                if next.byte() == b'/' {
                    return None;
                }
                return Some((next.byte(), 2));
            }
        }
        if allow_posix && atoms.first() == Some(&Self::Raw(b'[')) {
            if let Some(&Self::Raw(delim @ (b':' | b'=' | b'.'))) = atoms.get(1) {
                if let Some(rel) = Self::find_posix_expr_end(&atoms[2..], delim) {
                    if delim == b'.' && rel == 1 {
                        return Some((atoms[2].byte(), 5));
                    }
                    return None;
                }
            }
        }
        atoms.first().map(|atom| (atom.byte(), 1))
    }

    fn find_posix_expr_end(atoms: &[Self], delim: u8) -> Option<usize> {
        for (idx, pair) in atoms.windows(2).enumerate() {
            if pair[0].byte() == b'/' {
                return None;
            }
            if pair == [Self::Raw(delim), Self::Raw(b']')] {
                return (idx > 0).then_some(idx);
            }
        }
        None
    }

    fn posix_symbol_matches(inner: &[Self], ch: u8, case_insensitive: bool, negated: bool) -> bool {
        match inner {
            [] => false,
            [atom] => Self::byte_matches(atom.byte(), ch, case_insensitive),
            _ => !negated,
        }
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
