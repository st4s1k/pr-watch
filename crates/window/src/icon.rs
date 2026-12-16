use eframe::egui;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use num_traits::ToPrimitive;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

const ICNS_CHUNKS: [([u8; 4], u32); 10] = [
    (*b"icp4", 16),
    (*b"icp5", 32),
    (*b"ic11", 32),
    (*b"ic12", 64),
    (*b"ic07", 128),
    (*b"ic13", 256),
    (*b"ic08", 256),
    (*b"ic14", 512),
    (*b"ic09", 512),
    (*b"ic10", 1024),
];

const ICO_SIZES: [u32; 4] = [16, 32, 48, 256];

const DEFAULT_PNG_SIZE: u32 = 1024;
const WINDOW_ICON_SIZE: u32 = 256;

#[derive(Debug)]
pub enum IconError {
    InvalidSize(u32),
    Svg(resvg::usvg::Error),
    Encode(image::ImageError),
    Io(std::io::Error),
    UnsupportedFormat(String),
}

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSize(size) => write!(f, "icon size must be positive, got {size}"),
            Self::Svg(err) => write!(f, "could not parse icon SVG: {err}"),
            Self::Encode(err) => write!(f, "could not encode icon image: {err}"),
            Self::Io(err) => write!(f, "could not write icon file: {err}"),
            Self::UnsupportedFormat(ext) if ext.is_empty() => {
                f.write_str("missing icon file extension; use .icns, .ico, or .png")
            }
            Self::UnsupportedFormat(ext) => {
                write!(
                    f,
                    "unsupported icon format `.{ext}`; use .icns, .ico, or .png"
                )
            }
        }
    }
}

impl std::error::Error for IconError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Svg(err) => Some(err),
            Self::Encode(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidSize(_) | Self::UnsupportedFormat(_) => None,
        }
    }
}

impl From<resvg::usvg::Error> for IconError {
    fn from(err: resvg::usvg::Error) -> Self {
        Self::Svg(err)
    }
}

impl From<image::ImageError> for IconError {
    fn from(err: image::ImageError) -> Self {
        Self::Encode(err)
    }
}

impl From<std::io::Error> for IconError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

pub struct AppIcon;

impl AppIcon {
    pub const SVG: &str = include_str!("../assets/icon.svg");
    pub const PLUS_SVG: &str = include_str!("../assets/icon-plus.svg");
    #[cfg(feature = "dev")]
    pub const DEV_SVG: &str = include_str!("../assets/icon-dev.svg");
    pub const TEMPLATE_SVG: &str = include_str!("../assets/icon-template.svg");

    pub fn active_svg() -> &'static str {
        #[cfg(feature = "dev")]
        {
            Self::DEV_SVG
        }
        #[cfg(all(feature = "plus", not(feature = "dev")))]
        {
            Self::PLUS_SVG
        }
        #[cfg(not(feature = "plus"))]
        {
            Self::SVG
        }
    }

    pub fn render_rgba(svg: &str, size: u32) -> Result<Vec<u8>, IconError> {
        if size == 0 {
            return Err(IconError::InvalidSize(size));
        }
        let tree = Tree::from_str(svg, &Options::default())?;
        let mut pixmap = Pixmap::new(size, size).ok_or(IconError::InvalidSize(size))?;
        let tree_size = tree.size();
        let side = size.to_f32().unwrap_or_default();
        let transform = Transform::from_scale(side / tree_size.width(), side / tree_size.height());
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        let mut rgba = Vec::with_capacity(pixmap.data().len());
        for pixel in pixmap.pixels() {
            if pixel.alpha() == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let c = pixel.demultiply();
                rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
            }
        }
        Ok(rgba)
    }

    pub fn render_png(svg: &str, size: u32) -> Result<Vec<u8>, IconError> {
        let rgba = Self::render_rgba(svg, size)?;
        let mut out = Vec::new();
        PngEncoder::new(&mut out).write_image(&rgba, size, size, ExtendedColorType::Rgba8)?;
        Ok(out)
    }

    pub fn window_icon() -> egui::IconData {
        match Self::render_rgba(Self::active_svg(), WINDOW_ICON_SIZE) {
            Ok(rgba) => egui::IconData {
                rgba,
                width: WINDOW_ICON_SIZE,
                height: WINDOW_ICON_SIZE,
            },
            Err(_) => egui::IconData::default(),
        }
    }

    pub fn write_png(path: &Path, size: u32) -> Result<(), IconError> {
        let png = Self::render_png(Self::active_svg(), size)?;
        Self::save_bytes(path, &png)
    }

    pub fn write_icns(path: &Path) -> Result<(), IconError> {
        let mut rendered: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for (_, size) in ICNS_CHUNKS {
            if let Entry::Vacant(slot) = rendered.entry(size) {
                slot.insert(Self::render_png(Self::active_svg(), size)?);
            }
        }
        let body_len: usize = ICNS_CHUNKS
            .iter()
            .map(|(_, size)| 8 + rendered[size].len())
            .sum();
        let total_len = 8 + body_len;
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(b"icns");
        out.extend_from_slice(&u32::try_from(total_len).unwrap_or(u32::MAX).to_be_bytes());
        for (tag, size) in ICNS_CHUNKS {
            let png = &rendered[&size];
            out.extend_from_slice(&tag);
            let chunk_len = u32::try_from(8 + png.len()).unwrap_or(u32::MAX);
            out.extend_from_slice(&chunk_len.to_be_bytes());
            out.extend_from_slice(png);
        }
        Self::save_bytes(path, &out)
    }

    pub fn write_ico(path: &Path) -> Result<(), IconError> {
        let mut frames = Vec::with_capacity(ICO_SIZES.len());
        for size in ICO_SIZES {
            let png = Self::render_png(Self::active_svg(), size)?;
            frames.push(IcoFrame::with_encoded(
                png,
                size,
                size,
                ExtendedColorType::Rgba8,
            )?);
        }
        let mut out = Vec::new();
        IcoEncoder::new(&mut out).encode_images(&frames)?;
        Self::save_bytes(path, &out)
    }

    pub fn write_file(path: &Path, size: Option<u32>) -> Result<(), IconError> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        if ext.eq_ignore_ascii_case("icns") {
            Self::write_icns(path)
        } else if ext.eq_ignore_ascii_case("ico") {
            Self::write_ico(path)
        } else if ext.eq_ignore_ascii_case("png") {
            Self::write_png(path, size.unwrap_or(DEFAULT_PNG_SIZE))
        } else {
            Err(IconError::UnsupportedFormat(ext.to_string()))
        }
    }

    fn save_bytes(path: &Path, bytes: &[u8]) -> Result<(), IconError> {
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, bytes)?;
        Ok(())
    }
}
