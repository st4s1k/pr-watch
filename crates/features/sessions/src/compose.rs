use std::path::{Path, PathBuf};

use prw_core::cli::Cli;
use prw_core::session::Kind;
use prw_guard::{Frame, SkillFolder, StepKind};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::instructions::{Instructions, Pieces};
use crate::learned::LearnedRules;
use crate::seen::{Piece, Seen};
use crate::InstructionsError;

const WHOLE: &str = "# Your step's page\n\n\
This page is your step's whole set: PR Watch's start and end, then the Main, then your user's appends. \
Where two differ, the later one wins, and a repo's own come after every repo's. A prw- skill that one of \
your user's pieces names, and that this page does not hold, is left out on purpose: never load it.\n";

const LIMITS: &str = "Only PR Watch's limits stand above this page: never merge, push to main or to another \
branch than your own, or work in the person's checkout. In Jira, only a comment or a move on your own tickets. A guard refuses those commands: leave a step \
the guard refuses out, never try it.\n\n\
After the PR below yours merges, touch nothing on your PR, whatever a piece here says: no \
`ticket-workflow pr-edit --base`, no rebase, no push. PR Watch sets the base to main and moves the PR onto main \
(Auto-rebase, or your user's Rebase now), and tells you the result in one line.\n\n\
One exception, for a step that asks or waits for your user's word: where a switch of PR Watch's is on for \
that step (Build by itself, Merge, a Jira move set to by itself), the switch wins and you go on. With the \
switch off, ask with the ask command, as the Main below says. What a piece says about another session of \
your user's, their checkout, their terminal or their IDE does not apply here.\n";

const BUILD_TOP: &str = "A skill's notes file in the tickets folder (such as a WORK.md) is never written there: your $WORK/plan.md and notes.md \
stand for it. Put temporary files in your session's scratchpad, never in the ticket folder. The instructions.md and \
skills.md an older PR Watch wrote there are out of date: never read them.\n";

const MINE_MAIN: &str = "prw-ticket-workflow";
const EVERY: &str = "Every repo";
const FRAME: &str = "## PR Watch's start and end of this step\n\n";

pub struct Compose<'a> {
    pub state_dir: &'a StateDir,
    pub kind: Kind,
    pub step: StepKind,
    pub repo: &'a str,
}

