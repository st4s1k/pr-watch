use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const SETTLE: &str = "settle-mod";
const TICKETBOARD: &str = "ticketboard/ticketboard";
const FOLDERS: [&str; 2] = [SETTLE, TICKETBOARD];
const TYPES_COPY: &str = "settle-mod/plugin-types";

#[derive(Debug, PartialEq)]
pub enum TypesGiven {
    AlreadyThere,
    NoCopy,
    Copied { from_claude_code: Option<String> },
}

pub struct ClaudeMod {
    pub name: String,
    pub folder: PathBuf,
    types_copy: PathBuf,
}

impl ClaudeMod {
    fn name_of(folder: &str) -> String {
        format!("dev/{folder}")
    }

    fn at(tools: &Path, folder: &str) -> Self {
        Self {
            name: Self::name_of(folder),
            folder: tools.join(folder),
            types_copy: tools.join(TYPES_COPY),
        }
    }

    pub fn settle(tools: &Path) -> Self {
        Self::at(tools, SETTLE)
    }

    pub fn all(tools: &Path) -> [Self; 2] {
        FOLDERS.map(|folder| Self::at(tools, folder))
    }

    pub fn any_holds(path: &str) -> bool {
        FOLDERS
            .iter()
            .any(|folder| Path::new(path).starts_with(Self::name_of(folder)))
    }

    pub fn give_types(&self) -> io::Result<TypesGiven> {
        let types = self.folder.join(".claude-plugin/types");
        if types.join("tsconfig.json").is_file() {
            return Ok(TypesGiven::AlreadyThere);
        }
        if !self.types_copy.join("tsconfig.json").is_file() {
            return Ok(TypesGiven::NoCopy);
        }
        Self::copy_tree(&self.types_copy, &types)?;
        fs::write(types.join(".gitignore"), "*\n")?;
        let head = fs::read_to_string(types.join("claude-code/index.d.ts"))?;
        Ok(TypesGiven::Copied {
            from_claude_code: head.lines().next().and_then(Self::written_by),
        })
    }

    fn written_by(first_line: &str) -> Option<String> {
        let (_, version) = first_line.strip_suffix('.')?.rsplit_once("Claude Code ")?;
        (version.starts_with(|c: char| c.is_ascii_digit()) && !version.contains(' '))
            .then(|| version.to_string())
    }

    fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                Self::copy_tree(&entry.path(), &target)?;
            } else {
                fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }
}
