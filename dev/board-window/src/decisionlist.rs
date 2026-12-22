use std::path::Path;

const TITLES: &str = r"sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p'";
const FILE_OF_A_TITLE: &str = r#"grep -lF "<some words of the title>""#;

pub struct DecisionList;

impl DecisionList {
    pub fn titles_in(folder: &Path) -> String {
        format!("{TITLES} {}", folder.join("DECISIONS.md").display())
    }

    pub fn file_of_a_title_in(folder: &Path) -> String {
        format!(
            "{FILE_OF_A_TITLE} {}",
            folder.join("decisions/*.md").display()
        )
    }

    pub fn ask_in(folder: &Path) -> String {
        format!(
            "titles in force: `{}`; a title's file: `{}`",
            Self::titles_in(folder),
            Self::file_of_a_title_in(folder)
        )
    }

    pub fn titles_on_main(repo: &Path) -> String {
        format!(
            "git -C {} show origin/main:DECISIONS.md | {TITLES}",
            repo.display()
        )
    }

    pub fn file_of_a_title_on_main(repo: &Path) -> String {
        format!(
            "git -C {} {FILE_OF_A_TITLE} origin/main -- decisions/",
            repo.display()
        )
    }

    pub fn ask_on_main(repo: &Path) -> String {
        format!(
            "{} lists the titles in force; {} names a title's file, open the ones an item touches",
            Self::titles_on_main(repo),
            Self::file_of_a_title_on_main(repo)
        )
    }
}
