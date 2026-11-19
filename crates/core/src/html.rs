//! Text that goes into a page's markup.

pub struct Html;

impl Html {
    /// `text` safe inside an element or a quoted attribute.
    pub fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#x27;")
    }
}
