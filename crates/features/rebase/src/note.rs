use prw_push::rangediff::Compared;

use crate::rebase::Rebase;

const FILES: usize = 5;

pub const MARKER: &str = "<!-- pr-watch:rebase -->";

pub enum Why {
    Main,
    Merged(prw_types::PrNumber),
    Squashed(prw_types::PrNumber),
    Moved(prw_types::PrNumber),
}

impl Why {
    pub fn words(&self, base: &str, onto: &str, was: &str, now: &str) -> String {
        let (onto, was, now) = (Rebase::short(onto), Rebase::short(was), Rebase::short(now));
        match self {
            Why::Merged(number) | Why::Squashed(number) => {
                format!("#{number} merged; rebased on {base} `{onto}`: new head {now} (was {was}).")
            }
            Why::Moved(number) => {
                format!("Rebased on #{number} `{onto}`: new head {now} (was {was}).")
            }
            Why::Main => format!("Rebased on {base} {onto}: new head {now} (was {was})."),
        }
    }

    fn code(text: &str) -> String {
        let longest = text
            .split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or_default();
        let fence = "`".repeat(longest + 1);
        if longest == 0 {
            format!("{fence}{text}{fence}")
        } else {
            format!("{fence} {text} {fence}")
        }
    }

    pub fn patches(&self, compared: &Compared) -> String {
        match (compared.same, compared.files.as_slice()) {
            (Some(true), _) if matches!(self, Why::Main) => {
                "The changes are the same; only the base moved.".into()
            }
            (Some(true), _) => "This PR's diff is unchanged.".into(),
            (None, _) => "The changes could not be compared with the ones before the rebase: \
                worth a second look."
                .into(),
            (Some(false), []) => "The rebase changed the patches: worth a second look.".into(),
            (Some(false), files) => {
                let named: Vec<String> = files
                    .iter()
                    .take(FILES)
                    .map(|file| Self::code(file))
                    .collect();
                let more = files.len().saturating_sub(FILES);
                let more = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                format!(
                    "The rebase changed the patches in {}{more}: worth a second look.",
                    named.join(", ")
                )
            }
        }
    }

    pub fn session_line(
        &self,
        key: &str,
        base: &str,
        onto: &str,
        now: &str,
        compared: &Compared,
    ) -> String {
        let (onto, now) = (Rebase::short(onto), Rebase::short(now));
        let moved = match self {
            Why::Merged(number) => {
                format!("#{number} merged: base set to {base}, rebased onto {onto}")
            }
            Why::Squashed(number) => format!("#{number} merged: rebased onto {base} {onto}"),
            Why::Moved(number) => format!("rebased onto #{number} {onto}"),
            Why::Main => format!("rebased onto {base} {onto}"),
        };
        let patches = match (compared.same, compared.files.as_slice()) {
            (Some(true), _) => "patches unchanged".to_string(),
            (None, _) => "patches not compared".to_string(),
            (Some(false), []) => "patches changed".to_string(),
            (Some(false), files) => format!("patches changed in {}", files.join(", ")),
        };
        format!("PR Watch: {key} {moved}, new head {now}, {patches}")
    }

    pub fn text(words: &str, patches: &str, check: &str) -> String {
        let after = if check.is_empty() {
            String::new()
        } else {
            format!("\n{} passed after the rebase.", Self::code(check))
        };
        format!("{MARKER}\n{words}\n{patches}{after}")
    }
}
