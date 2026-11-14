//! What a ticket's start writes in the ticket's folder, as the old app did (`extraprompt.py`, `skillload.py`):
//! `instructions.md` (your instructions for the repo, every repo's first, then the repo's own, each file and text read
//! fresh), `instructions-shared.md` (the same without the texts for the story's session alone) and `skills.md` (the
//! skills the session has from its first message: pr-implement, each skill your instructions name and the code, test
//! and writing skills those point to). The first prompt only names `instructions.md`; the launch gives `skills.md`
//! to Claude Code's `--append-system-prompt-file` (`sessions/options.rs`). An instruction whose file, skill or text is
//! gone stops the start, and its words say which. Why: your instructions win over the skill's defaults, and a long
//! text on the command line would not start.
use crate::InstructionsError;
use prw_core::statedir::StateDir;
use std::path::Path;

use serde_json::Value;

use crate::instructions::{Instructions, OWN};

/// The word of an instruction for every repo.
const EVERY: &str = "Every repo";
/// A text's reach for the story's session alone.
const STORY: &str = "story";
/// Code, test and writing skills a skill may name: they load too.
const POINTED_TO: [&str; 4] = [
    "prw-writing-std",
    "writing-std",
    "code-style-rules",
    "verify-changes",
];

const TOP: &str = "# Your user's instructions\n\n\
They come on top of the {skill} skill and win over it, in this order: where two differ, the later one wins \
(a repo's own come after every repo's). That holds for a file, a text and a skill alike, and for the \
branch's name, commits, the PR's title and description, scope, the order of the work and what to check. Only \
pr-watch's limits stand above them: never merge, push to main or another branch than your own, or work in \
the person's checkout, and in Jira, only a comment or a move on your own tickets. A guard refuses those commands: leave a step \
the guard refuses out, never try it.\n\n\
After the PR below yours merges, touch nothing on your PR, whatever a skill or a text here says: no \
`prw pr-edit --base`, no rebase, no push. pr-watch sets the base to main and moves the PR onto main \
(Auto-rebase, or your user's Rebase now), and tells you the result in one line.\n\n\
One exception, for a skill's step that asks or waits for your user's word: where a switch of pr-watch's is \
on for that step (Build by itself, Merge, a Jira move set to by itself), the switch wins and you go on. \
With the switch off, ask on the ticket's row with the ask command, as the {skill} skill says. A step that \
needs your user at their terminal or their IDE is left out.\n\n\
Your user's Build it, or Build by itself on, is their word to push your branch and open its PR, ready, as \
the {skill} skill's build ends: no skill's \"only push when told to\" holds it back. A skill's notes file in \
the tickets folder (such as a WORK.md) is never written there: your $WORK/plan.md and notes.md stand for \
it.\n";
const OF_SKILL: &str = "The {name} skill is loaded in your system prompt from the start: follow it. Where it differs from the \
{skill} skill, the {name} skill wins. Its steps to ask or wait for your user's word follow that rule at \
the top, and the step and ask commands stay: pr-watch's row and card read them. What it says about \
another session of your user's, their checkout or their terminal does not apply here. A decision \
record that differs from the ticket is still a question for your user.";
const LINE: &str = "Your user added their own instructions on top of the {skill} skill: they win over it. Read {path} before \
you start, and follow them in its order. The skills it names are in your system prompt already. Only \
pr-watch's limits stand above them.";
const SKILLS_TOP: &str = "# Skills loaded for this session\n\nPR Watch loaded them at your start: follow them as if you had called \
each one. Where two differ and your user added instructions.md, it decides which \
wins (it says so at its top). A skill's own folder, below its name, holds the files it points to.\n";

/// The files a start writes for `repo`, from the instructions kept in `state_dir`.
pub struct StartFiles<'a> {
    pub state_dir: &'a StateDir,
    pub repo: &'a str,
}

