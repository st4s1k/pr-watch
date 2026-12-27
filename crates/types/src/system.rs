#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Linux,
    Windows,
}

impl System {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    pub const fn file_manager(self) -> &'static str {
        match self {
            Self::Mac => "Finder",
            Self::Windows => "File Explorer",
            Self::Linux => "your file manager",
        }
    }

    pub const fn this_computer(self) -> &'static str {
        match self {
            Self::Mac => "this Mac",
            Self::Linux | Self::Windows => "this computer",
        }
    }

    pub const fn the_computer(self) -> &'static str {
        match self {
            Self::Mac => "the Mac",
            Self::Linux | Self::Windows => "this computer",
        }
    }

    pub const fn os_name(self) -> &'static str {
        match self {
            Self::Mac => "macOS",
            Self::Linux | Self::Windows => "your system",
        }
    }
}

#[cfg(test)]
#[path = "tests/system.rs"]
mod tests;
