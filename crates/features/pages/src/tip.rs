//! The "?" after a name and its tooltip, as one piece Settings and the first run share: the explaining line's words, a
//! More link at their end when the docs are known. A template calls `tip(words, docs, page)`; `static/tip.js` places it
//! and opens it on a tap, `templates/help.css` draws it.
use minijinja::Value;

/// The markup of one "?" for `words`. `docs` is where the docs are read (empty: no More link), `page` the folder of
/// the docs page the words belong to, like `configuration/general`.
pub fn tip(words: &str, docs: &str, page: &str) -> Value {
    let more = if docs.is_empty() || page.is_empty() {
        String::new()
    } else {
        format!(
            " <a class=\"more\" href=\"{}/{page}/README.md\" target=\"_blank\" rel=\"noopener\">More</a>",
            escape(docs)
        )
    };
    Value::from_safe_string(format!(
        "<span class=\"swhelp\" tabindex=\"0\" role=\"button\" aria-label=\"What it does\">?<span class=\"tip\">{}{more}</span></span>",
        escape(words)
    ))
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
