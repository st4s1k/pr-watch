use egui::Color32;
use num_traits::ToPrimitive;

use super::{hex, luma, mix, Palette};

const LINEAR_MILLIONTHS: [u32; 256] = [
    0, 304, 607, 911, 1214, 1518, 1821, 2125, 2428, 2732, 3035, 3347, 3677, 4025, 4391, 4777, 5182,
    5605, 6049, 6512, 6995, 7499, 8023, 8568, 9134, 9721, 10330, 10960, 11612, 12286, 12983, 13702,
    14444, 15209, 15996, 16807, 17642, 18500, 19382, 20289, 21219, 22174, 23153, 24158, 25187,
    26241, 27321, 28426, 29557, 30713, 31896, 33105, 34340, 35601, 36889, 38204, 39546, 40915,
    42311, 43735, 45186, 46665, 48172, 49707, 51269, 52861, 54480, 56128, 57805, 59511, 61246,
    63010, 64803, 66626, 68478, 70360, 72272, 74214, 76185, 78187, 80220, 82283, 84376, 86500,
    88656, 90842, 93059, 95307, 97587, 99899, 102242, 104616, 107023, 109462, 111932, 114435,
    116971, 119538, 122139, 124772, 127438, 130136, 132868, 135633, 138432, 141263, 144128, 147027,
    149960, 152926, 155926, 158961, 162029, 165132, 168269, 171441, 174647, 177888, 181164, 184475,
    187821, 191202, 194618, 198069, 201556, 205079, 208637, 212231, 215861, 219526, 223228, 226966,
    230740, 234551, 238398, 242281, 246201, 250158, 254152, 258183, 262251, 266356, 270498, 274677,
    278894, 283149, 287441, 291771, 296138, 300544, 304987, 309469, 313989, 318547, 323143, 327778,
    332452, 337164, 341914, 346704, 351533, 356400, 361307, 366253, 371238, 376262, 381326, 386429,
    391572, 396755, 401978, 407240, 412543, 417885, 423268, 428690, 434154, 439657, 445201, 450786,
    456411, 462077, 467784, 473531, 479320, 485150, 491021, 496933, 502886, 508881, 514918, 520996,
    527115, 533276, 539479, 545724, 552011, 558340, 564712, 571125, 577580, 584078, 590619, 597202,
    603827, 610496, 617207, 623960, 630757, 637597, 644480, 651406, 658375, 665387, 672443, 679542,
    686685, 693872, 701102, 708376, 715694, 723055, 730461, 737910, 745404, 752942, 760525, 768151,
    775822, 783538, 791298, 799103, 806952, 814847, 822786, 830770, 838799, 846873, 854993, 863157,
    871367, 879622, 887923, 896269, 904661, 913099, 921582, 930111, 938686, 947307, 955973, 964686,
    973445, 982251, 991102, 1000000,
];

const fn lum_millionths(c: Color32) -> u64 {
    (2126 * LINEAR_MILLIONTHS[c.r() as usize] as u64
        + 7152 * LINEAR_MILLIONTHS[c.g() as usize] as u64
        + 722 * LINEAR_MILLIONTHS[c.b() as usize] as u64)
        / 10_000
}

const fn contrast_at_least(a: Color32, b: Color32, min_hundredths: u64) -> bool {
    let la = lum_millionths(a);
    let lb = lum_millionths(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    100 * (hi + 50_000) >= min_hundredths * (lo + 50_000)
}

pub(super) const fn on_const(fill: Color32) -> Color32 {
    let dark = hex(0x0b_14_1d);
    let light = hex(0xff_ff_ff);
    let lf = lum_millionths(fill);
    let ld = lum_millionths(dark);
    let ll = lum_millionths(light);
    let (hi_d, lo_d) = if lf >= ld { (lf, ld) } else { (ld, lf) };
    let (hi_l, lo_l) = if ll >= lf { (ll, lf) } else { (lf, ll) };
    if (hi_d + 50_000) * (lo_l + 50_000) >= (hi_l + 50_000) * (lo_d + 50_000) {
        dark
    } else {
        light
    }
}

pub(super) const fn derive_raised_edge(
    line: Color32,
    text: Color32,
    bg: Color32,
    panel: Color32,
    side: Color32,
    raised: Color32,
    selected: Color32,
) -> Color32 {
    let mut step = 1;
    while step <= 20 {
        let cand = mix(line, text, step * 5);
        if contrast_at_least(cand, bg, 305)
            && contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, side, 305)
            && contrast_at_least(cand, raised, 305)
            && contrast_at_least(cand, selected, 305)
        {
            return cand;
        }
        step += 1;
    }
    text
}

pub(super) const fn derive_light_raised_edge(
    line: Color32,
    text: Color32,
    bg: Color32,
    panel: Color32,
    card: Color32,
) -> Color32 {
    let mut pct = 1;
    while pct <= 100 {
        let cand = mix(line, text, pct);
        if contrast_at_least(cand, bg, 305)
            && contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, card, 305)
        {
            return cand;
        }
        pct += 1;
    }
    text
}

pub(super) const fn derive_light_red_edge(
    panel: Color32,
    bg: Color32,
    chrome: Color32,
    red: Color32,
) -> Color32 {
    let light_chrome = luma(chrome) >= 128_000;
    let mut pct = 50;
    while pct <= 100 {
        let cand = mix(panel, red, pct);
        if contrast_at_least(cand, panel, 305)
            && contrast_at_least(cand, bg, 305)
            && (!light_chrome || contrast_at_least(cand, chrome, 305))
        {
            return cand;
        }
        pct += 1;
    }
    red
}

pub(super) const fn derive_chrome_edge(chrome: Color32, on_chrome: Color32) -> Color32 {
    let mut pct = 1;
    while pct <= 100 {
        let cand = mix(chrome, on_chrome, pct);
        if contrast_at_least(cand, chrome, 305) {
            return cand;
        }
        pct += 1;
    }
    on_chrome
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let la = lum_millionths(a).to_f64().unwrap_or(1_000_000.0) / 1_000_000.0;
    let lb = lum_millionths(b).to_f64().unwrap_or(1_000_000.0) / 1_000_000.0;
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    ((hi + 0.05) / (lo + 0.05)).to_f32().unwrap_or(1.0)
}

fn apca_y(c: Color32) -> f64 {
    let ch = |v: u8| (f64::from(v) / 255.0).powf(2.4);
    let y = 0.2126729 * ch(c.r()) + 0.7151522 * ch(c.g()) + 0.0721750 * ch(c.b());
    if y < 0.022 {
        y + (0.022 - y).powf(1.414)
    } else {
        y
    }
}

pub fn apca_lc(fg: Color32, bg: Color32) -> f64 {
    let yt = apca_y(fg);
    let yb = apca_y(bg);
    if (yb - yt).abs() < 0.0005 {
        return 0.0;
    }
    if yb > yt {
        let sapc = (yb.powf(0.56) - yt.powf(0.57)) * 1.14;
        if sapc < 0.1 {
            0.0
        } else {
            (sapc - 0.027) * 100.0
        }
    } else {
        let sapc = (yb.powf(0.65) - yt.powf(0.62)) * 1.14;
        if sapc > -0.1 {
            0.0
        } else {
            (sapc + 0.027) * 100.0
        }
    }
}

pub fn ink_on(bg: Color32) -> Color32 {
    on_const(bg)
}

pub const OFF_INK_PCT: u32 = 76;

pub fn off_ink(p: &Palette) -> Color32 {
    mix(p.stripe, p.text, OFF_INK_PCT)
}
