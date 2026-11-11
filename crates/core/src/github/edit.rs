//! The write that changes a PR's title, description or base: one `gh pr edit` with only the flags named.
use super::{GithubPr, Wrote};

/// What to change: each part is changed when named.
#[derive(Default)]
pub struct Edit<'a> {
    pub title: Option<&'a str>,
    /// A file with the new description.
    pub body_file: Option<&'a str>,
    pub base: Option<&'a str>,
}

impl GithubPr<'_> {
    /// `gh pr edit <number> [--title <text>] [--body-file <file>] [--base <branch>]`.
    pub fn edit(&self, edit: &Edit) -> Wrote {
        let number = self.number.to_string();
        let mut args = vec!["pr", "edit", &number, "-R", &self.repo.repo];
        for (flag, value) in [
            ("--title", edit.title),
            ("--body-file", edit.body_file),
            ("--base", edit.base),
        ] {
            if let Some(value) = value {
                args.extend([flag, value]);
            }
        }
        self.github.write(self.repo, &args)
    }

    /// The write that moves a stranded PR onto main.
    pub fn set_base(&self, base: &str) -> Wrote {
        self.edit(&Edit {
            base: Some(base),
            ..Edit::default()
        })
    }
}
