//! The two grey texts of a ticket that waits for PR Watch: "Queued · 1st" on a ticket Plan by itself starts next (the
//! 2nd, 3rd and on behind it), and "Builds by itself · waiting since 20:31" on a ready plan Build by itself takes.
use prw_core::clock;
use serde_json::{json, Value};

/// 1 → "1st", 2 → "2nd", 11 → "11th", 22 → "22nd".
pub(crate) fn ordinal(n: usize) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// The row's words for the ticket at `place` (from 1) in the line Plan by itself starts from; `most`: Sessions at once.
pub fn queued(place: usize, most: usize) -> Value {
    json!({"kind": "queued", "tone": "", "text": format!("Queued · {}", ordinal(place)),
        "title": format!("PR Watch plans it when a session is free (Sessions at once: {most})")})
}

/// The step's words for a plan that was ready at `since` (seconds) while Build by itself is on, in local time.
pub fn builds_by_itself(since: i64) -> String {
    let minutes = clock::local_minutes(since);
    format!(
        "Builds by itself · waiting since {:02}:{:02}",
        minutes / 60,
        minutes % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ordinals_read_as_people_say_them() {
        let said: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111]
            .into_iter()
            .map(ordinal)
            .collect();
        assert_eq!(
            said,
            [
                "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "101st",
                "111th"
            ]
        );
    }
}
