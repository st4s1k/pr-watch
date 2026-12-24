use crate::BundleError;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Plain,
    Plus,
    Dev,
}

impl Edition {
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "PR Watch",
            Self::Plus => "PR Watch Plus",
            Self::Dev => "PR Watch (Dev)",
        }
    }

    pub fn executable(self) -> &'static str {
        self.name()
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Plain => "PR-Watch",
            Self::Plus => "PR-Watch-Plus",
            Self::Dev => "PR-Watch-Dev",
        }
    }

    pub fn bundle_id(self) -> &'static str {
        match self {
            Self::Plain => "dev.prwatch.app",
            Self::Plus => "dev.prwatch.plus",
            Self::Dev => "local.pr-watch.dev-edition",
        }
    }

    pub fn feature_args(self, linked: bool) -> &'static [&'static str] {
        match self {
            Self::Dev => &["--features", "dev"],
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
        match self {
            Self::Plain | Self::Plus => true,
            Self::Dev => false,
        }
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
        match self {
            Self::Arm64 => "aarch64-apple-darwin",
            Self::X86_64 => "x86_64-apple-darwin",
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
    Build,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    Dev,
    Plus,
    ReviewsOnly,
    Version,
    Out,
    Arch,
    NoDmg,
    Link,
    List,
    Compile,
    Help,
}

impl Flag {
    fn parse(word: &str) -> Result<Self, BundleError> {
        match word {
            "--dev" => Ok(Self::Dev),
            "--plus" => Ok(Self::Plus),
            "--reviews-only" => Ok(Self::ReviewsOnly),
            "--version" => Ok(Self::Version),
            "--out" => Ok(Self::Out),
            "--arch" => Ok(Self::Arch),
            "--no-dmg" => Ok(Self::NoDmg),
            "--link" => Ok(Self::Link),
            "--list" => Ok(Self::List),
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
    pub edition: Edition,
    pub version: Option<String>,
    pub out: Option<PathBuf>,
    pub archs: Vec<String>,
    pub dmg: bool,
    pub link: Option<PathBuf>,
    pub compile_only: bool,
    pub action: Action,
}

impl BuildRequest {
    const HELP: &'static str = "\
Builds the desktop app and, for a release, its DMG.
  prw-bundle [--plus | --reviews-only | --dev] [--version vX.Y.Z] [--out DIR] [--arch \"arm64 x86_64\"] [--no-dmg]
  prw-bundle --link <path>.app
  prw-bundle --list
  prw-bundle --compile [--plus | --reviews-only | --dev] [--version vX.Y.Z] [--arch \"arm64 x86_64\"]
  prw-bundle --help
";

    fn take_value(
        iter: &mut impl Iterator<Item = String>,
        missing: &str,
    ) -> Result<String, BundleError> {
        match iter.next() {
            Some(val) if !val.is_empty() => Ok(val),
            _ => Err(BundleError::Usage(missing.to_string())),
        }
    }

    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, BundleError> {
        let mut dev = false;
        let mut plus = false;
        let mut reviews_only = false;
        let mut version = None;
        let mut out = None;
        let mut archs = vec!["arm64".to_string(), "x86_64".to_string()];
        let mut dmg = true;
        let mut link = None;
        let mut list = false;
        let mut compile_only = false;

        let mut iter = args.into_iter();
        while let Some(arg) = iter.next() {
            match Flag::parse(&arg)? {
                Flag::Dev => dev = true,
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
                    archs = raw.split_whitespace().map(String::from).collect();
                }
                Flag::NoDmg => dmg = false,
                Flag::Link => {
                    link = Some(PathBuf::from(Self::take_value(
                        &mut iter,
                        "--link needs the path of the app",
                    )?));
                }
                Flag::List => list = true,
                Flag::Compile => compile_only = true,
                Flag::Help => {
                    return Ok(Self {
                        edition: Edition::Plain,
                        version: None,
                        out: None,
                        archs: vec!["arm64".to_string(), "x86_64".to_string()],
                        dmg: true,
                        link: None,
                        compile_only: false,
                        action: Action::Help,
                    });
                }
            }
        }

        if usize::from(dev) + usize::from(plus) + usize::from(reviews_only) > 1 {
            return Err(BundleError::Usage(
                "choose at most one of --dev, --plus, or --reviews-only".to_string(),
            ));
        }

        let edition = if dev {
            Edition::Dev
        } else if plus {
            Edition::Plus
        } else {
            Edition::Plain
        };

        let action = if list { Action::List } else { Action::Build };

        Ok(Self {
            edition,
            version,
            out,
            archs,
            dmg,
            link,
            compile_only,
            action,
        })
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
        self.archs.iter().map(|word| Arch::parse(word)).collect()
    }

    pub fn wants_dmg(&self) -> bool {
        self.link.is_none() && self.dmg
    }

    pub fn out_dir(&self, repo_dir: &Path) -> PathBuf {
        self.out.clone().unwrap_or_else(|| repo_dir.join("dist"))
    }

    pub fn help_text() -> &'static str {
        Self::HELP
    }
}