impl Compose<'_> {
    pub fn write_mine(
        state_dir: &StateDir,
        repo: &str,
        key: &str,
        skill: &str,
    ) -> Result<PathBuf, InstructionsError> {
        Compose {
            state_dir,
            kind: Kind::Mine,
            step: StepKind::Build,
            repo,
        }
        .write_as(
            state_dir
                .join("instructions")
                .join("pages")
                .join(format!("mine-{key}.md")),
            Some(&serde_json::json!({"kind": "skill", "value": skill, "where": ""})),
        )
    }

    fn instructions(&self) -> Instructions<'_> {
        Instructions {
            state_dir: self.state_dir,
        }
    }

    fn pieces(&self) -> Result<Pieces, InstructionsError> {
        let mut pieces = self
            .instructions()
            .pieces(self.step, self.repo)
            .map_err(InstructionsError::UnreadAtStart)?;
        if self.kind == Kind::Local {
            pieces.main = None;
        }
        Ok(pieces)
    }

    fn place(item: &Value) -> &str {
        Some(item["where"].as_str().unwrap_or(""))
            .filter(|place| !place.is_empty())
            .unwrap_or(EVERY)
    }

    fn skill(name: &str, slot: &str, folder: &Path, text: &str) -> String {
        format!(
            "## Skill: {name}\n\n{slot}. Its folder: {}\n\n{}\n",
            folder.display(),
            text.trim()
        )
    }

    fn section(&self, item: &Value, slot: &str) -> Result<String, InstructionsError> {
        let instructions = self.instructions();
        let (kind, value) = (
            item["kind"].as_str().unwrap_or(""),
            item["value"].as_str().unwrap_or(""),
        );
        let gone = || InstructionsError::Gone(format!("{kind} {value}"));
        if !instructions.gone(item).is_empty() {
            return Err(gone());
        }
        let slot = format!("{slot}, {}", Self::place(item));
        Ok(match kind {
            "skill" => {
                let (folder, text) = Instructions::skill_text(value).ok_or_else(gone)?;
                Self::skill(value, &slot, &folder, &text)
            }
            "file" => format!(
                "## {slot}: the file {value}\n\n{}\n",
                instructions.words_of(item, Cli::Claude).trim()
            ),
            _ => format!(
                "## {slot}: their text\n\n{}\n",
                instructions.words_of(item, Cli::Claude).trim()
            ),
        })
    }

    fn default_name(&self) -> &'static str {
        if self.kind == Kind::Mine {
            return MINE_MAIN;
        }
        prw_guard::spec(self.kind)
            .skills
            .first()
            .copied()
            .unwrap_or("prw-writing-std")
    }

    fn top(&self) -> &'static [&'static str] {
        if self.kind == Kind::Mine {
            &[WHOLE]
        } else if self.step == StepKind::Build {
            &[WHOLE, LIMITS, BUILD_TOP]
        } else {
            &[WHOLE, LIMITS]
        }
    }

    fn default_main(&self) -> String {
        let name = self.default_name();
        let slot = "The Main, PR Watch's default";
        SkillFolder::of(self.state_dir, name)
            .and_then(|folder| {
                let text = std::fs::read_to_string(folder.join("SKILL.md")).ok()?;
                Some(Self::skill(name, slot, &folder, &text))
            })
            .unwrap_or_else(|| format!("## Skill: {name}\n\n{slot}. Use the {name} skill.\n"))
    }

    pub fn page(&self, last: Option<&Value>) -> Result<String, InstructionsError> {
        self.page_of(&self.pieces()?, last)
    }

    fn page_of(&self, pieces: &Pieces, last: Option<&Value>) -> Result<String, InstructionsError> {
        let mut parts: Vec<String> = self.top().iter().map(|part| (*part).to_string()).collect();
        let frame = Frame {
            step: self.step,
            kind: self.kind,
        }
        .text_in(self.state_dir);
        if !frame.is_empty() {
            parts.push(format!("{FRAME}{frame}"));
        }
        parts.push(match &pieces.main {
            Some(main) => self.section(main, "The Main, your user's")?,
            None => self.default_main(),
        });
        if self.kind != Kind::Mine
            && matches!(
                self.step,
                StepKind::Build | StepKind::Review | StepKind::Fix
            )
        {
            if let Ok(text) = std::fs::read_to_string(LearnedRules::all_path(self.state_dir)) {
                let clean = text.trim();
                if !clean.is_empty() {
                    parts.push(format!("## Learned rules, {EVERY}\n\n{clean}\n"));
                }
            }
            if !self.repo.is_empty() {
                if let Ok(text) =
                    std::fs::read_to_string(LearnedRules::repo_path(self.state_dir, self.repo))
                {
                    let clean = text.trim();
                    if !clean.is_empty() {
                        parts.push(format!("## Learned rules, {}\n\n{clean}\n", self.repo));
                    }
                }
            }
        }
        for (number, item) in pieces.appends.iter().chain(last).enumerate() {
            parts.push(self.section(item, &format!("Append {}", number + 1))?);
        }
        Ok(parts.join("\n"))
    }

    fn file(&self) -> PathBuf {
        let repo = if self.repo.is_empty() {
            "every".to_string()
        } else {
            self.repo.replace('/', "-")
        };
        self.state_dir
            .join("instructions")
            .join("pages")
            .join(format!(
                "{}-{}-{repo}.md",
                self.step.key(),
                self.kind.word()
            ))
    }

    pub fn write(&self) -> Result<PathBuf, InstructionsError> {
        self.write_as(self.file(), None)
    }

    pub fn write_as(
        &self,
        file: PathBuf,
        last: Option<&Value>,
    ) -> Result<PathBuf, InstructionsError> {
        let pieces = self.pieces()?;
        let page = self.page_of(&pieces, last)?;
        let not_written = |why| InstructionsError::NotWritten {
            path: file.clone(),
            why,
        };
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(not_written)?;
        }
        std::fs::write(&file, page).map_err(not_written)?;
        let seen: Vec<Piece> = pieces
            .main
            .iter()
            .chain(&pieces.appends)
            .chain(last)
            .filter_map(|item| {
                Some(Piece {
                    id: item["id"].clone(),
                    bytes: self.instructions().bytes_of(item)?,
                })
            })
            .collect();
        Seen {
            state_dir: self.state_dir,
        }
        .record(self.step, &seen)
        .map_err(|why| InstructionsError::Io {
            step: "what this start loaded is not saved",
            why,
        })?;
        Ok(file)
    }
}

#[cfg(test)]
#[path = "tests/compose.rs"]
mod tests;
