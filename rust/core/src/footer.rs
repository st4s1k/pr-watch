//! The last line of every comment PR Watch posts on GitHub: that an AI wrote it. This is the one place that adds it;
//! it takes off the one a text already ends with first, so a body edited again still has exactly one.

/// The line under a comment, a reply, a lock, a closing comment and a note.
pub const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";
/// The line under a full review's inline comments: the author can overrule one by resolving its thread.
pub const INLINE: &str =
    "<sub>🤖 Written by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>";

/// `body` ending with `footer` once.
pub fn add(body: &str, footer: &str) -> String {
    let mut text = body.trim_end();
    while let Some(rest) = [SHORT, INLINE]
        .iter()
        .find_map(|line| text.strip_suffix(line))
    {
        text = rest.trim_end();
    }
    if text.is_empty() {
        footer.to_string()
    } else {
        format!("{text}\n\n{footer}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_footer_however_often_it_is_added() {
        let once = add("Rename this.", INLINE);
        assert_eq!(add(&once, INLINE), once);
        assert_eq!(add(&once, SHORT).matches("🤖").count(), 1);
        assert!(add("", SHORT) == SHORT);
    }
}
