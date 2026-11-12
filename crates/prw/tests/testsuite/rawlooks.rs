//! The CSS reading behind `page_rules.rs`'s look guards (DECISIONS, "Sizes, colours and spacing come only from shared
//! tokens"). It was the old `tests/rawlooks.py`. Each function reads a text and counts or names what it writes raw:
//! sizes, colours, corners, tints, spacing, a row's state look, a button's look, a cut box.
//! The `regex` crate has no look-behind: "not after a word or a dash" is written `(?:^|[^-\w])`.
use regex::Regex;
use std::sync::LazyLock;

/// A regex built once, on first use.
macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
    };
}

re!(COMMENT, r"(?s)/\*.*?\*/");
re!(RULE, r"([^{}]+)\{([^{}]*)\}");
re!(STYLE, r"(?s)<style>(.*?)</style>");
re!(
    SIZE,
    r#"(?i)(?:^|\W)(?:--[\w-]*size|font-size)\s*[:=]\s*["']?\s*\.?\d[\d.]*(?:px|em|rem|pt)?\b|(?:^|[^-\w])font\s*:[^;{}"`]*?\.?\d[\d.]*(?:px|em|rem|pt)\b|\bfontSize\s*:\s*\d"#
);
re!(
    TEXT,
    r"(?i)(?:^|[^-\w])color\s*:\s*(?:#[0-9a-f]{3,8}\b|(?:rgba?|hsla?)\(|(?:white|black|red|green|blue|gr[ae]y|orange|yellow|purple|pink|silver|navy|teal|cyan|magenta)\b)"
);
re!(SIZE_TOKEN, r"(--size-[a-z]+)\s*:");
re!(COLOUR, r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(");
re!(
    RADIUS,
    r#"(?:^|[^-\w])border(?:-[a-z]+)*-radius\s*:\s*([^;}"'`]+)|\bborderRadius\s*[:=]\s*["'`]([^"'`]+)"#
);
re!(CORNER_PART, r"var\([^)]*\)|\S+");
re!(
    ROW_CLASS,
    r"\.(?:minecard|onerow|tkrow|s2|item|card|revcard|row|mrow|tgcard|tgone|top)(?:$|[^\w-])"
);
re!(
    ROW_STATE,
    r"[:.](?:hover|hovered|lit|chosen|onround|open|opened)(?:$|[^\w-])"
);
re!(
    LOOK,
    r"(?:^|[^-\w])(?:background(?:-color|-image)?|box-shadow|border-radius)\s*:"
);
re!(BUTTON, r"^button(?:$|[^\w-])|\.[\w-]*btn(?:$|[^\w-])");
re!(
    BUTTON_LOOK,
    r"(?:^|[^-\w])(?:color|background(?:-[a-z]+)*|border(?:-[a-z]+)*|padding(?:-[a-z]+)*|height|min-height)\s*:"
);
re!(
    SPACING,
    r#"(?:^|[^-\w])((?:padding|margin)(?:-[a-z]+)*|(?:row-|column-)?gap)\s*:\s*([^;}"'`]+)"#
);
re!(
    RAW_PX,
    r"(?:^|[^\w.-])(?:0*[1-9]\d*(?:\.\d+)?px|0*\.\d*[1-9]\d*px)"
);
re!(
    CUT,
    r"(?:^|[^-\w])(?:max-height|overflow|(?:-webkit-)?mask(?:-[a-z]+)*)\s*:"
);
re!(WRAPPER, r":(?:is|where|has)\(");
re!(COMMA, r",\s*");
re!(BETWEEN, r"[\s>+~]+");

const KEPT_CORNERS: [&str; 7] = ["0", "0px", "50%", "999px", "inherit", "initial", "unset"];

/// `text` without its `/* … */` comments.
pub fn strip(text: &str) -> String {
    COMMENT.replace_all(text, "").into_owned()
}

/// The `<style>…</style>` bodies of a page, joined.
pub fn style_of(html: &str) -> String {
    let bodies: Vec<&str> = STYLE
        .captures_iter(html)
        .map(|found| found.get(1).unwrap().as_str())
        .collect();
    bodies.join("\n")
}

/// (selectors, body) of each innermost rule of `css`, the comments left out.
fn rules(css: &str) -> Vec<(String, String)> {
    RULE.captures_iter(&strip(css))
        .map(|rule| (rule[1].to_string(), rule[2].to_string()))
        .collect()
}

/// What `raw` finds in `text`, each without the character before it that the regex took.
fn written(raw: &Regex, text: &str) -> Vec<String> {
    let before = |c: char| !c.is_alphanumeric() && c != '-' && c != '_';
    raw.find_iter(text)
        .map(|found| found.as_str().trim_start_matches(before).to_string())
        .collect()
}

/// The raw font sizes `text` writes: `font-size`, `font:` with a size, `fontSize:`, a `--…size:` number.
pub fn sizes(text: &str) -> Vec<String> {
    written(&SIZE, text)
}

/// The raw text colours `text` writes: `color:` with a hex, `rgb(`, `hsl(` or a named colour.
pub fn text_colours(text: &str) -> Vec<String> {
    written(&TEXT, text)
}

/// What is wrong with the `--size-…` tokens of `tokens` (the text of tokens.css): one defined twice, one that
/// `page` (the page's own files, joined) never uses, or none at all.
pub fn size_token_faults(tokens: &str, page: &str) -> Vec<String> {
    let names: Vec<&str> = SIZE_TOKEN
        .captures_iter(tokens)
        .map(|found| found.get(1).unwrap().as_str())
        .collect();
    let mut faults = Vec::new();
    if names.is_empty() {
        faults.push("tokens.css names no --size- token".to_string());
    }
    for (at, name) in names.iter().enumerate() {
        if names[..at].contains(name) {
            faults.push(format!("{name} is defined twice: once only"));
        } else if !page.contains(name) {
            faults.push(format!(
                "{name} is used nowhere in the page: use it or drop it"
            ));
        }
    }
    faults
}

/// How many colour values the rules of `css` write, a theme's own rules (`:root[data-theme=…]`) left out.
pub fn colours(css: &str) -> usize {
    rules(css)
        .iter()
        .filter(|(selectors, _)| {
            !selectors
                .split(',')
                .all(|name| name.trim().starts_with(":root[data-theme"))
        })
        .map(|(_, body)| COLOUR.find_iter(body).count())
        .sum()
}

/// How many border-radius values `text` writes that are not 0, round or only tokens (`var(--…)`).
pub fn corners(text: &str) -> usize {
    RADIUS
        .captures_iter(&strip(text))
        .filter(|found| {
            let value = found.get(1).or(found.get(2)).unwrap().as_str();
            let value = value.replace("!important", "");
            CORNER_PART.find_iter(value.trim()).any(|part| {
                !KEPT_CORNERS.contains(&part.as_str()) && !part.as_str().starts_with("var(")
            })
        })
        .count()
}

/// How many colour mixes `text` writes.
pub fn tints(text: &str) -> usize {
    strip(text).matches("color-mix(").count()
}

/// Where the bracket opened at `open` closes in `text`, if it does.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (at, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// `selector` with every `opener…)` group (balanced) cut out.
pub fn without(selector: &str, opener: &str) -> String {
    let mut selector = selector.to_string();
    while let Some(start) = selector.find(opener) {
        let end =
            closing(&selector, start + opener.len() - 1).map_or(selector.len(), |end| end + 1);
        selector.replace_range(start..end, "");
    }
    selector
}

/// `selector` with `:is(`, `:where(` and `:has(` opened up: their insides stay, joined without their commas, so a
/// state inside a list stays beside the row class it is on.
pub fn flat(selector: &str) -> String {
    let mut selector = selector.to_string();
    while let Some(wrapper) = WRAPPER.find(&selector) {
        let (start, inside) = (wrapper.start(), wrapper.end());
        let end = closing(&selector, inside - 1).unwrap_or(selector.len());
        let opened = COMMA.replace_all(&selector[inside..end], "").into_owned();
        selector.replace_range(start..(end + 1).min(selector.len()), &opened);
    }
    selector
}

/// The selectors of a list, cut at the commas that are not inside brackets.
pub fn split(selectors: &str) -> Vec<String> {
    let (mut pieces, mut depth, mut start) = (Vec::new(), 0, 0);
    for (at, byte) in selectors.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                pieces.push(selectors[start..at].to_string());
                start = at + 1;
            }
            _ => {}
        }
    }
    pieces.push(selectors[start..].to_string());
    pieces
}

