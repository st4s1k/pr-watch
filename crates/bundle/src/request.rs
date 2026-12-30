use crate::BundleError;
use prw_types::System;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Plain,
    Plus,
}

impl Edition {
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "PR Watch",
            Self::Plus => "PR Watch Plus",
        }
    }

    pub fn executable(self) -> &'static str {
        self.name()
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Plain => "PR-Watch",
            Self::Plus => "PR-Watch-Plus",
        }
    }

    pub fn bundle_id(self) -> &'static str {
        match self {
            Self::Plain => "dev.prwatch.app",
            Self::Plus => "dev.prwatch.plus",
        }
    }

    pub fn feature_args(self, linked: bool) -> &'static [&'static str] {
        match self {
            Self::Plus => &[],
            Self::Plain => {
                if linked {
                    &[]
                } else {
                    &["--no-default-features"]
                }
            }
        }
    }

    pub fn ships_standalone_tools(self) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    Arm64,
    X86_64,
}

impl Arch {
    pub fn parse(word: &str) -> Result<Self, BundleError> {
        match word {
            "arm64" => Ok(Self::Arm64),
            "x86_64" => Ok(Self::X86_64),
            other => Err(BundleError::Failed(format!("no Rust target for {other}"))),
        }
    }

    pub fn host() -> Result<Self, BundleError> {
        match std::env::consts::ARCH {
            "aarch64" => Ok(Self::Arm64),
            "x86_64" => Ok(Self::X86_64),
            other => Err(BundleError::Failed(format!("no Rust target for {other}"))),
        }
    }

    pub fn triple(self) -> &'static str {
        self.triple_for(System::Mac)
    }

    pub fn triple_for(self, system: System) -> &'static str {
        match (self, system) {
            (Self::Arm64, System::Mac) => "aarch64-apple-darwin",
            (Self::X86_64, System::Mac) => "x86_64-apple-darwin",
            (Self::Arm64, System::Linux) => "aarch64-unknown-linux-gnu",
            (Self::X86_64, System::Linux) => "x86_64-unknown-linux-gnu",
            (Self::Arm64, System::Windows) => "aarch64-pc-windows-msvc",
            (Self::X86_64, System::Windows) => "x86_64-pc-windows-msvc",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Arm64 => "arm64",
            Self::X86_64 => "x86_64",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Help,
    List,
    Sign,
    Build,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    Plus,
    ReviewsOnly,
    Version,
    Out,
    Arch,
    NoDmg,
    Link,
    List,
    Sign,
    Compile,
    Help,
}

