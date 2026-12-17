use super::agy::AGY_GOES_ON;
use super::texts::{Texts, SCREEN_RULE, WORKFLOWS_NOTE};
use super::{Opts, Settings};

pub struct InitialPrompt {
    pub prompt: String,
    pub sid: String,
    pub sid_agy: bool,
    pub sid_dir: String,
}

pub struct Prompt {
    task: String,
    base: String,
    resume_sid: String,
    resume_agy: bool,
    resume_dir: String,
    agy_note: String,
    flows_on: bool,
    is_build: bool,
}

impl Prompt {
    pub fn new(
        charter: &str,
        task: &str,
        label: &str,
        s: &Settings,
        opts: &Opts,
        agy_note: String,
    ) -> Self {
        let base_task = if opts.fallback_task.is_empty() {
            task
        } else {
            opts.fallback_task.as_str()
        };
        let mut parts = vec![
            charter.trim().to_string(),
            base_task.to_string(),
            SCREEN_RULE.to_string(),
        ];
        if label == "build" || label == "fix" {
            parts.push(s.model_note());
        }
        let base = parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let (resume_sid, resume_agy, resume_dir) = match opts.resume.as_ref() {
            Some(r) if !r.sid.is_empty() => (r.sid.clone(), r.agy, r.guard_dir.clone()),
            _ => (String::new(), false, String::new()),
        };
        Self {
            task: task.to_string(),
            base,
            resume_sid,
            resume_agy,
            resume_dir,
            agy_note,
            flows_on: s.flows == "on",
            is_build: label == "build",
        }
    }

    pub fn initial(&self) -> InitialPrompt {
        if self.resume_sid.is_empty() {
            InitialPrompt {
                prompt: self.base.clone(),
                sid: String::new(),
                sid_agy: false,
                sid_dir: String::new(),
            }
        } else {
            InitialPrompt {
                prompt: self.task.clone(),
                sid: self.resume_sid.clone(),
                sid_agy: self.resume_agy,
                sid_dir: self.resume_dir.clone(),
            }
        }
    }

    pub fn afresh(&self) -> String {
        format!("{AGY_GOES_ON}\n\n{}", self.base)
    }

    pub fn for_agy(&self, prompt: &str, is_fresh: bool) -> String {
        if is_fresh {
            format!("{prompt}\n\n{}", self.agy_note)
        } else {
            prompt.to_string()
        }
    }

    pub fn for_claude(&self, prompt: &str, is_fresh: bool) -> String {
        if is_fresh && self.flows_on && self.is_build {
            format!("{prompt}\n\n{WORKFLOWS_NOTE}")
        } else {
            prompt.to_string()
        }
    }

    pub fn cut_off(paused: bool) -> String {
        Texts::cut_off(paused)
    }
}
