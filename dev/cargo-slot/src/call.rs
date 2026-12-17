use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

const VERSION_ASKS: [&str; 4] = ["-vV", "-V", "-v", "--version"];

pub struct Call<'a> {
    pub args: &'a [OsString],
}

impl Call<'_> {
    pub fn asks(&self) -> bool {
        self.args.iter().any(|arg| {
            let arg = arg.to_string_lossy();
            VERSION_ASKS.contains(&arg.as_ref()) || arg == "-" || arg.starts_with("--print")
        })
    }
}

const TASKPOLICY: &str = "/usr/sbin/taskpolicy";
const ENV: &str = "/usr/bin/env";

impl Call<'_> {
    pub fn command(program: &OsString, rest: &[OsString]) -> Command {
        let policy = std::env::var_os("PRW_TASKPOLICY").unwrap_or_else(|| TASKPOLICY.into());
        if Path::new(&policy).is_file() {
            let mut command = Command::new(policy);
            command.args(["-c", "utility"]);
            let library: Vec<OsString> = std::env::vars_os()
                .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"DYLD_"))
                .map(|(mut name, value)| {
                    name.push("=");
                    name.push(value);
                    name
                })
                .collect();
            if !library.is_empty() {
                command.arg(ENV).args(library);
            }
            command.arg(program).args(rest);
            command
        } else {
            let mut command = Command::new(program);
            command.args(rest);
            command
        }
    }
}
