//! Shared XYZ scheduling. Hosts own the decoded pixels keyed by request token.
//! A new source invalidates every token, including late A -> B -> A callbacks.
use super::Tile;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TileId {
    pub z: u32,
    pub x: u32,
    pub y: u32,
}
impl Tile {
    pub fn id(&self) -> TileId {
        TileId {
            z: self.z,
            x: self.x,
            y: self.y,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub entries: usize,
    pub bytes: u64,
    pub concurrent: usize,
    pub retries: u8,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            entries: 512,
            bytes: 128 * 1024 * 1024,
            concurrent: 8,
            retries: 2,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub id: TileId,
    pub token: u64,
    pub attempt: u8,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub token: u64,
    /// Normalized origin and side of a crop in a cached ancestor.
    pub u: f64,
    pub v: f64,
    pub size: f64,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Completion {
    Stale,
    Cached(Vec<u64>),
    Retrying,
    Failed,
    OverBudget,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub started: u64,
    pub retries: u64,
    pub cancelled: u64,
    pub evicted: u64,
    pub stale: u64,
    pub ready: usize,
    pub bytes: u64,
    pub active: usize,
    pub queued: usize,
    pub failed: usize,
}

struct Entry {
    token: u64,
    bytes: u64,
    used: u64,
}
struct Failure {
    retry_at: Option<u64>,
    attempt: u8,
    blocked_bytes: Option<u64>,
}

#[derive(Default)]
pub struct TileCache {
    limits: Limits,
    serial: u64,
    revision: u64,
    wanted: BTreeSet<TileId>,
    order: Vec<TileId>,
    active: BTreeMap<TileId, Request>,
    entries: BTreeMap<TileId, Entry>,
    failures: BTreeMap<TileId, Failure>,
    counters: Stats,
}

impl TileCache {
    pub fn new(limits: Limits) -> Result<Self, &'static str> {
        if limits.entries == 0
            || limits.bytes == 0
            || !(1..=32).contains(&limits.concurrent)
            || limits.retries > 2
        {
            return Err("expected positive cache limits, concurrency 1..32 and retries 0..2");
        }
        Ok(Self {
            limits,
            ..Self::default()
        })
    }
    pub fn stats(&self) -> Stats {
        let failed = self
            .failures
            .values()
            .filter(|f| f.retry_at.is_none())
            .count();
        Stats {
            ready: self.entries.len(),
            active: self.active.len(),
            failed,
            queued: self
                .order
                .iter()
                .filter(|id| !self.entries.contains_key(id) && !self.active.contains_key(id))
                .count()
                - failed,
            ..self.counters
        }
    }
    /// The host must also abort pending transfers and release all its decoded images.
    pub fn clear(&mut self) {
        // Never recycle a request token when changing or reloading a source.
        *self = Self {
            limits: self.limits,
            serial: self.serial,
            ..Self::default()
        };
    }
    /// Reconcile the current view before accepting completions. Return obsolete tokens.
    pub fn update(&mut self, tiles: &[Tile], width: u32, height: u32) -> Vec<u64> {
        self.revision += 1;
        let mut sorted = tiles.to_vec();
        let distance = |t: &Tile| {
            let x = t.left + (t.size - f64::from(width)) * 0.5;
            let y = t.top + (t.size - f64::from(height)) * 0.5;
            x * x + y * y
        };
        sorted.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.wanted.clear();
        self.order.clear();
        for t in sorted {
            if self.wanted.insert(t.id()) {
                self.order.push(t.id());
            }
        }
        let mut cancelled = vec![];
        self.active.retain(|key, r| {
            if self.wanted.contains(key) {
                true
            } else {
                cancelled.push(r.token);
                false
            }
        });
        self.counters.cancelled += cancelled.len() as u64;
        let mut pinned = 0;
        let mut free = self.limits.bytes;
        for key in &self.order {
            if let Some(e) = self.entries.get_mut(key) {
                e.used = self.revision;
                pinned += 1;
                free -= e.bytes;
            }
        }
        // A previously blocked visible tile may fit after panning or shrinking.
        // Keep terminal HTTP/decode failures separate from budget pressure.
        self.failures.retain(|key, failure| {
            self.wanted.contains(key)
                && !failure
                    .blocked_bytes
                    .is_some_and(|n| pinned < self.limits.entries && n <= free)
        });
        cancelled
    }

    /// Called only when a physical worker slot is available.
    pub fn next_request(&mut self, now_ms: u64) -> Option<Request> {
        if self.active.len() >= self.limits.concurrent {
            return None;
        }
        for &id in &self.order {
            if self.active.contains_key(&id) || self.entries.contains_key(&id) {
                continue;
            }
            let attempt = if let Some(f) = self.failures.get(&id) {
                if f.retry_at.is_none_or(|t| t > now_ms) {
                    continue;
                }
                self.counters.retries += 1;
                f.attempt + 1
            } else {
                0
            };
            self.failures.remove(&id);
            self.serial += 1;
            let request = Request {
                id,
                token: self.serial,
                attempt,
            };
            self.counters.started += 1;
            self.active.insert(id, request);
            return Some(request);
        }
        None
    }
    pub fn wake_at(&self) -> Option<u64> {
        if self.active.len() == self.limits.concurrent {
            return None;
        }
        self.failures.values().filter_map(|f| f.retry_at).min()
    }
    /// Ok(decoded bytes), Err(Some(minimum delay in ms)) for temporary failure,
    /// or Err(None) for terminal failure. The host releases any returned victims.
    pub fn complete(
        &mut self,
        token: u64,
        result: Result<u64, Option<u64>>,
        now_ms: u64,
    ) -> Completion {
        let Some(r) = self.active.values().find(|r| r.token == token).copied() else {
            self.counters.stale += 1;
            return Completion::Stale;
        };
        self.active.remove(&r.id);
        let failed = Failure {
            retry_at: None,
            attempt: r.attempt,
            blocked_bytes: None,
        };
        let bytes = match result {
            Ok(bytes) => bytes,
            Err(delay) => {
                let retry_at = delay
                    .filter(|_| r.attempt < self.limits.retries)
                    .map(|d| now_ms.saturating_add(d.max(200u64 << r.attempt)));
                self.failures.insert(r.id, Failure { retry_at, ..failed });
                return if retry_at.is_some() {
                    Completion::Retrying
                } else {
                    Completion::Failed
                };
            }
        };
        // Pin visible tiles. Plan the eviction before removing anything, so an
        // impossible admission never causes a reload loop or erases a good image.
        if bytes == 0 || bytes > self.limits.bytes {
            self.failures.insert(r.id, failed);
            return Completion::OverBudget;
        }
        let mut victims = vec![];
        let mut available = self.limits.bytes - self.counters.bytes;
        if bytes > available || self.entries.len() >= self.limits.entries {
            let mut cold: Vec<_> = self
                .entries
                .iter()
                .filter(|(id, _)| !self.wanted.contains(id))
                .map(|(&id, e)| (e.used, e.token, id, e.bytes))
                .collect();
            cold.sort_unstable();
            for (_, _, id, size) in cold {
                available += size;
                victims.push(id);
                if bytes <= available && self.entries.len() - victims.len() < self.limits.entries {
                    break;
                }
            }
            if bytes > available || self.entries.len() - victims.len() >= self.limits.entries {
                self.failures.insert(
                    r.id,
                    Failure {
                        blocked_bytes: Some(bytes),
                        ..failed
                    },
                );
                return Completion::OverBudget;
            }
        }
        let mut released = Vec::with_capacity(victims.len());
        for id in victims {
            let e = self.entries.remove(&id).unwrap();
            released.push(e.token);
            self.counters.evicted += 1;
            self.counters.bytes -= e.bytes;
        }
        self.counters.bytes += bytes;
        self.entries.insert(
            r.id,
            Entry {
                token,
                bytes,
                used: self.revision,
            },
        );
        Completion::Cached(released)
    }

    /// Resolve a placement without generating background requests for ancestors.
    pub fn sample(&mut self, id: TileId) -> Option<Sample> {
        let mut key = id;
        let mut size = 1.;
        loop {
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.used = self.revision;
                return Some(Sample {
                    token: entry.token,
                    u: f64::from(id.x) * size - f64::from(key.x),
                    v: f64::from(id.y) * size - f64::from(key.y),
                    size,
                });
            }
            if key.z == 0 {
                return None;
            }
            key = TileId {
                z: key.z - 1,
                x: key.x / 2,
                y: key.y / 2,
            };
            size *= 0.5;
        }
    }
}
