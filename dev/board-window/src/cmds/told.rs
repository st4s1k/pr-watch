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

/// The call's words for a press of the devboard: stdout when it ended well, else all it said as the error
pub fn press((code, out, err): Told) -> Result<String, String> {
    if code == 0 { Ok(out.trim_end().to_string()) } else { Err(format!("{out}{err}").trim_end().to_string()) }
}
