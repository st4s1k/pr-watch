#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("invalid hex")]
pub struct BadHex;

pub struct Hex;

impl Hex {
    pub fn decode(hex: &str) -> Result<Vec<u8>, BadHex> {
        let (chunks, rest) = hex.as_bytes().as_chunks::<2>();
        if !rest.is_empty() {
            return Err(BadHex);
        }
        let mut out = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            let text = std::str::from_utf8(chunk).map_err(|_| BadHex)?;
            let byte = u8::from_str_radix(text, 16).map_err(|_| BadHex)?;
            out.push(byte);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "tests/hex.rs"]
mod tests;
