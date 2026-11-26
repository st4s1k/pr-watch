use crate::reader::parts::{built_words, head_of, part_said, part_title, parts_of};
use crate::whatsnew::PARTS;

pub struct PartSubject;

impl PartSubject {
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
