use crate::common::fixed::Calls;
use crate::list::{Control, Listed};
use crate::scene::{Expect, Scene, Step, Target};
use crate::shown::{Missed, Shown};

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

    fn press(&mut self, target: Target) -> Result<(), String> {
        self.shown.bring(target);
        self.press_brought(target)
    }

    fn press_brought(&mut self, target: Target) -> Result<(), String> {
        let pressed = self.shown.click(target);
        self.missed("control", target, pressed)?;
        self.shown.run_steps(8);
        Ok(())
    }

    fn missed(&self, kind: &str, target: Target, result: Result<(), Missed>) -> Result<(), String> {
        result.map_err(|missed| match missed {
            Missed::Absent(found) => format!(
                "no {kind} labelled \"{}\" ({found} with that label); the pane has: {}",
                target.label,
                self.shown.labels()
            ),
            Missed::Locked => format!(
                "the {kind} labelled \"{}\" is drawn disabled, and its line does not say why",
                target.label
            ),
        })
    }

    fn type_into(&mut self, target: Target, words: &str) -> Result<(), String> {
        let typed = self.shown.type_text(target, words);
        self.missed("field", target, typed)?;
        self.shown.run_steps(4);
        Ok(())
    }

    fn hover(&mut self, scene: &Scene) {
        if let Some(line) = scene.hover {
            self.shown.hover(line.label);
            self.shown.run_steps(3);
        }
    }

    fn control(&mut self, scene: &Scene) -> Result<(), String> {
        self.hover(scene);
        if let Some(words) = scene.types {
            return self.type_into(scene.press, words);
        }
        match scene.expect {
            Expect::Sends(request) if request.starts_with("GET ") => {
                self.shown.bring(scene.press);
                self.shown.hold_time();
                self.calls.lock().unwrap().clear();
                self.press_brought(scene.press)
            }
            _ => self.press(scene.press),
        }
    }

    fn locked(&mut self, scene: &Scene) -> Result<(), String> {
        self.hover(scene);
        match self.shown.locked(scene.press) {
            Some(true) => Ok(()),
            Some(false) => Err("the line says it is locked and the window draws it enabled".into()),
            None => Err(format!(
                "no control labelled \"{}\"; the pane has: {}",
                scene.press.label,
                self.shown.labels()
            )),
        }
    }

    fn sent(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn pressed(&self) -> Vec<String> {
        let mut sent = self.sent();
        sent.retain(|call| !call.starts_with("GET "));
        sent
    }

    pub fn walk(scene: &Scene, listed: &Listed, control: &Control) -> Result<(), String> {
        if !control.locked && control.asks != scene.ask.is_some() {
            return Err(if control.asks {
                "the line says `asks first` and the window sends at once".into()
            } else {
                "the window asks first and the line does not say `asks first`".into()
            });
        }
        if let (Expect::Sends(request), false) = (scene.expect, control.locked) {
            if !listed.names(request) {
                return Err(format!("the line does not name `{request}`"));
            }
        }
        Self::play(scene, control.locked)
    }

    pub fn run(scene: &Scene) -> Result<(), String> {
        Self::play(scene, false)
    }

    fn play(scene: &Scene, locked: bool) -> Result<(), String> {
        let mut stage = Stage::open(scene);
        for step in &scene.steps {
            match *step {
                Step::Press(target) => stage.press(target)?,
                Step::Type(target, words) => stage.type_into(target, words)?,
            }
        }
        stage.calls.lock().unwrap().clear();
        if locked {
            return stage.locked(scene);
        }
        if let Expect::Shows(label) = scene.expect {
            if stage.shown.has(label) {
                return Err(format!("\"{label}\" already shows before the press"));
            }
        }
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
            (Expect::Shows(label), Some(ask)) => {
                if stage.shown.has(label) {
                    return Err(format!(
                        "\"{label}\" shows before its question was answered"
                    ));
                }
                stage.press(Target::last("Cancel"))?;
                if stage.shown.has(label) {
                    return Err(format!("Cancel showed \"{label}\""));
                }
                stage.control(scene)?;
                stage.press(ask.confirm)?;
                if !stage.shown.has(label) {
                    return Err(format!(
                        "nothing labelled \"{label}\" shows after {}; the pane has: {}",
                        ask.confirm.label,
                        stage.shown.labels()
                    ));
                }
                Ok(())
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
