//! Frame-boundary exchange. First retire requests from the old view, then
//! consume completed images. A stale failure cannot notify the current map.
use super::{State, V, json};
use eonloci_source::{Completion, Limits, TileCache, tiles};

fn number(v: &V) -> Result<u64, String> {
    v.as_u64().ok_or_else(|| "expected unsigned integer".into())
}
fn count<T: TryFrom<u64>>(v: &V) -> Result<T, String> {
    number(v)?.try_into().map_err(|_| "out of range".into())
}
impl State {
    pub(super) fn xyz_command(&mut self, op: &str, a: &V) -> Result<V, String> {
        match op {
            "tileInit" => {
                self.cache = TileCache::new(Limits {
                    entries: count(&a[1])?,
                    bytes: number(&a[2])?,
                    concurrent: count(&a[3])?,
                    retries: count(&a[4])?,
                })?;
                Ok(V::Null)
            }
            "tileReset" => {
                self.cache.clear();
                Ok(V::Null)
            }
            "tileStats" => {
                let s = self.cache.stats();
                Ok(
                    json!({"started":s.started,"retries":s.retries,"cancelled":s.cancelled,"evicted":s.evicted,"stale":s.stale,
                  "ready":s.ready,"bytes":s.bytes,"active":s.active,"queued":s.queued,"failed":s.failed}),
                )
            }
            "tilePlan" => {
                let (w, h, now): (u32, u32, u64) = (count(&a[1])?, count(&a[2])?, number(&a[3])?);
                if w > 4096 || h > 4096 {
                    return Err("invalid viewport".into());
                }
                let results = a[4].as_array().ok_or("missing tile completions")?;
                let mut completed = Vec::with_capacity(results.len());
                for row in results {
                    let bytes = number(&row[1])?;
                    let result = if bytes > 0 {
                        Ok(bytes)
                    } else if row[2].is_null() {
                        Err(None)
                    } else {
                        Err(Some(number(&row[2])?))
                    };
                    completed.push((number(&row[0])?, result));
                }
                let placements = tiles(self.v, w, h);
                let cancel = self.cache.update(&placements, w, h);
                let (mut drop_ids, mut failed, mut start, mut draw) =
                    (vec![], vec![], vec![], vec![]);
                for (token, result) in completed {
                    match self.cache.complete(token, result, now) {
                        Completion::Cached(evicted) => drop_ids.extend(evicted),
                        Completion::Failed | Completion::OverBudget => {
                            failed.push(token);
                            drop_ids.push(token);
                        }
                        Completion::Retrying | Completion::Stale => drop_ids.push(token),
                    }
                }
                while let Some(r) = self.cache.next_request(now) {
                    start.push([r.token, r.id.z.into(), r.id.x.into(), r.id.y.into()]);
                }
                for t in placements {
                    if let Some(s) = self.cache.sample(t.id()) {
                        draw.push(json!([s.token, s.u, s.v, s.size, t.left, t.top, t.size]));
                    }
                }
                let delay = self.cache.wake_at().map(|at| at.saturating_sub(now));
                Ok(
                    json!({"cancel":cancel,"drop":drop_ids,"failed":failed,"start":start,"draw":draw,"delay":delay}),
                )
            }
            _ => Err("unknown tile operation".into()),
        }
    }
}
