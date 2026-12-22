use crate::editing::{Draft, Editing};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorKey {
    Listed(i64),
    New { kind: String },
}

impl Editor {
    pub fn on(item: &Instruction) -> Self {
        Editor {
            id: Some(item.id),
            kind: item.kind.clone(),
            place: item.place.clone(),
            value: item.editable().to_string(),
        }
    }

    pub fn adding(kind: &str, listed: &Instructions) -> Self {
        Editor {
            id: None,
            kind: kind.into(),
            place: String::new(),
            value: listed
                .skills
                .first()
                .filter(|_| kind == "skill")
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn added_id(&self, before: &[Instruction], after: &[Instruction]) -> Option<i64> {
        let same_kind = || after.iter().filter(|item| item.kind == self.kind);
        let new = same_kind().filter(|item| before.iter().all(|kept| kept.id != item.id));
        self.only_match(new)
            .or_else(|| self.only_match(same_kind()))
    }

    fn only_match<'a>(&self, items: impl Iterator<Item = &'a Instruction>) -> Option<i64> {
        let mut matching = items.filter(|item| item.editable().trim() == self.value.trim());
        let first = matching.next()?;
        matching.next().is_none().then_some(first.id)
    }
}

impl Draft for Editor {
    type Key = EditorKey;

    fn key(&self) -> EditorKey {
        match self.id {
            Some(id) => EditorKey::Listed(id),
            None => EditorKey::New {
                kind: self.kind.clone(),
            },
        }
    }

    fn is_new(&self) -> bool {
        self.id.is_none()
    }

    fn is_removed(&self, listed: &Instructions) -> bool {
        listed.items_unread.is_none()
            && self
                .id
                .is_some_and(|id| listed.items.iter().all(|item| item.id != id))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LearnedEditor {
    pub scope: String,
    pub text: String,
}

impl LearnedEditor {
    pub fn on(learned: &LearnedFile) -> Self {
        LearnedEditor {
            scope: learned.scope.clone(),
            text: learned.text.clone(),
        }
    }
}

impl Draft for LearnedEditor {
    type Key = String;

    fn key(&self) -> String {
        self.scope.clone()
    }

    fn is_new(&self) -> bool {
        false
    }

    fn is_removed(&self, listed: &Instructions) -> bool {
        listed.learned_unread.is_none()
            && listed
                .learned
                .iter()
                .all(|learned| learned.scope != self.scope)
    }
}

pub const FIRST_HOW: &str = "prw-pr-review";

#[derive(Default)]
pub struct ClaudeState {
    pub feed: Feed<ClaudeAnswer>,
    pub switches: Presses<SwitchOutcome>,
    pub action_presses: Presses<String>,
    pub instruction_presses: Presses<InstructionReply>,
    pub editor: Editing<Editor>,
    pub learned_editor: Editing<LearnedEditor>,
    pub how: Option<(String, Feed<How>)>,
    pub done: Option<String>,
    pub removing: Option<i64>,
    pub removing_learned: Option<String>,
    pub removal_sent: Option<i64>,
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

    pub fn is_saving(&self) -> bool {
        self.instruction_presses.is_flying("instruction")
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
            self.editor.send(editor.clone());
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
            self.learned_editor.send(LearnedEditor {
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

    fn show(&mut self, mut newer: ClaudeAnswer) {
        if let Some(shown) = self.feed.answer.as_deref() {
            newer.instructions.keep_unread_rows(&shown.instructions);
        }
        self.feed.answer = Some(Arc::new(newer));
    }

    fn show_instructions(&mut self, mut newer: Instructions) {
        if let Some(answer) = self.feed.answer.as_mut() {
            newer.keep_unread_rows(&answer.instructions);
            Arc::make_mut(answer).instructions = newer;
        }
    }

    fn listed(feed: &Feed<ClaudeAnswer>) -> Option<&Instructions> {
        feed.answer.as_deref().map(|answer| &answer.instructions)
    }

    fn poll_answer(&mut self, prw: &dyn Prw) {
        let shown = self.feed.answer.clone();
        if !self.feed.poll(|| prw.claude_tool()) {
            return;
        }
        if let Some((shown, answer)) = shown.zip(self.feed.answer.as_mut()) {
            Arc::make_mut(answer)
                .instructions
                .keep_unread_rows(&shown.instructions);
        }
    }

    fn added_id(&self, after: &[Instruction]) -> Option<i64> {
        let sent = self.editor.sent().filter(|sent| sent.is_new())?;
        let before = Self::listed(&self.feed).map_or(&[][..], |listed| &listed.items);
        sent.added_id(before, after)
    }

    fn settle(&mut self, press: &str, result: Result<InstructionReply, String>, prw: &dyn Prw) {
        let accepted = matches!(&result, Ok(reply) if reply.ok);
        let mut added = None;
        if let Ok(reply) = result {
            added = self.added_id(&reply.instructions.items);
            self.show_instructions(reply.instructions);
        }
        let listed = Self::listed(&self.feed);
        let own_list_unread = listed.is_some_and(|listed| match press {
            "instruction" | "instruction remove" => listed.items_unread.is_some(),
            "learned" | "learned remove" => listed.learned_unread.is_some(),
            _ => false,
        });
        match press {
            "instruction" if accepted => {
                self.editor.accepted(|draft| draft.id = draft.id.or(added));
            }
            "instruction" => self.editor.refused(listed),
            "learned" if accepted => self.learned_editor.accepted(|_| {}),
            "learned" => self.learned_editor.refused(listed),
            "instruction remove" => {
                if let Some(id) = self.removal_sent.take().filter(|_| accepted) {
                    self.editor.removed(&EditorKey::Listed(id));
                    self.removing.take_if(|asked| *asked == id);
                }
            }
            "learned remove" => {
                if let Some(scope) = self.learned_removal_sent.take().filter(|_| accepted) {
                    self.learned_editor.removed(&scope);
                    self.removing_learned.take_if(|asked| *asked == scope);
                }
            }
            _ => {}
        }
        if accepted && own_list_unread {
            self.feed.reread(|| prw.claude_tool());
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.poll_answer(prw);
        if let Some((name, feed)) = &mut self.how {
            let name = name.clone();
            feed.poll(|| prw.claude_how(name));
        }
        for (_, result) in self.switches.poll_with(|out| out.message.clone()) {
            match result {
                Ok(outcome) => {
                    self.done = Some(outcome.message.clone()).filter(|words| !words.is_empty());
                    self.show(outcome.view);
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
            self.settle(&key, result, prw);
        }
        if let Some(listed) = Self::listed(&self.feed) {
            self.editor.drop_removed(listed);
            self.learned_editor.drop_removed(listed);
        }
    }
}
