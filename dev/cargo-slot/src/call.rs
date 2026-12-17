use std::ffi::OsString;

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
