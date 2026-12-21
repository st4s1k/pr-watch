use crate::error::Error;
pub const ARGS: &str = "<box:x,y,w,h;x,y,w,h<>box:…|box:x,y,w,h=>box:x,y,w,h> …";
pub const HELP: &str = "measures boxes read off a mockup picture. A<>B (groups of boxes): the gap between the groups, the loosest gap inside one, their ratio, passes at 2 or more (law of proximity). A=>B (one box each): centre-to-centre px, the target's size, Fitts's ID in bits, and whether the target meets 24 px (WCAG 2.5.8). One line per argument. Exit 0 ok, 2 usage.";

const MIN_RATIO: f64 = 2.0;
const MIN_TARGET: f64 = 24.0;
const BOX_USAGE: &str = "a box is x,y,w,h, items split by ';'";

#[derive(Clone, Copy)]
pub struct Rect {
    l: f64,
    t: f64,
    r: f64,
    b: f64,
}

pub struct Measure;

impl Measure {
    pub fn edge_gap(a: Rect, b: Rect) -> f64 {
        let dx = 0f64.max(b.l - a.r).max(a.l - b.r);
        let dy = 0f64.max(b.t - a.b).max(a.t - b.b);
        dx.hypot(dy)
    }

    pub fn union(items: &[Rect]) -> Rect {
        let fold = |f: fn(f64, f64) -> f64, get: fn(&Rect) -> f64| {
            items.iter().map(get).reduce(f).unwrap_or(0.0)
        };
        Rect {
            l: fold(f64::min, |i| i.l),
            t: fold(f64::min, |i| i.t),
            r: fold(f64::max, |i| i.r),
            b: fold(f64::max, |i| i.b),
        }
    }

    pub fn inside_gap(items: &[Rect]) -> Option<f64> {
        if items.len() < 2 {
            return None;
        }
        items
            .iter()
            .enumerate()
            .map(|(i, a)| {
                items
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, b)| Self::edge_gap(*a, *b))
                    .fold(f64::INFINITY, f64::min)
            })
            .reduce(f64::max)
    }

    pub fn grouping_line(name: &str, a: &[Rect], b: &[Rect]) -> String {
        let between = Self::edge_gap(Self::union(a), Self::union(b));
        let Some(inside) = [Self::inside_gap(a), Self::inside_gap(b)]
            .into_iter()
            .flatten()
            .reduce(f64::max)
        else {
            return format!(
                "{name}: between {between:.0} px; no inside gap: a group needs two items"
            );
        };
        let ratio = if inside == 0.0 {
            f64::INFINITY
        } else {
            between / inside
        };
        let verdict = if ratio >= MIN_RATIO {
            "meets 2 (proximity)"
        } else {
            "under 2: the groups read as one"
        };
        format!(
            "{name}: between {between:.0} px, inside {inside:.0} px, ratio {ratio:.1}, {verdict}"
        )
    }

    pub fn pointer_line(name: &str, from: Rect, to: Rect) -> String {
        let (w, h) = (to.r - to.l, to.b - to.t);
        let centre = |r: Rect| (f64::midpoint(r.l, r.r), f64::midpoint(r.t, r.b));
        let ((fx, fy), (tx, ty)) = (centre(from), centre(to));
        let d = (tx - fx).hypot(ty - fy);
        let narrow = w.min(h);
        let id = if narrow > 0.0 {
            (d / narrow + 1.0).log2()
        } else {
            f64::INFINITY
        };
        let ok = if w >= MIN_TARGET && h >= MIN_TARGET {
            "meets 24 px"
        } else {
            "under 24 px: check the spacing exception"
        };
        format!("{name}: {d:.0} px, target {w:.0}x{h:.0} px, ID {id:.1} bits, {ok}")
    }

    pub fn parse_boxes(spec: &str) -> Result<Vec<Rect>, Error> {
        let bad = || Error::Usage(format!("{BOX_USAGE}: {spec}"));
        let body = spec.strip_prefix("box:").ok_or_else(bad)?;
        body.split(';')
            .map(|part| {
                let nums: Vec<f64> = part
                    .split(',')
                    .map(|v| v.trim().parse::<f64>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| bad())?;
                match nums[..] {
                    [x, y, w, h] if w >= 0.0 && h >= 0.0 => Ok(Rect {
                        l: x,
                        t: y,
                        r: x + w,
                        b: y + h,
                    }),
                    _ => Err(bad()),
                }
            })
            .collect()
    }

    pub fn line(arg: &str) -> Result<String, Error> {
        if let Some((a, b)) = arg.split_once("<>") {
            let name = format!("{a} <> {b}");
            return Ok(Self::grouping_line(
                &name,
                &Self::parse_boxes(a)?,
                &Self::parse_boxes(b)?,
            ));
        }
        let (a, b) = arg
            .split_once("=>")
            .ok_or_else(|| Error::Usage(format!("needs <> or =>: {arg}")))?;
        let one = |spec: &str| match Self::parse_boxes(spec)?[..] {
            [only] => Ok(only),
            _ => Err(Error::Usage(format!("a pointer side is one box: {spec}"))),
        };
        Ok(Self::pointer_line(&format!("{a} => {b}"), one(a)?, one(b)?))
    }

    pub fn main(args: &[String]) -> i32 {
        if args.is_empty() {
            eprintln!("usage: prw-dev run measure {ARGS}");
            return 2;
        }
        let lines: Result<Vec<String>, Error> = args.iter().map(|a| Self::line(a)).collect();
        match lines {
            Ok(lines) => {
                for l in &lines {
                    println!("{l}");
                }
                0
            }
            Err(why) => {
                eprintln!("{why}\nusage: prw-dev run measure {ARGS}");
                2
            }
        }
    }
}