/// Each selector of the rules of `css` whose body `look` finds, the `:not(…)` parts cut and the wrappers opened up,
/// that `named` accepts by its compounds (the parts between spaces and `>`, `+`, `~`).
fn selectors_with(css: &str, look: &Regex, named: impl Fn(&[&str]) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for (selectors, body) in rules(css) {
        if !look.is_match(&body) {
            continue;
        }
        for piece in split(&without(&selectors, ":not(")) {
            let piece = flat(&piece).trim().to_string();
            let compounds: Vec<&str> = BETWEEN
                .split(&piece)
                .filter(|part| !part.is_empty())
                .collect();
            if named(&compounds) {
                found.push(piece.clone());
            }
        }
    }
    found
}

/// Each rule of `css` that sets a background, shadow or corner for a row class in a state (`:hover`, `.lit`,
/// `.chosen`, `.onround`, `.open` …), by its selector. Only `ui/rowstate/` may.
pub fn row_states(css: &str) -> Vec<String> {
    selectors_with(css, &LOOK, |compounds| {
        compounds
            .iter()
            .any(|part| ROW_CLASS.is_match(part) && ROW_STATE.is_match(part))
    })
}

/// Each rule of `css` whose last compound names a button (`button`, `.linkbtn`, a class ending in btn) and that sets
/// its colour, background, border, padding or height, by its selector. Only `ui/button/` may.
pub fn buttons(css: &str) -> Vec<String> {
    selectors_with(css, &BUTTON_LOOK, |compounds| {
        compounds.last().is_some_and(|last| BUTTON.is_match(last))
    })
}

