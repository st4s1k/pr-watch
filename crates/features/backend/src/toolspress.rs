use prw_answers::claudetool::{ClaudeAnswer, How, SwitchOutcome};
use prw_answers::refusal::Refusal;
use prw_answers::repostool::{ReposAnswer, ReposPress, ReposPressOutcome};
use prw_answers::undo::UndoList;
use prw_core::open::Target;
use prw_install::extras::{Extra, State as Extras};
use prw_install::howto::HowTo;
use prw_settings::permissions::Permissions;
use prw_settings::repostool::ReposTool;
use prw_settings::repostooltyped::ReposToolTyped;
use prw_settings::undo::Undo;
use prw_settings::undoview::UndoView;
use prw_tickets::Instructions;
use prw_types::statedir::StateDir;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct ToolRoutes;

impl ToolRoutes {
    pub fn repos_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<ReposAnswer, Refusal> {
        let tool =
            ReposTool::of(state_dir, parts.git(), parts.host_or()).with_board(Some(parts.board()));
        ReposToolTyped(&tool)
            .answer_typed()
            .map_err(|why| Refusal::failed(why.to_string()))
    }

    pub fn repos_press_typed(runtime: &AppRuntime, press: &ReposPress) -> ReposPressOutcome {
        let tool = ReposTool::of(
            &runtime.state_dir,
            runtime.parts.git(),
            runtime.parts.host_or(),
        )
        .with_board(Some(runtime.parts.board()));
        let outcome = ReposToolTyped(&tool).press_typed(press);
        if outcome.status < 400 {
            runtime.nudge();
        }
        outcome
    }

    fn claude_view(state_dir: &StateDir) -> ClaudeAnswer {
        ClaudeAnswer {
            switches: Extras::listed_typed(state_dir),
            rules: Permissions::rules_as_json(),
            instructions: Instructions { state_dir }.listed_typed(),
        }
    }

    pub fn claude_typed(state_dir: &StateDir) -> Result<ClaudeAnswer, Refusal> {
        Ok(Self::claude_view(state_dir))
    }

    pub fn switch_typed(
        runtime: &AppRuntime,
        which: &str,
        on: bool,
    ) -> Result<SwitchOutcome, Refusal> {
        let Some(extra) = Extra::parse(which) else {
            return Err(Refusal::bad_input("Which switch?"));
        };
        match extra.set(&runtime.state_dir, on) {
            Ok(lines) => {
                let view = Self::claude_view(&runtime.state_dir);
                runtime.nudge();
                Ok(SwitchOutcome {
                    ok: true,
                    message: lines.join(" · "),
                    view,
                })
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }

    pub fn how_typed(state_dir: &StateDir, name: &str) -> Result<How, Refusal> {
        match HowTo::new(state_dir, name).sections() {
            Some(found) => Ok(found.to_how(name)),
            None => Err(Refusal::not_found("No text found for that skill.")),
        }
    }

    pub fn reveal_typed(runtime: &AppRuntime, name: &str, file: &str) -> Result<String, Refusal> {
        let done = HowTo::new(&runtime.state_dir, name)
            .file_for(file)
            .map_err(|why| why.to_string())
            .and_then(|path| Target(&path).reveal().map_err(|why| why.to_string()));
        match done {
            Ok(()) => {
                runtime.nudge();
                Ok(format!("{file} shown."))
            }
            Err(why) => Err(Refusal::bad_input(why)),
        }
    }

    pub fn rules_typed(runtime: &AppRuntime) -> Result<String, Refusal> {
        match Permissions::add_typed(&runtime.state_dir) {
            Ok(said) => {
                runtime.nudge();
                Ok(said)
            }
            Err(said) => Err(Refusal::failed(said.to_string())),
        }
    }

    pub fn undo_typed(state_dir: &StateDir, parts: &dyn BackendParts) -> Result<UndoList, Refusal> {
        Ok(UndoView::view_typed(
            &Undo::of(state_dir).preview(parts.git()),
        ))
    }
}
