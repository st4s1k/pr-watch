use crate::error::Error;

#[derive(Debug, PartialEq)]
pub struct Told {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Told {
    pub fn said(text: String) -> Told {
        Told {
            code: 0,
            out: text,
            err: String::new(),
        }
    }

    pub fn failed(code: i32, mut line: String) -> Told {
        line.push('\n');
        Told {
            code,
            out: String::new(),
            err: line,
        }
    }

    pub fn print(self) -> i32 {
        print!("{}", self.out);
        eprint!("{}", self.err);
        self.code
    }

    pub fn press(self) -> Result<String, Error> {
        if self.code == 0 {
            return Ok(self.out.trim_end().to_string());
        }
        Err(Error::Part(
            format!("{}{}", self.out, self.err).trim_end().to_string(),
        ))
    }

    pub fn printed(self) -> String {
        eprint!("{}", self.err);
        self.out.trim_end_matches('\n').to_string()
    }
}
