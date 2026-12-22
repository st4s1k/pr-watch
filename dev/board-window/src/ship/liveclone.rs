use super::clonewaits::CloneWaits;
use super::git::Git as _;
use super::held::{Door, Held};
use super::noteedit::NoteEdit;
use super::notes::Notes;
use super::taken::Taken;
use super::trylock::TryLock;
use super::world::{Real as Ship, LOCK as SHIP_LOCK};
use super::MAIN;

const NOTES_TREE: &str = "tools-notes";
const NAMED: usize = 5;

pub struct LiveClone<'a>(pub &'a Ship);

impl LiveClone<'_> {
    pub const TURN: &'static str = ".clone.lock";

    pub fn take_main(&self) -> Taken {
        let Some(_turn) = TryLock::guard(&self.0.state(Self::TURN)) else {
            return Taken::Busy;
        };
        let behind = self
            .0
            .out(&["rev-list", "--count", &format!("HEAD..{MAIN}")])
            .parse()
            .unwrap_or(0);
        self.bring_main().map_or_else(
            |why| Taken::Waits {
                why: why.to_string(),
                behind,
            },
            |()| Taken::Live,
        )
    }

    fn bring_main(&self) -> Result<(), CloneWaits> {
        if self.0.out(&["symbolic-ref", "-q", "--short", "HEAD"]) != "main" {
            return Err(CloneWaits::OffMain);
        }
        if self.0.is_ancestor(MAIN, "HEAD") {
            return Ok(());
        }
        if !self.0.is_ancestor("HEAD", MAIN) {
            return Err(CloneWaits::OwnCommits);
        }
        if !self.0.state(SHIP_LOCK).exists() {
            self.notes_to_main()?;
        }
        self.own_edits_in_the_way()?;
        self.fast_forward()
    }

    fn notes_to_main(&self) -> Result<(), CloneWaits> {
        let notes = Notes {
            q: &self.0.q,
            dirs: &[format!("{}/memory", self.0.q.branch.tools_in_repo())],
            main: MAIN,
            tree: &self.0.work.join(NOTES_TREE),
        };
        if !notes.has_edits() {
            return Ok(());
        }
        let (what, next) = ("push of memory notes", "pushes memory notes");
        let _door = Door::take(self.0, what, next);
        let _held = Held::take(self.0, what, next);
        notes.to_main()
    }

    fn own_edits_in_the_way(&self) -> Result<(), CloneWaits> {
        let coming = self.0.out(&["diff", "--name-only", "HEAD", MAIN]);
        let coming: Vec<&str> = coming.lines().collect();
        let status = self.0.git(&["status", "--porcelain", "-uall"]).stdout;
        let mine: Vec<String> = status
            .lines()
            .filter_map(NoteEdit::of_status)
            .map(|edit| edit.path)
            .filter(|path| coming.contains(&path.as_str()))
            .take(NAMED)
            .collect();
        if mine.is_empty() {
            Ok(())
        } else {
            Err(CloneWaits::OwnEdits(mine))
        }
    }

    fn fast_forward(&self) -> Result<(), CloneWaits> {
        let merged = self.0.git(&["merge", "-q", "--ff-only", MAIN]);
        if merged.ok() {
            return Ok(());
        }
        let said = format!("{}{}", merged.stdout, merged.stderr);
        let first = said.lines().find(|line| !line.trim().is_empty());
        Err(CloneWaits::NoFastForward(
            first
                .unwrap_or("git could not fast-forward the clone")
                .to_string(),
        ))
    }
}
