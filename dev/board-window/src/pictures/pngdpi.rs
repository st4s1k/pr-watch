// A PNG's size in CSS px and its dpi: the scale comes from its pHYs chunk (144 dpi is a 2x shot), and a shot gets 144 dpi so
// Preview shows it at real size. Port of pictures/sidebyside.ts's pngSize and withDpi.
use crate::Error;
const PNG: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

/// A PNG's size and dpi
pub struct PngDpi;

impl PngDpi {
    fn be(data: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
    }

    /// Python's round: a half goes to the even number
    fn round(x: f64) -> u32 {
        x.round_ties_even() as u32
    }

    /// (width, height) in CSS px: the PNG's pixels over its scale, the one given, else 2 at 144 dpi and 1 with no dpi (its pHYs
    /// chunk). `file`: its name in the refusal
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
                // unit 1: pixels per metre
                scale = Some(if data[at + 16] == 1 {
                    Self::round(Self::be(data, at + 8) as f64 * 0.0254 / 72.0).max(1)
                } else {
                    1
                });
            }
            if kind == b"pHYs" || kind == b"IDAT" {
                break; // pHYs comes before the image data, or not at all
            }
            at += 12 + Self::be(data, at) as usize;
        }
        let scale = scale.unwrap_or(1) as f64;
        Ok((
            Self::round(width as f64 / scale),
            Self::round(height as f64 / scale),
        ))
    }

    /// The PNG with `dpi` in it (one pHYs chunk, after IHDR; an old one dropped)
    pub fn with_dpi(data: &[u8], dpi: u32) -> Vec<u8> {
        if data.len() < 8 {
            return data.to_vec(); // no PNG to change: the next reader says so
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
                let per_metre = Self::round(dpi as f64 / 0.0254).to_be_bytes();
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