impl Flag {
    fn parse(word: &str) -> Result<Self, BundleError> {
        match word {
            "--plus" => Ok(Self::Plus),
            "--reviews-only" => Ok(Self::ReviewsOnly),
            "--version" => Ok(Self::Version),
            "--out" => Ok(Self::Out),
            "--arch" => Ok(Self::Arch),
            "--no-dmg" => Ok(Self::NoDmg),
            "--link" => Ok(Self::Link),
            "--list" => Ok(Self::List),
            "--sign" => Ok(Self::Sign),
            "--compile" => Ok(Self::Compile),
            "-h" | "--help" => Ok(Self::Help),
            other => Err(BundleError::Usage(format!(
                "unknown option {other} (see prw-bundle --help)"
            ))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildRequest {
    pub system: System,
    pub edition: Edition,
    pub version: Option<String>,
    pub out: Option<PathBuf>,
    pub archs: Vec<String>,
    pub dmg: bool,
    pub link: Option<PathBuf>,
    pub compile_only: bool,
    pub sign_files: Vec<PathBuf>,
    pub action: Action,
}

impl BuildRequest {
    const HELP: &'static str = "\
Builds the desktop app and its release files.
  prw-bundle [--plus | --reviews-only] [--version vX.Y.Z] [--out DIR] [--arch \"arm64 x86_64\"] [--no-dmg]
  prw-bundle --link <path>.app
  prw-bundle --list
  prw-bundle --sign <file>...
  prw-bundle --compile [--plus | --reviews-only] [--version vX.Y.Z] [--arch \"arm64 x86_64\"]
  prw-bundle --help
";

    pub fn default_archs(system: System) -> Vec<String> {
        match system {
            System::Mac => vec!["arm64".to_string(), "x86_64".to_string()],
            System::Linux | System::Windows => vec!["x86_64".to_string()],
        }
    }

    fn take_value(
        iter: &mut impl Iterator<Item = String>,
        missing: &str,
    ) -> Result<String, BundleError> {
        match iter.next() {
            Some(val) if !val.is_empty() => Ok(val),
            _ => Err(BundleError::Usage(missing.to_string())),
        }
    }

    fn parse_archs(raw: &str) -> Result<Vec<String>, BundleError> {
        let parsed: Vec<String> = raw.split_whitespace().map(String::from).collect();
        if parsed.is_empty() {
            return Err(BundleError::Usage(
                "--arch needs arm64, x86_64 or both".to_string(),
            ));
        }
        let mut seen = HashSet::with_capacity(parsed.len());
        for arch in &parsed {
            if !seen.insert(arch.as_str()) {
                return Err(BundleError::Usage(format!(
                    "--arch lists {arch} more than once"
                )));
            }
        }
        Ok(parsed)
    }

    fn help_request(system: System) -> Self {
        Self {
            system,
            edition: Edition::Plain,
            version: None,
            out: None,
            archs: Self::default_archs(system),
            dmg: system == System::Mac,
            link: None,
            compile_only: false,
            sign_files: Vec::new(),
            action: Action::Help,
        }
    }

    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, BundleError> {
        Self::parse_for(args, System::current())
    }

    pub fn parse_for(
        args: impl IntoIterator<Item = String>,
        system: System,
    ) -> Result<Self, BundleError> {
        let mut plus = false;
        let mut reviews_only = false;
        let mut version = None;
        let mut out = None;
        let mut archs = Self::default_archs(system);
        let mut dmg = system == System::Mac;
        let mut link = None;
        let mut list = false;
        let mut sign = false;
        let mut sign_files = Vec::new();
        let mut compile_only = false;

        let mut iter = args.into_iter();
        while let Some(arg) = iter.next() {
            if sign && !arg.starts_with('-') {
                sign_files.push(PathBuf::from(arg));
                continue;
            }
            match Flag::parse(&arg)? {
                Flag::Plus => plus = true,
                Flag::ReviewsOnly => reviews_only = true,
                Flag::Version => {
                    version = Some(Self::take_value(&mut iter, "--version needs vX.Y.Z")?);
                }
                Flag::Out => {
                    out = Some(PathBuf::from(Self::take_value(
                        &mut iter,
                        "--out needs a folder",
                    )?));
                }
                Flag::Arch => {
                    let raw = Self::take_value(&mut iter, "--arch needs arm64, x86_64 or both")?;
                    archs = Self::parse_archs(&raw)?;
                }
                Flag::NoDmg => dmg = false,
                Flag::Link => {
                    link = Some(PathBuf::from(Self::take_value(
                        &mut iter,
                        "--link needs the path of the app",
                    )?));
                }
                Flag::List => list = true,
                Flag::Sign => sign = true,
                Flag::Compile => compile_only = true,
                Flag::Help => return Ok(Self::help_request(system)),
            }
        }

        if plus && reviews_only {
            return Err(BundleError::Usage(
                "choose at most one of --plus or --reviews-only".to_string(),
            ));
        }

        if link.is_some() && system != System::Mac {
            return Err(BundleError::Usage("--link requires macOS".to_string()));
        }

        if sign && sign_files.is_empty() {
            return Err(BundleError::Usage(
                "--sign needs at least one file".to_string(),
            ));
        }

        let edition = if plus { Edition::Plus } else { Edition::Plain };

        let action = if sign {
            Action::Sign
        } else if list {
            Action::List
        } else {
            Action::Build
        };

        Ok(Self {
            system,
            edition,
            version,
            out,
            archs,
            dmg,
            link,
            compile_only,
            sign_files,
            action,
        })
    }

    pub fn binary_name(&self, base: &str) -> String {
        match self.system {
            System::Windows => format!("{base}.exe"),
            System::Mac | System::Linux => base.to_string(),
        }
    }

    pub fn primary_arch_name(&self) -> &str {
        self.archs.first().map_or("x86_64", String::as_str)
    }

    pub fn title(&self) -> String {
        if let Some(link) = &self.link {
            if let Some(name) = link.file_name().and_then(OsStr::to_str) {
                return name
                    .strip_suffix(".app")
                    .filter(|stem| !stem.is_empty())
                    .unwrap_or(name)
                    .to_string();
            }
        }
        self.edition.name().to_string()
    }

    pub fn executable(&self) -> &'static str {
        self.edition.executable()
    }

    pub fn bundle_id(&self) -> &'static str {
        if self.link.is_some() {
            "dev.prwatch.checkout"
        } else {
            self.edition.bundle_id()
        }
    }

    pub fn resolved_archs(&self) -> Result<Vec<Arch>, BundleError> {
        if self.link.is_some() {
            return Ok(vec![Arch::host()?]);
        }
        if self.archs.is_empty() {
            return Err(BundleError::Usage(
                "--arch needs arm64, x86_64 or both".to_string(),
            ));
        }
        let mut out = Vec::with_capacity(self.archs.len());
        for word in &self.archs {
            let arch = Arch::parse(word)?;
            if out.contains(&arch) {
                return Err(BundleError::Usage(format!(
                    "--arch lists {} more than once",
                    arch.name()
                )));
            }
            out.push(arch);
        }
        if self.system != System::Mac && out.len() > 1 {
            return Err(BundleError::Usage(
                "Linux and Windows builds take one --arch".to_string(),
            ));
        }
        Ok(out)
    }

    pub fn wants_dmg(&self) -> bool {
        self.system == System::Mac && self.link.is_none() && self.dmg
    }

    pub fn out_dir(&self, repo_dir: &Path) -> PathBuf {
        self.out.clone().unwrap_or_else(|| repo_dir.join("dist"))
    }

    pub fn help_text() -> &'static str {
        Self::HELP
    }
}
