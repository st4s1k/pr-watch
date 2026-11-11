// What a command said and how it ended, for the commands a test calls with no process around them (groom, docsweep): the exit
// status, stdout, stderr.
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
