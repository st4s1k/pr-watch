use prw_answers::queue::{QueueAnswer, QueueMark};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;

pub struct CardWaits<'a>(pub &'a Result<QueueAnswer, Failure>);

impl CardWaits<'_> {
    fn lines(queue: &QueueAnswer, key: &str) -> Vec<String> {
        let waiting = queue
            .queues
            .iter()
            .flat_map(|one| &one.rows)
            .find(|row| row.key == key && row.mark != QueueMark::Running);
        let Some(row) = waiting else {
            return Vec::new();
        };
        let notes = queue.notes.iter().map(|note| format!("  {note}"));
        std::iter::once(format!("review waits: {}", row.why))
            .chain(notes)
            .collect()
    }

    pub fn text(&self, pr: &PrKey) -> String {
        let lines = match self.0 {
            Ok(queue) => Self::lines(queue, &pr.to_string()),
            Err(why) => vec![format!("review waits: not read: {}", why.line)],
        };
        lines.iter().fold(String::new(), |mut out, line| {
            out.push_str(line);
            out.push('\n');
            out
        })
    }
}
