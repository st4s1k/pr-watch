//! The code names in a sentence of a question: a column, a table, a variable, a type. A name its writer put in
//! backticks comes first; else a word is one by its shape: `order_legs`, `marketType`, `VARCHAR(50)`, `getPrice()`. A
//! link, a ticket key and a plain word never are. `plain` marks each with backticks, `html` with `<code>`.
use prw_core::html::Html;

/// A stretch of a sentence: a code name, or the words between two.
enum Piece<'a> {
    Words(&'a str),
    Code(&'a str),
}

/// `text` with each code name in backticks, once.
pub(crate) fn plain(text: &str) -> String {
    let shown = |piece: &Piece| match piece {
        Piece::Words(words) => words.to_string(),
        Piece::Code(name) => format!("`{name}`"),
    };
    pieces(text).iter().map(shown).collect()
}

/// `text` as rich text, each code name in `<code>`.
pub(crate) fn html(text: &str) -> String {
    let shown = |piece: &Piece| match piece {
        Piece::Words(words) => Html::escape(words),
        Piece::Code(name) => format!("<code>{}</code>", Html::escape(name)),
    };
    pieces(text).iter().map(shown).collect()
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let Some(len) = rest[open + 1..].find('`') else {
            break;
        };
        guessed(&rest[..open], &mut found);
        found.push(Piece::Code(&rest[open + 1..open + 1 + len]));
        rest = &rest[open + len + 2..];
    }
    guessed(rest, &mut found);
    found
}

/// The pieces of `text` that marks no name itself, each word judged by its shape.
fn guessed<'a>(text: &'a str, found: &mut Vec<Piece<'a>>) {
    for spaced in text.split_inclusive(char::is_whitespace) {
        match name_in(spaced.trim_end()) {
            Some((from, to)) => found.extend([
                Piece::Words(&spaced[..from]),
                Piece::Code(&spaced[from..to]),
                Piece::Words(&spaced[to..]),
            ]),
            None => found.push(Piece::Words(spaced)),
        }
    }
}

/// Where the code name sits in `word`, without the sentence's marks around it: "(order_legs)," is `order_legs`.
fn name_in(word: &str) -> Option<(usize, usize)> {
    if word.contains("://") {
        return None;
    }
    let mut name = word.trim_start_matches(['(', '[', '"', '\'']);
    let from = word.len() - name.len();
    loop {
        let cut = name.trim_end_matches(['.', ',', ';', ':', '!', '?', ']', '"', '\'']);
        let cut = match cut.strip_suffix(')') {
            Some(inner) if inner.matches('(').count() < cut.matches(')').count() => inner,
            _ => cut,
        };
        if cut.len() == name.len() {
            break;
        }
        name = cut;
    }
    is_code(name).then_some((from, from + name.len()))
}

fn is_code(word: &str) -> bool {
    let call = word.strip_suffix(')').and_then(|call| call.split_once('('));
    match call {
        Some((name, sizes)) if is_type(name) => {
            !sizes.is_empty() && sizes.chars().all(|c| c.is_ascii_digit() || c == ',')
        }
        Some((name, given)) => is_name(name) && !given.contains(['(', ')']),
        None => is_name(word),
    }
}

/// `order_legs`, `orders.market_type_code` or `marketType`: a word with an underscore, or one in camel case.
fn is_name(word: &str) -> bool {
    let whole = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
    let snake = word.contains('_') && word.contains(|c: char| c.is_ascii_alphabetic());
    let camel = word.starts_with(|c: char| c.is_ascii_lowercase())
        && word.contains(|c: char| c.is_ascii_uppercase())
        && !word.contains('.');
    !word.is_empty() && word.chars().all(whole) && (snake || camel)
}

/// `VARCHAR` of `VARCHAR(50)`: capitals and digits, two or more.
fn is_type(word: &str) -> bool {
    word.len() > 1
        && word.starts_with(|c: char| c.is_ascii_uppercase())
        && word
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}
