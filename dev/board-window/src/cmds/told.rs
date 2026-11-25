// What a command said and how it ended, for the commands a test calls with no process around them (groom, docsweep): the exit
// status, stdout, stderr.
use crate::error::Error;

/// What a command said: its exit status, stdout and stderr
#[derive(Debug, PartialEq)]
pub struct Told {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Told {
    /// It ended well and printed `text` (a line ends with its own newline)
    pub fn said(text: String) -> Told {
        Told {
            code: 0,
            out: text,
            err: String::new(),
        }
    }

    /// It ended with `code` and one line on stderr
    pub fn failed(code: i32, line: String) -> Told {
        Told {
            code,
            out: String::new(),
            err: format!("{line}\n"),
        }
    }

    /// The call's words printed; its exit status
    pub fn print(self) -> i32 {
        print!("{}", self.out);
        eprint!("{}", self.err);
        self.code
    }

    /// The call's words for a press of the devboard: stdout when it ended well, else all it said as the error. The parts it
    /// wraps are not converted yet, so their words are `Part`: a refusal of theirs is not a wrong call, whatever its code
    pub fn press(self) -> Result<String, Error> {
        if self.code == 0 {
            return Ok(self.out.trim_end().to_string());
        }
        Err(Error::Part(
            format!("{}{}", self.out, self.err).trim_end().to_string(),
        ))
    }

    /// What a call run in this process printed, its last newline off; its errors go on the pane, as from a process of its own
    pub fn printed(self) -> String {
        eprint!("{}", self.err);
        self.out.trim_end_matches('\n').to_string()
    }
}
