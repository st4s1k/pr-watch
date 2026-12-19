use prw_core::githost::Edit;
use prw_core::session::Kind;
use prw_pr::prchange::Reviewers;
use prw_types::binary::Binary;
use prw_types::failure::{refused, usage, Failure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskerKind {
    Ours(Kind),
    Yours,
    Chat,
}

pub struct EditPlan {
    pub host_edit: Edit,
    pub chat_base: Option<String>,
    pub closes_findings: bool,
}

pub struct PrEditRule;

impl PrEditRule {
    pub fn no_base(asker: AskerKind) -> Option<&'static str> {
        match asker {
            AskerKind::Ours(Kind::Fix) => Some("a fix session never sets the base"),
            AskerKind::Ours(_) | AskerKind::Chat => None,
            AskerKind::Yours => Some("only PR Watch's build session sets the base"),
        }
    }

    pub fn closes_findings(asker: AskerKind) -> bool {
        !matches!(asker, AskerKind::Ours(kind) if kind != Kind::Fix)
    }

    pub fn first_difference(file: &str, shown: &str) -> Option<usize> {
        let lines = |text: &str| -> Vec<String> {
            text.trim_end()
                .lines()
                .map(|line| line.trim_end_matches('\r').to_string())
                .collect()
        };
        let (want, got) = (lines(file), lines(shown));
        (0..want.len().max(got.len()))
            .find(|at| want.get(*at) != got.get(*at))
            .map(|at| at + 1)
    }

    pub fn named(edit: &Edit, reviewers: &Reviewers) -> String {
        [
            ("title", edit.title.is_some()),
            ("description", edit.body_file.is_some()),
            ("base", edit.base.is_some()),
            ("reviewers", !reviewers.is_empty()),
        ]
        .iter()
        .filter(|(_, asked)| *asked)
        .map(|(what, _)| *what)
        .collect::<Vec<_>>()
        .join(", ")
    }

    pub fn validate_request(edit: &Edit, reviewers: &Reviewers) -> Result<(), Failure> {
        let nothing = edit.title.is_none() && edit.body_file.is_none() && edit.base.is_none();
        if nothing && reviewers.is_empty() {
            return Err(usage(Binary::said(
                "usage: {bin} pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>] \
                 [--add-reviewer <login>] [--remove-reviewer <login>]",
            )));
        }
        Ok(())
    }

    pub fn validate_local(
        asker: AskerKind,
        edit: &Edit,
        reviewers: &Reviewers,
        body_file_exists: bool,
    ) -> Result<(), Failure> {
        if matches!(asker, AskerKind::Ours(_)) && !reviewers.is_empty() {
            return Err(refused("a work session never changes reviewers"));
        }
        if edit.base.is_some() {
            if let Some(why) = Self::no_base(asker) {
                return Err(refused(why));
            }
        }
        if edit.body_file.is_some() && !body_file_exists {
            return Err(refused("--body-file is no file"));
        }
        Ok(())
    }

    pub fn plan(
        key: &str,
        asker: AskerKind,
        edit: &Edit,
        reviewers: &Reviewers,
        body_file_exists: bool,
        merged_under: Option<u64>,
    ) -> Result<EditPlan, Failure> {
        Self::validate_local(asker, edit, reviewers, body_file_exists)?;
        if let Some(base) = edit.base.as_deref() {
            if matches!(asker, AskerKind::Ours(_)) {
                if let Some(number) = merged_under {
                    return Err(refused(format!(
                        "#{number} merged: Auto-rebase sets the base of {key}, you do not ({base} was asked)"
                    )));
                }
            }
        }
        let is_chat = asker == AskerKind::Chat;
        Ok(EditPlan {
            host_edit: Edit {
                base: edit.base.clone().filter(|_| !is_chat),
                ..edit.clone()
            },
            chat_base: edit.base.clone().filter(|_| is_chat),
            closes_findings: Self::closes_findings(asker),
        })
    }

    pub fn written_line(key: &str, file_body: Option<&str>, shown_body: Option<&str>) -> String {
        let differs = file_body
            .zip(shown_body)
            .and_then(|(file, shown)| Self::first_difference(file, shown));
        match differs {
            Some(line) => format!(
                "{key} edited, the description on GitHub differs from your file at line {line}\n"
            ),
            None => format!("{key} edited\n"),
        }
    }
}

#[cfg(test)]
#[path = "tests/predit.rs"]
mod tests;