/// Each rule of `css` that sets a max-height, overflow or mask and whose selector lacks `[data-fold]`: only a box
/// foldUi.box makes may be cut, never a control that happens to carry the class `fold`.
pub fn cuts(css: &str) -> Vec<String> {
    rules(css)
        .iter()
        .filter(|(_, body)| CUT.is_match(body))
        .flat_map(|(selectors, _)| split(selectors))
        .filter(|piece| !piece.contains("[data-fold]"))
        .map(|piece| piece.trim().to_string())
        .collect()
}

/// Each padding, margin or gap (and its -top, -inline, row-gap … forms) of `css` that writes a raw px value other
/// than 0, as `name: value`.
pub fn spaces(css: &str) -> Vec<String> {
    SPACING
        .captures_iter(&strip(css))
        .filter(|found| RAW_PX.is_match(&found[2]))
        .map(|found| {
            let value: Vec<&str> = found[2].split_whitespace().collect();
            format!("{}: {}", &found[1], value.join(" "))
        })
        .collect()
}

/// Whether `css`, its comments left out, is one `@layer <layer> { … }` block.
pub fn layered(css: &str, layer: &str) -> bool {
    let text = strip(css);
    let text = text.trim();
    text.starts_with(&format!("@layer {layer} {{")) && text.ends_with('}')
}

// The planted tests: each holds a real past break and the allowed forms beside it.

#[test]
fn a_planted_raw_size_and_text_colour_are_found() {
    // fc2781abe: the ticket card's 18 and 15.5 px, and a white of its own.
    let planted = ".dialog .head h2 { font-size: 18px; margin: 0; } h2 { font-size: 15.5px } \
                   header .version .auto { color: #ffffff; } .ok { font-size: var(--size-small); color: var(--muted); \
                   background-color: #fff }";
    assert_eq!(sizes(planted), ["font-size: 18px", "font-size: 15.5px"]);
    assert_eq!(text_colours(planted), ["color: #ffffff"]);
    assert_eq!(
        sizes("body { font: 14px/1.4 var(--font-text) } term = { fontSize: 13 }").len(),
        2
    );
    assert_eq!(
        text_colours(".a { color: Red } .b { color: rgb(1, 2, 3) }").len(),
        2
    );
}

#[test]
fn a_planted_raw_corner_and_tint_are_counted() {
    // e81b58089: a list's own 8 px corner and its own lit tint.
    assert_eq!(
        corners("#actList .item { padding: 9px 4px; border-radius: 8px; }"),
        1
    );
    assert_eq!(
        tints(".card.lit { background: color-mix(in srgb, var(--blue) 6%, var(--panel)); }"),
        1
    );
    let allowed = ".a { border-radius: 6px } .b { border-radius: var(--radius-m) } .c { border-radius: 50% } \
                   .d { border-radius: 0 0 var(--x) var(--x) }";
    assert_eq!(corners(allowed), 1);
    assert_eq!(
        tints(".a { background: color-mix(in srgb, var(--blue) 8%, var(--panel)) }"),
        1
    );
    assert_eq!(
        corners(".a { border-top-left-radius: 7px } .b { border-radius: 0px }"),
        1
    );
    assert_eq!(
        corners("box.style.borderRadius = '5px'; /* border-radius: 3px */"),
        1
    );
}

