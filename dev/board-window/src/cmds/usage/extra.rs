use super::{World, DAY, HOUR};
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub used: f64,
    pub limit: Option<f64>,
}

pub type Reading = (i64, f64, Option<f64>);

impl Extra {
    const KEEP: i64 = 35 * DAY;
    const SAME: i64 = HOUR;

    pub fn of(answer: &Value) -> Option<Extra> {
        let part = answer
            .get("extra_usage")
            .filter(|p| p["is_enabled"] == json!(true))?;
        let places = part["decimal_places"].as_i64().unwrap_or(2);
        let unit = 10f64.powi(i32::try_from(places).unwrap_or(i32::MAX));
        Some(Extra {
            used: part["used_credits"].as_f64()? / unit,
            limit: part["monthly_limit"].as_f64().map(|l| l / unit),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({"used": self.used, "limit": self.limit})
    }

    pub fn from_kept(v: &Value) -> Option<Extra> {
        Some(Extra {
            used: v["used"].as_f64()?,
            limit: v["limit"].as_f64(),
        })
    }

    pub fn last(w: &World) -> Option<Extra> {
        Extra::from_kept(&w.json(&w.usage("usage-anchor.json"))?["extra"])
    }

    fn parse_readings(w: &World, list: &[Value]) -> Vec<Reading> {
        list.iter()
            .filter_map(|r| {
                Some((
                    w.moment(r["at"].as_str()?)?,
                    r["used"].as_f64()?,
                    r["limit"].as_f64(),
                ))
            })
            .collect()
    }

    pub fn readings(w: &World) -> Vec<Reading> {
        let list = w.json(&w.usage("usage-extra.json")).unwrap_or(Value::Null);
        list.as_array()
            .map(|a| Extra::parse_readings(w, a))
            .unwrap_or_default()
    }

    pub fn keep(w: &World, now_extra: &Extra, now: i64) {
        let path = w.usage("usage-extra.json");
        let raw: Vec<Value> = match crate::cmds::files::strict_json(&path, "usage-extra.json") {
            Ok(list) => list,
            Err(why) => {
                eprintln!("usage: {why}");
                return;
            }
        };
        let mut all = Extra::parse_readings(w, &raw);
        let same = all.last().is_some_and(|(at, used, _)| {
            (*used - now_extra.used).abs() < f64::EPSILON && now - at <= Extra::SAME
        });
        if !same {
            all.push((now, now_extra.used, now_extra.limit));
        }
        all.retain(|(at, ..)| now - at <= Extra::KEEP);
        let list: Vec<Value> = all
            .iter()
            .map(|(at, used, limit)| json!({"at": World::iso(*at), "used": used, "limit": limit}))
            .collect();
        w.put(&path, &Value::Array(list));
    }

    pub fn course(readings: &[Reading], full: i64, now: i64) -> Option<(Vec<(i64, f64)>, f64)> {
        let inside: Vec<&Reading> = readings
            .iter()
            .filter(|(at, ..)| full < *at && *at <= now)
            .collect();
        let cap = inside.last()?.2.filter(|c| *c > 0.0)?;
        let mut line = vec![(full, 100.0)];
        for (at, used, _) in inside {
            let before = line[line.len() - 1].1;
            line.extend([(*at, before), (*at, 100.0 + used / cap * 100.0)]);
        }
        line.push((now, line[line.len() - 1].1));
        Some((line, cap))
    }
}
