use image::{imageops, Rgba, RgbaImage};

const GAP: u32 = 8;
const MAX_WIDE: u32 = 4200;
const BETWEEN: Rgba<u8> = Rgba([128, 128, 128, 255]);

pub struct Cell {
    pub dark: bool,
    pub picture: RgbaImage,
}

pub struct Picture;

impl Picture {
    fn rows(cells: &[Cell]) -> Vec<Vec<&RgbaImage>> {
        let mut rows: Vec<Vec<&RgbaImage>> = Vec::new();
        for dark in [true, false] {
            let mut row: Vec<&RgbaImage> = Vec::new();
            let mut wide = GAP;
            for cell in cells.iter().filter(|cell| cell.dark == dark) {
                let next = cell.picture.width() + GAP;
                if !row.is_empty() && wide + next > MAX_WIDE {
                    rows.push(std::mem::take(&mut row));
                    wide = GAP;
                }
                row.push(&cell.picture);
                wide += next;
            }
            if !row.is_empty() {
                rows.push(row);
            }
        }
        rows
    }

    pub fn of(cells: &[Cell]) -> RgbaImage {
        let rows = Self::rows(cells);
        let wide = rows
            .iter()
            .map(|row| row.iter().map(|p| p.width() + GAP).sum::<u32>() + GAP)
            .max()
            .unwrap_or(GAP);
        let highs: Vec<u32> = rows
            .iter()
            .map(|row| row.iter().map(|p| p.height()).max().unwrap_or(0))
            .collect();
        let high = highs.iter().map(|h| h + GAP).sum::<u32>() + GAP;
        let mut sheet = RgbaImage::from_pixel(wide, high, BETWEEN);
        let mut y = GAP;
        for (row, row_high) in rows.iter().zip(&highs) {
            let mut x = GAP;
            for picture in row {
                imageops::overlay(&mut sheet, *picture, i64::from(x), i64::from(y));
                x += picture.width() + GAP;
            }
            y += row_high + GAP;
        }
        sheet
    }
}
