use crate::BundleError;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_types::hex::Hex;
use prw_types::safefile::SafeFile;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub const SIGN_KEY_ENV: &str = "PR_WATCH_UPDATE_SIGN_KEY";
const SEED_LEN: usize = 32;

pub struct ChecksumSigner(Ed25519KeyPair);

impl ChecksumSigner {
    pub fn from_env() -> Result<Self, BundleError> {
        let raw = std::env::var(SIGN_KEY_ENV)
            .map_err(|_| BundleError::Failed(format!("{SIGN_KEY_ENV} is not set")))?;
        Self::from_raw(&raw)
    }

    pub fn from_raw(raw: &str) -> Result<Self, BundleError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BundleError::Failed("signing key is empty".to_string()));
        }
        let loaded;
        let material = if !trimmed.contains('\n') && Path::new(trimmed).is_file() {
            loaded = fs::read_to_string(trimmed).map_err(|err| {
                BundleError::Failed(format!("read signing key file {trimmed}: {err}"))
            })?;
            loaded.trim()
        } else {
            trimmed
        };
        let pair = Self::parse_keypair(material)?;
        Ok(Self(pair))
    }

    fn parse_keypair(material: &str) -> Result<Ed25519KeyPair, BundleError> {
        if material.starts_with("-----BEGIN") {
            let body: String = material
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("-----"))
                .collect();
            let der = STANDARD
                .decode(body)
                .map_err(|_| BundleError::Failed("signing key PEM is not valid base64".into()))?;
            return Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der)
                .map_err(|_| BundleError::Failed("signing key is not a valid Ed25519 key".into()));
        }
        if material.len() == SEED_LEN * 2 && material.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let seed = Hex::decode(material)
                .map_err(|_| BundleError::Failed("signing key hex is invalid".into()))?;
            return Ed25519KeyPair::from_seed_unchecked(&seed)
                .map_err(|_| BundleError::Failed("signing key is not a valid Ed25519 key".into()));
        }
        let decoded = STANDARD.decode(material).map_err(|_| {
            BundleError::Failed("signing key is not valid hex, base64, or PEM".into())
        })?;
        if decoded.len() == SEED_LEN {
            Ed25519KeyPair::from_seed_unchecked(&decoded)
                .map_err(|_| BundleError::Failed("signing key is not a valid Ed25519 key".into()))
        } else {
            Ed25519KeyPair::from_pkcs8_maybe_unchecked(&decoded)
                .map_err(|_| BundleError::Failed("signing key is not a valid Ed25519 key".into()))
        }
    }

    pub fn public_key_base64(&self) -> String {
        STANDARD.encode(self.0.public_key().as_ref())
    }

    pub fn sign_bytes(&self, bytes: &[u8]) -> String {
        format!("{}\n", STANDARD.encode(self.0.sign(bytes).as_ref()))
    }

    pub fn sign_file(&self, path: &Path) -> Result<PathBuf, BundleError> {
        let bytes = fs::read(path)
            .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
        let signature = self.sign_bytes(&bytes);
        let mut sig_name = OsString::from(path.as_os_str());
        sig_name.push(".sig");
        let sig_path = PathBuf::from(sig_name);
        SafeFile::write(&sig_path, signature.as_bytes())
            .map_err(|err| BundleError::Failed(format!("write {}: {err}", sig_path.display())))?;
        Ok(sig_path)
    }
}
