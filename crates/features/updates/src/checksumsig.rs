use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_types::hex::Hex;
use ring::signature::{self, UnparsedPublicKey};

const RELEASE_PUBLIC_KEY: Option<&str> = Some("YSLjKNyhzQP6WPK38UPmxEf6sgHtvKIa1me3YefXu9E=");
const KEY_LEN: usize = 32;
const SIG_LEN: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecksumKey([u8; KEY_LEN]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChecksumTrust {
    Disabled,
    Required(ChecksumKey),
    Misconfigured(String),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChecksumSigError {
    #[error("the verifying key is invalid: {0}")]
    InvalidKey(String),
    #[error("the checksum signature is not valid base64")]
    BadEncoding,
    #[error("the checksum signature must be 64 bytes, got {0}")]
    WrongLength(usize),
    #[error("the checksum signature does not match the release signing key")]
    Mismatch,
}

impl ChecksumKey {
    #[cfg(test)]
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn parse(raw: &str) -> Result<Self, ChecksumSigError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ChecksumSigError::InvalidKey("key is empty".into()));
        }
        let decoded = if trimmed.len() == KEY_LEN * 2
            && trimmed.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            Hex::decode(trimmed).map_err(|_| ChecksumSigError::InvalidKey("invalid hex".into()))?
        } else {
            STANDARD
                .decode(trimmed)
                .map_err(|_| ChecksumSigError::InvalidKey("not valid hex or base64".into()))?
        };
        let bytes: [u8; KEY_LEN] = decoded.try_into().map_err(|got: Vec<u8>| {
            ChecksumSigError::InvalidKey(format!("expected {KEY_LEN} bytes, got {}", got.len()))
        })?;
        Ok(Self(bytes))
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> Result<(), ChecksumSigError> {
        let text = std::str::from_utf8(signature)
            .map_err(|_| ChecksumSigError::BadEncoding)?
            .trim();
        let decoded = STANDARD
            .decode(text)
            .map_err(|_| ChecksumSigError::BadEncoding)?;
        if decoded.len() != SIG_LEN {
            return Err(ChecksumSigError::WrongLength(decoded.len()));
        }
        UnparsedPublicKey::new(&signature::ED25519, &self.0)
            .verify(message, &decoded)
            .map_err(|_| ChecksumSigError::Mismatch)
    }
}

impl ChecksumTrust {
    fn test_override(allowed: bool) -> Option<String> {
        if !allowed {
            return None;
        }
        std::env::var("PRW_UPDATE_PUBLIC_KEY").ok()
    }

    pub fn embedded() -> Self {
        if let Some(raw) = Self::test_override(cfg!(any(test, debug_assertions))) {
            return Self::from_raw(Some(&raw));
        }
        Self::from_raw(option_env!("PRW_UPDATE_PUBLIC_KEY").or(RELEASE_PUBLIC_KEY))
    }

    pub fn from_raw(raw: Option<&str>) -> Self {
        let Some(trimmed) = raw.map(str::trim).filter(|text| !text.is_empty()) else {
            return Self::Disabled;
        };
        match ChecksumKey::parse(trimmed) {
            Ok(key) => Self::Required(key),
            Err(why) => Self::Misconfigured(why.to_string()),
        }
    }
}

#[cfg(test)]
#[path = "tests/checksumsig.rs"]
mod tests;
