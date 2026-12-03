use puffin::{FrameData, Reader, ScopeCollection, ScopeId, Stream};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub name: String,
    pub place: String,
    pub calls: usize,
    pub self_ns: i64,
}

impl Cost {
    pub fn ms(&self) -> f64 {
        Duration::from_nanos(self.self_ns.unsigned_abs()).as_secs_f64() * 1_000.0
    }

    pub fn of<'a>(
        frames: impl Iterator<Item = &'a Arc<FrameData>>,
        scopes: &ScopeCollection,
    ) -> Vec<Cost> {
        let mut totals: BTreeMap<ScopeId, (usize, i64)> = BTreeMap::new();
        for frame in frames {
            let Ok(unpacked) = frame.unpacked() else {
                continue;
            };
            for info in unpacked.thread_streams.values() {
                Self::walk(&info.stream, 0, &mut totals);
            }
        }
        let mut costs: Vec<Cost> = totals
            .into_iter()
            .filter_map(|(id, (calls, self_ns))| {
                let details = scopes.fetch_by_id(&id)?;
                Some(Cost {
                    name: details.name().replace("<'_>", ""),
                    place: details.location(),
                    calls,
                    self_ns,
                })
            })
            .collect();
        costs.sort_by(|a, b| {
            b.self_ns
                .cmp(&a.self_ns)
                .then_with(|| a.place.cmp(&b.place))
        });
        costs
    }

    fn walk(stream: &Stream, offset: u64, totals: &mut BTreeMap<ScopeId, (usize, i64)>) -> i64 {
        let Ok(reader) = Reader::with_offset(stream, offset) else {
            return 0;
        };
        let mut inside = 0;
        for scope in reader.map_while(Result::ok) {
            let children = Self::walk(stream, scope.child_begin_position, totals);
            let total = totals.entry(scope.id).or_default();
            total.0 += 1;
            total.1 += scope.record.duration_ns - children;
            inside += scope.record.duration_ns;
        }
        inside
    }
}
