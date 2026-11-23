// A scene walked: the surface opened over the scene's world, the control found by its label and pressed, and what reached `prw`
// compared with what the line names.
use crate::common::fixed::Calls;
use crate::list::{Control, Listed};
use crate::scene::{Expect, Scene, Step, Target};
use crate::shown::Shown;

pub struct Stage {
    shown: Shown,
    calls: Calls,
}

impl Stage {
    fn open(scene: &Scene) -> Stage {
        let prw = (scene.world)();
        let calls = prw.calls.clone();
        Stage {
            shown: Shown::of(scene.surface, scene.key, prw),
            calls,
        }
    }

    /// The node `target` names, pressed.
    fn press(&mut self, target: Target) -> Result<(), String> {
        self.shown.click(target).map_err(|found| {
            format!(
                "no control labelled \"{}\" ({found} with that label); the pane has: {}",
                target.label,
                self.shown.labels()
            )
        })?;
        self.shown.run_steps(8);
        Ok(())
    }

    /// Words typed into the field `target` names.
    fn type_into(&mut self, target: Target, words: &str) -> Result<(), String> {
        if !self.shown.type_text(target, words) {
            return Err(format!(
                "no field labelled \"{}\"; the pane has: {}",
                target.label,
                self.shown.labels()
            ));
        }
        self.shown.run_steps(4);
        Ok(())
    }

    /// The scene's own control pressed: the pointer rests on its line first when it shows on hover.
    fn control(&mut self, scene: &Scene) -> Result<(), String> {
        if let Some(line) = scene.hover {
            self.shown.hover(line.label);
            self.shown.run_steps(3);
        }
        match scene.types {
            Some(words) => self.type_into(scene.press, words),
            None => self.press(scene.press),
        }
    }

    /// Everything `prw` was asked since the control was pressed: the reads and the presses.
    fn sent(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// What `prw` was asked to do since: the presses, not the reads.
    fn pressed(&self) -> Vec<String> {
        let mut sent = self.sent();
        sent.retain(|call| !call.starts_with("GET "));
        sent
    }

    /// Walks the scene for the control `control` of the line `listed`: the line and the scene must say the same, then the scene
    /// is run.
    pub fn walk(scene: &Scene, listed: &Listed, control: &Control) -> Result<(), String> {
        if control.asks != scene.ask.is_some() {
            return Err(if control.asks {
                "the line says `asks first` and the window sends at once".into()
            } else {
                "the window asks first and the line does not say `asks first`".into()
            });
        }
        if let Expect::Sends(request) = scene.expect {
            if !listed.names(request) {
                return Err(format!("the line does not name `{request}`"));
            }
        }
        Self::run(scene)
    }

    /// The scene on its own: its surface opened, its control pressed, and what the press did checked against what the scene
    /// says.
    pub fn run(scene: &Scene) -> Result<(), String> {
        let mut stage = Stage::open(scene);
        for step in &scene.steps {
            match *step {
                Step::Press(target) => stage.press(target)?,
                Step::Type(target, words) => stage.type_into(target, words)?,
            }
        }
        stage.calls.lock().unwrap().clear();
        if let Expect::Hides(label) = scene.expect {
            if !stage.shown.has(label) {
                return Err(format!("\"{label}\" does not show before the press"));
            }
        }
        stage.control(scene)?;
        match (scene.expect, scene.ask) {
            (Expect::Sends(request), None) => stage.has(request),
            (Expect::Sends(request), Some(ask)) => {
                if let Some(sent) = stage.pressed().first() {
                    return Err(format!("it sent {sent} before its question was answered"));
                }
                stage.press(Target::last("Cancel"))?;
                if let Some(sent) = stage.pressed().first() {
                    return Err(format!("Cancel sent {sent}"));
                }
                stage.control(scene)?;
                stage.press(ask.confirm)?;
                stage.has(request)
            }
            (Expect::Hides(label), _) => {
                if let Some(sent) = stage.pressed().first() {
                    return Err(format!("it sent {sent}, and the line names no request"));
                }
                if stage.shown.has(label) {
                    return Err(format!("\"{label}\" still shows after the press"));
                }
                Ok(())
            }
            (Expect::Shows(label), _) => {
                if let Some(sent) = stage.pressed().first() {
                    return Err(format!("it sent {sent}, and the line names no request"));
                }
                if !stage.shown.has(label) {
                    return Err(format!(
                        "nothing labelled \"{label}\" shows after the press; the pane has: {}",
                        stage.shown.labels()
                    ));
                }
                Ok(())
            }
        }
    }

    fn has(&self, request: &str) -> Result<(), String> {
        let sent = self.sent();
        if sent.iter().any(|one| one == request) {
            Ok(())
        } else {
            Err(format!("`{request}` did not reach prw; it got {sent:?}"))
        }
    }
}
