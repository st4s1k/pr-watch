use crate::tools::ToolCall;

struct Runner {
    program: &'static str,
    flags: &'static [&'static str],
    ends: &'static str,
    exts: &'static [&'static str],
}

const RUNNERS: [Runner; 3] = [
    Runner {
        program: "bash",
        flags: &[],
        ends: ".sh",
        exts: &[".sh"],
    },
    Runner {
        program: "zsh",
        flags: &[],
        ends: ".zsh",
        exts: &[".sh", ".zsh"],
    },
    Runner {
        program: "python3",
        flags: &["-I"],
        ends: ".py",
        exts: &[".py"],
    },
];

impl Runner {
    fn script_of<'a>(&self, words: &'a [String]) -> Option<&'a str> {
        let (program, rest) = words.split_first()?;
        let flags = rest.get(..self.flags.len())?;
        let script = rest.get(self.flags.len())?;
        (program == self.program
            && flags == self.flags
            && !script.starts_with('-')
            && self.exts.iter().any(|ext| script.ends_with(ext)))
        .then_some(script.as_str())
    }

    fn form(&self, script: &str) -> String {
        let mut words = vec![self.program];
        words.extend(self.flags);
        words.push(script);
        words.join(" ")
    }
}

pub(crate) struct Scripts<'a>(pub(crate) &'a ToolCall<'a>);

impl Scripts<'_> {
    pub(crate) fn runs(&self, words: &[String]) -> bool {
        RUNNERS
            .iter()
            .filter_map(|runner| runner.script_of(words))
            .any(|script| self.is_own(script))
    }

    pub(crate) fn form_for(&self, path: &str) -> Option<String> {
        RUNNERS
            .iter()
            .find(|runner| path.ends_with(runner.ends))
            .filter(|_| self.is_own(path))
            .map(|runner| runner.form(path))
    }

    fn is_own(&self, script: &str) -> bool {
        let ToolCall { limits, cwd, .. } = self.0;
        limits.spec.scripts
            && !script.split(['/', '\\']).any(|part| part == "..")
            && limits.may_write(script, cwd)
            && limits.is_tracked(script, cwd)
    }
}