#[test]
fn a_planted_row_hover_is_named() {
    // e81b58089: two lists' own hover backgrounds.
    let past = "a.item:hover { background: var(--grey-bg); } .tkrow:not(.open):hover { background: var(--wash); }";
    assert_eq!(row_states(past), ["a.item:hover", ".tkrow:hover"]);
    let planted =
        ".tkrow:hover { background: var(--tint-hover) } .tkey:hover { color: var(--text) } \
                   .minecard:not(.open, .lit) > .top { padding: 4px }";
    assert_eq!(row_states(planted), [".tkrow:hover"]);
    let wrapped =
        ".tkrow:is(.x, :hover), .tkrow:where(:focus-visible, :hover), .s2.open { background: red }";
    assert_eq!(
        row_states(wrapped),
        [".tkrow.x:hover", ".tkrow:focus-visible:hover", ".s2.open"]
    );
}

#[test]
fn a_planted_button_look_is_named() {
    // c206cc8f4: a card's own small button padding, and Move's outline.
    let past = ".tkact button.small { padding: 2px 12px; } .s2act button.small { border: 1px solid var(--line); }";
    assert_eq!(
        buttons(past),
        [".tkact button.small", ".s2act button.small"]
    );
    let planted = ".x button.small { padding: 2px } .y button { margin: 0 } .z .linkbtn:hover { color: var(--blue) } \
                   .w .cht-btn { height: 3px }";
    assert_eq!(
        buttons(planted),
        [".x button.small", ".z .linkbtn:hover", ".w .cht-btn"]
    );
}

#[test]
fn a_planted_raw_spacing_is_named() {
    let planted = ".a { margin: 7px } .b { padding: 0 var(--space-m) } .c { gap: 0; margin-top: 0px } \
                   .d { padding-inline: 2px 4px; row-gap: 1px } .e { max-width: 9px; margin: auto } /* margin: 5px */";
    assert_eq!(
        spaces(planted),
        ["margin: 7px", "padding-inline: 2px 4px", "row-gap: 1px"]
    );
}

#[test]
fn a_planted_fold_cut_is_named() {
    let planted = ".fold { mask-image: linear-gradient(black, transparent) } \
                   [data-fold].fold { max-height: 9em; overflow: hidden }";
    assert_eq!(cuts(planted), [".fold"]);
}

#[test]
fn a_planted_colour_token_and_layer_break_are_found() {
    let tokens =
        ":root { --size-body: 14px; --size-small: 12px; --size-body: 15px; --size-lost: 9px }";
    let page = "h1 { font-size: var(--size-body) } .hint { font-size: var(--size-small) }";
    assert_eq!(
        size_token_faults(tokens, page),
        [
            "--size-body is defined twice: once only",
            "--size-lost is used nowhere in the page: use it or drop it"
        ]
    );
    assert_eq!(
        size_token_faults(":root { --size-body: 14px }", page),
        [""; 0]
    );
    assert_eq!(size_token_faults(":root { --pad: 4px }", page).len(), 1);
    assert_eq!(
        flat(".a:is(.b, .é"),
        ".a.b.é",
        "a bracket left open, by a letter of two bytes"
    );
    assert_eq!(without(".a:not(.é", ":not("), ".a");
    let common = "h1 { color: var(--title) } :root[data-theme=\"x\"] { --panel: #123456 }";
    assert_eq!(colours(common), 0);
    assert_eq!(
        colours(&format!(
            "{common} .new {{ outline-color: #abc }} /* #def */"
        )),
        1
    );
    assert!(layered(
        "/* a part */\n@layer components {\n  .a { margin: 0 }\n}\n",
        "components"
    ));
    assert!(!layered(".a { margin: 0 }", "components"));
    assert!(!layered("@layer components { .a { margin: 0 } }", "base"));
    assert_eq!(style_of("<style>a</style><p></p><style>b</style>"), "a\nb");
}
