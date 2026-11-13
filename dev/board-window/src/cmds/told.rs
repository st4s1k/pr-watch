// What a command said and how it ended, for the commands a test calls with no process around them (groom, docsweep): the exit
// status, stdout, stderr.
use crate::error::Error;

pub type Told = (i32, String, String);

/// It ended well and printed `text` (a line ends with its own newline)
pub fn said(text: String) -> Told {
    (0, text, String::new())
}

/// It ended with `code` and one line on stderr
pub fn failed(code: i32, line: String) -> Told {
    (code, String::new(), format!("{line}\n"))
}

/// The call's words printed; its exit status
pub fn print((code, out, err): Told) -> i32 {
    print!("{out}");
    eprint!("{err}");
    code
}

/// The call's words for a press of the devboard: stdout when it ended well, else all it said as the error. The parts it
/// wraps are not converted yet, so their words are `Part`: a refusal of theirs is not a wrong call, whatever its code
pub fn press((code, out, err): Told) -> Result<String, Error> {
    if code == 0 {
        return Ok(out.trim_end().to_string());
    }
    Err(Error::Part(format!("{out}{err}").trim_end().to_string()))
}

/// What a call run in this process printed, its last newline off; its errors go on the pane, as from a process of its own
pub fn printed((_, out, err): Told) -> String {
    eprint!("{err}");
    out.trim_end_matches('\n').to_string()
}

/// `part`'s answer; none when it panicked (the panic says itself on the pane). For a part that ran in a process of its own
/// before it moved here: it still cannot end its caller
pub fn survived<T>(part: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(part)).ok()
}
