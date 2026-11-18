//! What a pass for news is told: the lines `start-pass` prints and the line the log keeps when the pass is queued.
use prw_pr::picture::Told;

/// The most new words `start-pass` lists; the rest is "and N more".
const MOST: usize = 10;

pub(crate) struct NewsLines<'a>(pub &'a Told);

impl NewsLines<'_> {
    /// `orders#201 queued for news, ann <time>, bob resolved a thread, mark <time>`.
    pub fn queued(&self, key: &str) -> String {
        let told = self.0;
        let who: Vec<String> = told
            .names()
            .into_iter()
            .map(|by| match told.said.iter().rfind(|said| said.by == by) {
                Some(said) => format!("{by} {}", said.at),
                None => format!("{by} resolved a thread"),
            })
            .collect();
        format!(
            "{key} queued for news, {}, mark {}",
            who.join(", "),
            told.since.at
        )
    }

    /// `since:` and one `new:` line per word, oldest first, the resolved threads after them; at most `MOST`.
    pub fn printed(&self) -> String {
        let told = self.0;
        let words = told
            .said
            .iter()
            .map(|said| format!("new: {}, {}, {}, {}", said.by, said.kind, said.at, said.url));
        let threads = told.resolved.iter().map(|one| {
            let first = one.text.lines().next().unwrap_or("");
            let first: String = first.chars().take(80).collect();
            format!("new: {}, resolved thread, \"{first}\", {}", one.by, one.url)
        });
        let all: Vec<String> = words.chain(threads).collect();
        let mut out = format!(
            "since: {} reviewed at {}\n",
            &told.since.head[..told.since.head.len().min(7)],
            told.since.at
        );
        for line in all.iter().take(MOST) {
            out.push_str(line);
            out.push('\n');
        }
        if all.len() > MOST {
            out.push_str(&format!("and {} more\n", all.len() - MOST));
        }
        out
    }
}
