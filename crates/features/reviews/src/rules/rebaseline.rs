use prw_types::PrNumber;

pub struct RebaselineRule;

impl RebaselineRule {
    pub fn moved_line(repo_name: &str, number: PrNumber, locked: &str, now: &str) -> String {
        format!(
            "the head moved to {now}: stop reading and end this pass now with `pr-watch review end-pass {repo_name} {number} \
             --head {locked} --no-mark`; the next pass reads the new head\n"
        )
    }

    pub fn not_compared(why: &str) -> String {
        format!("after the rebase: not compared ({why})\n")
    }

    pub fn format_pairs(pairs: &[(char, String)]) -> String {
        if pairs.is_empty() {
            return Self::not_compared("no commits to compare");
        }
        if pairs.iter().all(|(mark, _)| *mark == '=') {
            Self::lines("after the rebase: no patch changed", pairs, |_| true)
        } else {
            Self::lines("after the rebase: these patches changed", pairs, |mark| {
                mark != '='
            })
        }
    }

    fn lines(head: &str, pairs: &[(char, String)], show: impl Fn(char) -> bool) -> String {
        let mut out = format!("{head}\n");
        for (_, line) in pairs.iter().filter(|(mark, _)| show(*mark)) {
            out.push_str("  ");
            out.push_str(line);
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/rebaseline.rs"]
mod tests;
