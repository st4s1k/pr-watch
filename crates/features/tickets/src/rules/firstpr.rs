use prw_types::prkey::PrKey;
use prw_types::{settings, RepoName};

#[derive(Debug, PartialEq, Eq)]
pub enum InputRefusal {
    WrongStep { key: String, step: String },
    EmptyTitle,
}

impl InputRefusal {
    pub fn message(&self) -> String {
        match self {
            InputRefusal::WrongStep { key, step } => {
                format!("{key} is in {step}: say `ticket-workflow step {key} test` first")
            }
            InputRefusal::EmptyTitle => "the PR needs a title: --title \"<summary>\"".into(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum BaseRefusal {
    NotOnOrigin { base: String, base_file: String },
    BaseMerged { base: String, base_file: String },
    NothingStaged { folder: String },
}

impl BaseRefusal {
    pub fn message(&self) -> String {
        match self {
            BaseRefusal::NotOnOrigin { base, base_file } => format!(
                "the base {base} is not on origin. Change {base_file}'s `Base:` line to main and say the word again."
            ),
            BaseRefusal::BaseMerged { base, base_file } => format!(
                "the base {base} has a merged PR. Change {base_file}'s `Base:` line to main and say the word again."
            ),
            BaseRefusal::NothingStaged { folder } => {
                format!("nothing is staged in {folder}: `git add` the change first")
            }
        }
    }
}

pub struct FirstPrPlan;

impl FirstPrPlan {
    pub fn parse_base(plan: &str) -> Option<String> {
        let line = plan
            .lines()
            .find_map(|line| line.trim().strip_prefix("Base:"))?;
        let word = line
            .split(|c: char| c.is_whitespace() || c == ',')
            .find(|word| !word.is_empty())?
            .trim_matches(['`', '"', '\'', '.', ';', ':']);
        Some(word.strip_prefix("origin/").unwrap_or(word).to_string())
    }

    pub fn base_file(repo: Option<&RepoName>) -> String {
        match repo {
            Some(repo) => format!("notes-{repo}.md"),
            None => "plan.md".into(),
        }
    }

    pub fn titled(key: &str, title: &str) -> String {
        if title.to_lowercase().contains(&key.to_lowercase()) {
            title.trim().to_string()
        } else {
            format!("[{key}] {}", title.trim())
        }
    }

    pub fn pr_key(repo: &str, address: &str) -> Option<String> {
        let (_, number) = settings::Repo::pull_of(address)?;
        Some(
            repo.parse()
                .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
                .to_string(),
        )
    }

    pub fn validate_inputs(
        key: &str,
        part: bool,
        step: Option<&str>,
        title: &str,
    ) -> Result<(), InputRefusal> {
        if !part && !matches!(step, Some("pr" | "test")) {
            return Err(InputRefusal::WrongStep {
                key: key.to_string(),
                step: step.unwrap_or("no step").to_string(),
            });
        }
        if title.trim().is_empty() {
            return Err(InputRefusal::EmptyTitle);
        }
        Ok(())
    }

    pub fn check_base(
        base_on_origin: bool,
        base_is_default: bool,
        base_merged: bool,
        base: &str,
        base_file: &str,
    ) -> Result<(), BaseRefusal> {
        if !base_on_origin {
            return Err(BaseRefusal::NotOnOrigin {
                base: base.to_string(),
                base_file: base_file.to_string(),
            });
        }
        if !base_is_default && base_merged {
            return Err(BaseRefusal::BaseMerged {
                base: base.to_string(),
                base_file: base_file.to_string(),
            });
        }
        Ok(())
    }

    pub fn check_changes(staged: bool, count_ahead: u32, folder: &str) -> Result<(), BaseRefusal> {
        if !staged && count_ahead == 0 {
            return Err(BaseRefusal::NothingStaged {
                folder: folder.to_string(),
            });
        }
        Ok(())
    }

    pub fn early_open_at_pr(
        key: &str,
        part: bool,
        step: Option<&str>,
        pr: Option<&str>,
    ) -> Option<String> {
        (!part && step == Some("pr"))
            .then_some(pr)
            .flatten()
            .map(|pr| format!("{key}: {pr} is open, no second PR"))
    }

    pub fn should_claim_open_pr(part: bool, step: Option<&str>) -> bool {
        part || step == Some("pr")
    }

    pub fn should_advance_pr(part: bool, step: Option<&str>) -> bool {
        !part && step != Some("pr")
    }
}

#[cfg(test)]
#[path = "tests/firstpr.rs"]
mod tests;
