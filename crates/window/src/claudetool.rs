use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
pub use prw_answers::claudetool::{ClaudeAnswer, How, HowPart, Switch, SwitchOutcome};
pub use prw_answers::instructions::{
    Instruction, InstructionAdd, InstructionEdit, InstructionPlace as Place, InstructionReply,
    InstructionWords as Words, Instructions, LearnedFile, MineSkill as Mine,
};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Editor {
    pub id: Option<i64>,
    pub kind: String,
    pub place: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LearnedEditor {
    pub scope: String,
    pub text: String,
}

pub const FIRST_HOW: &str = "prw-pr-review";

#[derive(Default)]
pub struct ClaudeState {
    pub feed: Feed<ClaudeAnswer>,
    pub switches: Presses<SwitchOutcome>,
    pub action_presses: Presses<String>,
    pub instruction_presses: Presses<InstructionReply>,
    pub editor: Option<Editor>,
    pub learned_editor: Option<LearnedEditor>,
    pub how: Option<(String, Feed<How>)>,
    pub done: Option<String>,
    pub removing: Option<i64>,
    pub removing_learned: Option<String>,
    pub save_sent: Option<Editor>,
    pub removal_sent: Option<i64>,
    pub learned_save_sent: Option<LearnedEditor>,
    pub learned_removal_sent: Option<String>,
}

impl ClaudeState {
    pub fn instruction_said(&self, key: &str) -> Option<&Said> {
        self.instruction_presses.said(key)
    }

    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.claude_tool());
    }

    pub fn switch(&mut self, which: &str, on: bool, prw: &dyn Prw) {
        let which_owned = which.to_string();
        self.done = None;
        self.switches.send(&format!("switch {which}"), || {
            prw.claude_switch(which_owned, on)
        });
    }

    pub fn show_how(&mut self, name: &str, prw: &dyn Prw) {
        if self.how.as_ref().is_some_and(|(kept, _)| kept == name) {
            return;
        }
        let mut feed = Feed::default();
        let target = name.to_string();
        feed.reread(|| prw.claude_how(target));
        self.how = Some((name.to_string(), feed));
    }

    pub fn reveal(&mut self, name: &str, prw: &dyn Prw) {
        let name = name.to_string();
        self.action_presses
            .send("reveal", || prw.claude_reveal(name, "SKILL.md".into()));
    }

    pub fn add_rules(&mut self, prw: &dyn Prw) {
        self.action_presses.send("rules", || prw.claude_rules());
    }

    pub fn save_instruction(&mut self, editor: &Editor, prw: &dyn Prw) {
        let sent = self
            .instruction_presses
            .send("instruction", || match editor.id {
                Some(id) => prw.edit_instruction(InstructionEdit {
                    id,
                    place: editor.place.clone(),
                    value: editor.value.clone(),
                }),
                None => prw.add_instruction(InstructionAdd {
                    kind: editor.kind.clone(),
                    place: editor.place.clone(),
                    value: editor.value.clone(),
                    step: None,
                    mode: None,
                }),
            });
        if sent {
            self.save_sent = Some(editor.clone());
        }
    }

    pub fn remove_instruction(&mut self, id: i64, prw: &dyn Prw) {
        let sent = self
            .instruction_presses
            .send("instruction remove", || prw.remove_instruction(id));
        if sent {
            self.removal_sent = Some(id);
        }
    }

    pub fn pick_mine(&mut self, skill: &str, prw: &dyn Prw) {
        self.instruction_presses
            .send("mine", || prw.pick_mine_instruction(skill.to_string()));
    }

    pub fn save_learned(&mut self, scope: &str, text: &str, prw: &dyn Prw) {
        let sent = self.instruction_presses.send("learned", || {
            prw.edit_learned_instruction(scope.to_string(), text.to_string())
        });
        if sent {
            self.learned_save_sent = Some(LearnedEditor {
                scope: scope.to_string(),
                text: text.to_string(),
            });
        }
    }

    pub fn remove_learned(&mut self, scope: &str, prw: &dyn Prw) {
        let sent = self.instruction_presses.send("learned remove", || {
            prw.remove_learned_instruction(scope.to_string())
        });
        if sent {
            self.learned_removal_sent = Some(scope.to_string());
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.claude_tool());
        if let Some((name, feed)) = &mut self.how {
            let name = name.clone();
            feed.poll(|| prw.claude_how(name));
        }
        for (_, result) in self.switches.poll_with(|out| out.message.clone()) {
            match result {
                Ok(outcome) => {
                    self.done = Some(outcome.message.clone()).filter(|words| !words.is_empty());
                    self.feed.answer = Some(Arc::new(outcome.view));
                }
                Err(_) => self.feed.reread(|| prw.claude_tool()),
            }
        }
        for _ in self.action_presses.poll() {}
        for (key, result) in self.instruction_presses.poll_checked_with(|reply| {
            (
                reply.ok,
                if reply.ok {
                    String::new()
                } else {
                    reply.message.clone()
                },
            )
        }) {
            let saved = self.save_sent.take_if(|_| key == "instruction");
            let removed = self.removal_sent.take_if(|_| key == "instruction remove");
            let saved_learned = self.learned_save_sent.take_if(|_| key == "learned");
            let removed_learned = self
                .learned_removal_sent
                .take_if(|_| key == "learned remove");
            if let Ok(reply) = result {
                if let Some(answer) = self.feed.answer.as_mut() {
                    Arc::make_mut(answer).instructions = reply.instructions;
                }
                if reply.ok {
                    self.editor.take_if(|open| {
                        saved.as_ref() == Some(&*open) || (removed.is_some() && open.id == removed)
                    });
                    self.learned_editor.take_if(|open| {
                        saved_learned.as_ref() == Some(&*open)
                            || removed_learned.as_ref() == Some(&open.scope)
                    });
                    self.removing.take_if(|asked| removed == Some(*asked));
                    self.removing_learned
                        .take_if(|asked| removed_learned.as_ref() == Some(&*asked));
                }
            }
        }
    }
}
