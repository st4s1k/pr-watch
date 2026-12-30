use prw_pr::picture::Told;
use prw_types::outside::Outside;

const MOST: usize = 10;

pub(crate) struct NewsLines<'a>(pub &'a Told);

impl NewsLines<'_> {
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

    pub fn printed(&self) -> String {
        let told = self.0;
        let words = told.said.iter().map(|said| {
            format!(
                "new: {}, {}, {}, {}",
                Outside::wrap("PR author", None, &said.by),
                Outside::escape_attr(&said.kind),
                Outside::escape_attr(&said.at),
                Outside::wrap("PR url", None, &said.url)
            )
        });
        let threads = told.resolved.iter().map(|one| {
            let first = one.text.lines().next().unwrap_or("");
            let first: String = first.chars().take(80).collect();
            format!(
                "new: {}, resolved thread, {}, {}",
                Outside::wrap("PR author", None, &one.by),
                Outside::wrap("PR comment", Some(&one.by), &first),
                Outside::wrap("PR url", None, &one.url)
            )
        });
        let all: Vec<String> = words.chain(threads).collect();
        let mut out = format!(
            "since: {} reviewed at {}\n",
            told.since
                .head
                .as_ref()
                .map_or("", |head| &head.as_str()[..head.as_str().len().min(7)]),
            told.since.at
        );
        for line in all.iter().take(MOST) {
            out.push_str(line);
            out.push('\n');
        }
        if all.len() > MOST {
            let line = format!("and {} more\n", all.len() - MOST);
            out.push_str(&line);
        }
        out
    }
}
