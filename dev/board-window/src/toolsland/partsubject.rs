// A part's commit message, set by the runner (the maintainer's pick, 2026-11-14, [add-builder-missing-3]): the subject
// "<title before its colon>, part N: <what>" which the Parts list reads, and "Part N of M." first in the body, which the update
// note reads. The words come from the item's "Part N built" line in the text the build wrote. Pure: the world reads and amends.
use crate::reader::parts::{built_words, head_of, part_said, part_title, parts_of};
use crate::whatsnew::PARTS;

/// A part's commit message
pub struct PartSubject;

impl PartSubject {
    /// The commit message `msg` as the runner sets it for the new item text `md`; none when it already is so, or the text has no
    /// part built with a total and words (the session's own message stays)
    pub fn part_message(msg: &str, md: &str) -> Option<String> {
        let parts = parts_of(md)?;
        let (n, total) = (parts.built, parts.total?);
        let words = built_words(md, n)?;
        let (subject, body) = msg.split_once('\n').unwrap_or((msg, ""));
        let head = part_said(subject).map_or_else(|| head_of(subject), |(head, _, _)| head);
        let said = format!("Part {n} of {total}.");
        let body = body.trim_start();
        let body = match PARTS.find(body) {
            Some(m) => format!("{said}{}", &body[m.end()..]),
            None => format!("{said}\n\n{body}"),
        };
        let new = format!(
            "{}\n\n{}",
            part_title(&head, n, None, &words),
            body.trim_end()
        );
        (new != msg.trim_end()).then_some(new)
    }
}