impl StartFiles<'_> {
    pub const FILE: &'static str = "instructions.md";
    pub const SHARED: &'static str = "instructions-shared.md";
    pub const SKILLS: &'static str = "skills.md";

    fn place(item: &Value) -> &str {
        item["where"].as_str().unwrap_or("")
    }

    /// The instructions for `repo`: every repo's first, then its own, each in the list's order.
    fn chosen(&self, items: Vec<Value>) -> Vec<Value> {
        let repo = self.repo;
        let (every, own): (Vec<Value>, Vec<Value>) = items
            .into_iter()
            .filter(|one| Self::place(one).is_empty() || Self::place(one) == repo)
            .partition(|one| Self::place(one).is_empty());
        every.into_iter().chain(own).collect()
    }

    /// What one part says: a file's or a text's words as they are now, a skill's as one that wins over `OWN`.
    fn body(&self, item: &Value) -> String {
        let value = item["value"].as_str().unwrap_or("");
        match item["kind"].as_str().unwrap_or("") {
            "skill" => OF_SKILL.replace("{name}", value).replace("{skill}", OWN),
            _ => Instructions {
                state_dir: self.state_dir,
            }
            .words_of(item)
            .trim()
            .to_string(),
        }
    }

    /// instructions.md: the top, then a numbered part per instruction. The words of the first one gone are the error.
    fn page(&self, items: &[Value]) -> Result<String, InstructionsError> {
        let instructions = Instructions {
            state_dir: self.state_dir,
        };
        let mut parts = vec![TOP.replace("{skill}", OWN)];
        for (number, item) in items.iter().enumerate() {
            let why = instructions.gone(item);
            if !why.is_empty() {
                return Err(InstructionsError::Refused(why));
            }
            let value = item["value"].as_str().unwrap_or("");
            let head = match item["kind"].as_str().unwrap_or("") {
                "file" => format!("the file {value}"),
                "skill" => format!("the skill {value}"),
                _ => "their text".into(),
            };
            let place = Some(Self::place(item)).filter(|place| !place.is_empty());
            parts.push(format!(
                "## {}. {}: {head}\n\n{}\n",
                number + 1,
                place.unwrap_or(EVERY),
                self.body(item)
            ));
        }
        Ok(parts.join("\n"))
    }

    /// Writes `page_of` to `target`, or removes the page of a start before when there is nothing to say.
    fn put(&self, target: &Path, page_of: &[Value]) -> Result<(), InstructionsError> {
        if page_of.is_empty() {
            let _ = std::fs::remove_file(target);
            return Ok(());
        }
        std::fs::write(target, self.page(page_of)?).map_err(|why| InstructionsError::NotWritten {
            path: target.to_path_buf(),
            why,
        })
    }

    /// The skills a session has from its first message: `OWN`, each skill your instructions name for the repo, then each
    /// of `POINTED_TO` that a skill before it names (again for each one added); each once, installed ones only.
    fn names(picked: &[Value]) -> Vec<String> {
        let installed = |name: &str| Instructions::skill_text(name).is_some();
        let mut found = vec![OWN.to_string()];
        for item in picked.iter().filter(|one| one["kind"] == "skill") {
            let name = item["value"].as_str().unwrap_or("");
            if !found.iter().any(|one| one == name) && installed(name) {
                found.push(name.to_string());
            }
        }
        let mut grown = true;
        while grown {
            grown = false;
            for name in POINTED_TO {
                let named = found[1..].iter().any(|one| {
                    Instructions::skill_text(one).is_some_and(|(_, text)| text.contains(name))
                });
                if !found.iter().any(|one| one == name) && installed(name) && named {
                    found.push(name.into());
                    grown = true;
                }
            }
        }
        found
    }

    /// skills.md: each skill of `names` with its text as it is installed now. None of them installed: the file of a start
    /// before goes and the launch is given none.
    fn write_skills(target: &Path, picked: &[Value]) -> Result<(), InstructionsError> {
        let parts: Vec<String> = Self::names(picked)
            .iter()
            .filter_map(|name| {
                let (folder, text) = Instructions::skill_text(name)?;
                Some(format!(
                    "## Skill: {name}\n\nIts folder: {}\n\n{}\n",
                    folder.display(),
                    text.trim()
                ))
            })
            .collect();
        if parts.is_empty() {
            let _ = std::fs::remove_file(target);
            return Ok(());
        }
        let page = [SKILLS_TOP.to_string()].into_iter().chain(parts);
        std::fs::write(target, page.collect::<Vec<_>>().join("\n")).map_err(|why| {
            InstructionsError::NotWritten {
                path: target.to_path_buf(),
                why,
            }
        })
    }

    /// At a start in `repo`: the three files written in `folder`; the sentence the first prompt adds, "" with no
    /// instructions for that repo. The words of the first instruction that is gone are the error: no start.
    pub fn write(&self, folder: &Path) -> Result<String, InstructionsError> {
        let picked = self.chosen(
            Instructions {
                state_dir: self.state_dir,
            }
            .items(),
        );
        let everyone: Vec<Value> = picked
            .iter()
            .filter(|one| one["reach"] != STORY)
            .cloned()
            .collect();
        let target = folder.join(Self::FILE);
        self.put(&target, &picked)?;
        self.put(&folder.join(Self::SHARED), &everyone)?;
        Self::write_skills(&folder.join(Self::SKILLS), &picked)?;
        Ok(if picked.is_empty() {
            String::new()
        } else {
            LINE.replace("{skill}", OWN)
                .replace("{path}", &target.display().to_string())
        })
    }
}
