use prw_answers::instructions::{
    InstructionAdd, InstructionEdit, InstructionOutcome, InstructionRefusal, Instructions,
    TicketDraftFile,
};
use prw_answers::refusal::Refusal;
use prw_tickets::Drafts;
use prw_types::statedir::StateDir;

use crate::learnedwrite::{LearnedEdit, LearnedWrite};
use crate::runtime::AppRuntime;

pub struct InstructRoutes;

impl InstructRoutes {
    pub fn list_typed(state_dir: &StateDir) -> Result<Instructions, Refusal> {
        Ok(prw_tickets::Instructions { state_dir }.listed_typed())
    }

    pub fn add_typed(
        runtime: &AppRuntime,
        asked: &InstructionAdd,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::apply_result(
            runtime,
            prw_tickets::Instructions {
                state_dir: &runtime.state_dir,
            }
            .add_typed(asked),
        )
    }

    pub fn edit_typed(
        runtime: &AppRuntime,
        asked: &InstructionEdit,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::apply_result(
            runtime,
            prw_tickets::Instructions {
                state_dir: &runtime.state_dir,
            }
            .edit_typed(asked),
        )
    }

    pub fn remove_typed(
        runtime: &AppRuntime,
        id: i64,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::apply_result(
            runtime,
            prw_tickets::Instructions {
                state_dir: &runtime.state_dir,
            }
            .remove_typed(id),
        )
    }

    pub fn mine_typed(
        runtime: &AppRuntime,
        skill: &str,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::apply_result(
            runtime,
            prw_tickets::Instructions {
                state_dir: &runtime.state_dir,
            }
            .choose_mine_typed(skill),
        )
    }

    pub fn edit_learned_typed(
        runtime: &AppRuntime,
        scope: &str,
        text: &str,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::learned_typed(
            runtime,
            LearnedEdit::Replace {
                scope: scope.trim().to_string(),
                text: text.to_string(),
            },
        )
    }

    pub fn remove_learned_typed(
        runtime: &AppRuntime,
        scope: &str,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        Self::learned_typed(
            runtime,
            LearnedEdit::Clear {
                scope: scope.trim().to_string(),
            },
        )
    }

    fn learned_typed(
        runtime: &AppRuntime,
        edit: LearnedEdit,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        let result = runtime.write_blocking(LearnedWrite {
            state_dir: runtime.state_dir.clone(),
            edit,
        });
        let instructions = prw_tickets::Instructions {
            state_dir: &runtime.state_dir,
        }
        .listed_typed();
        match result {
            Ok(Ok(_)) => {
                runtime.nudge();
                Ok(InstructionOutcome {
                    message: String::new(),
                    instructions,
                })
            }
            Ok(Err(why)) => Err(InstructionRefusal {
                refusal: Refusal::bad_input(why.line),
                instructions: Box::new(instructions),
            }),
            Err(why) => Err(InstructionRefusal {
                refusal: Refusal::failed(why.to_string()),
                instructions: Box::new(instructions),
            }),
        }
    }

    fn apply_result(
        runtime: &AppRuntime,
        result: Result<(), prw_tickets::InstructionsError>,
    ) -> Result<InstructionOutcome, InstructionRefusal> {
        let instructions = prw_tickets::Instructions {
            state_dir: &runtime.state_dir,
        }
        .listed_typed();
        match result {
            Ok(()) => {
                runtime.nudge();
                Ok(InstructionOutcome {
                    message: String::new(),
                    instructions,
                })
            }
            Err(why) => Err(InstructionRefusal {
                refusal: Refusal::bad_input(why.to_string()),
                instructions: Box::new(instructions),
            }),
        }
    }

    pub fn draft_typed(
        state_dir: &StateDir,
        key: &str,
        name: &str,
    ) -> Result<TicketDraftFile, Refusal> {
        let (code, value) = Drafts { state_dir, key }.read(name);
        if code >= 400 {
            return Err(Refusal::from_reply(code, &value));
        }
        serde_json::from_value(value).map_err(|why| Refusal::failed(why.to_string()))
    }
}

#[cfg(test)]
#[path = "tests/learnedroutes.rs"]
mod tests;
