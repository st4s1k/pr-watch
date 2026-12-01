use crate::Error;
use num_traits::ToPrimitive;
const PNG: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

pub struct PngDpi;

impl PngDpi {
    fn be(data: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    }

    fn round(x: f64) -> u32 {
        let end = if x > 0.0 { u32::MAX } else { 0 };
        x.round_ties_even().to_u32().unwrap_or(end)
    }

    pub fn size(data: &[u8], file: &str, scale: Option<u32>) -> Result<(u32, u32), Error> {
        if data.len() < 24 || data[..8] != PNG {
            return Err(Error::Unread(format!("{file}: not a PNG")));
        }
        let (width, height) = (Self::be(data, 16), Self::be(data, 20));
        let mut scale = scale.filter(|s| *s != 0);
        let mut at = 8;
        while scale.is_none() && at + 8 <= data.len() {
            let kind = &data[at + 4..at + 8];
            if kind == b"pHYs" && at + 17 <= data.len() {
                scale = Some(if data[at + 16] == 1 {
                    Self::round(f64::from(Self::be(data, at + 8)) * 0.0254 / 72.0).max(1)
                } else {
                    1
                });
            }
            if kind == b"pHYs" || kind == b"IDAT" {
                break;
            }
            at += 12 + Self::be(data, at) as usize;
        }
        let scale = f64::from(scale.unwrap_or(1));
        Ok((
            Self::round(f64::from(width) / scale),
            Self::round(f64::from(height) / scale),
        ))
    }

    pub fn with_dpi(data: &[u8], dpi: u32) -> Vec<u8> {
        if data.len() < 8 {
            return data.to_vec();
        }
        let mut out = data[..8].to_vec();
        let mut at = 8;
        while at + 8 <= data.len() {
            let kind = &data[at + 4..at + 8];
            let end = (at + 12 + Self::be(data, at) as usize).min(data.len());
            if kind != b"pHYs" {
                out.extend_from_slice(&data[at..end]);
            }
            if kind == b"IHDR" {
                let per_metre = Self::round(f64::from(dpi) / 0.0254).to_be_bytes();
                let mut chunk = vec![0, 0, 0, 9];
                chunk.extend_from_slice(b"pHYs");
                chunk.extend_from_slice(&per_metre);
                chunk.extend_from_slice(&per_metre);
                chunk.push(1);
                let crc = crc32fast::hash(&chunk[4..17]);
                chunk.extend_from_slice(&crc.to_be_bytes());
                out.extend_from_slice(&chunk);
            }
            at = end;
        }
        out
    }
}
