//! Windows XYZ viewer. A worker can hold at most one reply until the UI consumes it.
use eonloci_core::View;
use eonloci_render::Pixmap;
use eonloci_source::{Completion, Limits, Sample, Stats, Tile, TileCache, tiles};
use std::{
    collections::BTreeMap,
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Instant,
};

#[cfg(windows)]
mod http;
const MAX_FILE: usize = 4 * 1024 * 1024;
enum Failure {
    Stop,
    Retry(u64),
}
type Reply = (u64, Result<Pixmap, Failure>);

fn load(url: &str, stop: &AtomicBool) -> Result<Pixmap, Failure> {
    let bytes = if url.starts_with("http://") || url.starts_with("https://") {
        #[cfg(windows)]
        {
            http::get(url, stop)?
        }
        #[cfg(not(windows))]
        {
            return Err(Failure::Stop);
        }
    } else {
        let file = std::fs::File::open(url).map_err(|e| match e.kind() {
            std::io::ErrorKind::Interrupted | std::io::ErrorKind::TimedOut => Failure::Retry(0),
            _ => Failure::Stop,
        })?;
        let mut data = Vec::new();
        file.take(MAX_FILE as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| Failure::Retry(0))?;
        data
    };
    // Reject oversize IHDR dimensions before any pixel allocation.
    if stop.load(Ordering::Relaxed)
        || bytes.len() > MAX_FILE
        || bytes.len() < 24
        || &bytes[12..16] != b"IHDR"
    {
        return Err(Failure::Stop);
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    if w != h || !(1..=1024).contains(&w) {
        return Err(Failure::Stop);
    }
    Pixmap::decode_png(&bytes).map_err(|_| Failure::Stop)
}

pub struct Raster {
    templates: Vec<String>,
    current: usize,
    cache: TileCache,
    limit: usize,
    images: BTreeMap<u64, Pixmap>,
    pending: BTreeMap<u64, Arc<AtomicBool>>,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    epoch: Instant,
}
impl Raster {
    pub fn new(templates: Vec<String>, limits: Limits) -> Result<Self, String> {
        if templates.is_empty()
            || templates.iter().any(|t| {
                !["{z}", "{x}", "{y}"].iter().all(|k| t.contains(k))
                    || t.chars().any(char::is_control)
                    || (t.contains("://")
                        && (!t.starts_with("https://") && !t.starts_with("http://")
                            || t.contains('#')
                            || t.split("://")
                                .nth(1)
                                .unwrap_or("")
                                .split('/')
                                .next()
                                .unwrap_or("")
                                .contains('@')))
            })
        {
            return Err("expected a local or HTTP(S) XYZ template with {z}, {x}, {y}".into());
        }
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            templates,
            current: 0,
            cache: TileCache::new(limits)?,
            limit: limits.concurrent,
            images: BTreeMap::new(),
            pending: BTreeMap::new(),
            tx,
            rx,
            epoch: Instant::now(),
        })
    }
    fn stop_pending(&self) {
        for flag in self.pending.values() {
            flag.store(true, Ordering::Relaxed);
        }
    }
    pub fn switch(&mut self, next: bool) {
        self.stop_pending();
        self.cache.clear();
        self.images.clear();
        if next {
            self.current = (self.current + 1) % self.templates.len();
        }
    }
    pub fn stats(&self) -> Stats {
        self.cache.stats()
    }
    pub fn busy(&self) -> bool {
        let s = self.cache.stats();
        !self.pending.is_empty() || s.active + s.queued > 0
    }
    pub fn paint(&mut self, p: &mut Pixmap, v: View) {
        let grid = tiles(v, p.width(), p.height());
        let now = self.epoch.elapsed().as_millis() as u64;
        for id in self.cache.update(&grid, p.width(), p.height()) {
            if let Some(flag) = self.pending.get(&id) {
                flag.store(true, Ordering::Relaxed);
            }
        }
        while let Ok((token, result)) = self.rx.try_recv() {
            self.pending.remove(&token);
            let status = result
                .as_ref()
                .map(|image| image.data().len() as u64)
                .map_err(|f| match f {
                    Failure::Stop => None,
                    Failure::Retry(delay) => Some(*delay),
                });
            if let Completion::Cached(victims) = self.cache.complete(token, status, now) {
                for id in victims {
                    self.images.remove(&id);
                }
                if let Ok(image) = result {
                    self.images.insert(token, image);
                }
            }
        }
        // Retired jobs keep their real worker slot until they return.
        while self.pending.len() < self.limit {
            let Some(request) = self.cache.next_request(now) else {
                break;
            };
            let token = request.token;
            let key = request.id;
            let url = self.templates[self.current]
                .replace("{z}", &key.z.to_string())
                .replace("{x}", &key.x.to_string())
                .replace("{y}", &key.y.to_string());
            let stop = Arc::new(AtomicBool::new(false));
            let tx = self.tx.clone();
            self.pending.insert(token, stop.clone());
            if std::thread::Builder::new()
                .spawn(move || {
                    let _ = tx.send((token, load(&url, &stop)));
                })
                .is_err()
            {
                self.pending.remove(&token);
                self.cache.complete(token, Err(None), now);
            }
        }
        for t in grid {
            if let Some(s) = self.cache.sample(t.id())
                && let Some(img) = self.images.get(&s.token)
            {
                draw(p, img, t, s);
            }
        }
    }
}
impl Drop for Raster {
    fn drop(&mut self) {
        self.stop_pending();
    }
}

// Round adjacent boundaries consistently. Flatten premultiplied PNGs onto white.
fn draw(target: &mut Pixmap, img: &Pixmap, t: Tile, s: Sample) {
    let (w, h) = (target.width() as i32, target.height() as i32);
    let (x0, y0) = (t.left.round() as i32, t.top.round() as i32);
    let (x1, y1) = (
        (t.left + t.size).round() as i32,
        (t.top + t.size).round() as i32,
    );
    let side = img.width() as usize;
    let src = img.data();
    let dst = target.data_mut();
    let sample = |i: i32, span: i32, start: f64| {
        (((start + (i as f64 + 0.5) / span as f64 * s.size) * side as f64) as usize).min(side - 1)
    };
    for y in y0.max(0)..y1.min(h) {
        let row = sample(y - y0, y1 - y0, s.v) * side;
        for x in x0.max(0)..x1.min(w) {
            let j = (row + sample(x - x0, x1 - x0, s.u)) * 4;
            let i = (y as usize * w as usize + x as usize) * 4;
            let a = 255 - src[j + 3];
            dst[i..i + 4].copy_from_slice(&[src[j] + a, src[j + 1] + a, src[j + 2] + a, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn switching_a_live_source_discards_the_old_reply() {
        let root = std::env::temp_dir().join(format!("eonloci-xyz-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut templates = vec![];
        let mut paths = vec![];
        for (name, color) in [
            ("a", tiny_skia::Color::BLACK),
            ("b", tiny_skia::Color::WHITE),
        ] {
            let mut p = Pixmap::new(2, 2).unwrap();
            p.fill(color);
            templates.push(
                root.join(format!("{name}-{{z}}-{{x}}-{{y}}.png"))
                    .to_string_lossy()
                    .into_owned(),
            );
            for y in 0..2 {
                for x in 0..2 {
                    let path = root.join(format!("{name}-1-{x}-{y}.png"));
                    p.save_png(&path).unwrap();
                    paths.push(path);
                }
            }
        }
        let mut raster = Raster::new(templates, Limits::default()).unwrap();
        let mut surface = Pixmap::new(96, 96).unwrap();
        let v = View::new(0., 0., 1.);
        raster.paint(&mut surface, v);
        assert_eq!(raster.stats().active, 4);
        raster.switch(true);
        for expected in [255, 0] {
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                raster.paint(&mut surface, v);
                if !raster.busy() {
                    break;
                }
                assert!(Instant::now() < until);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(raster.stats().ready, 4);
            assert_eq!(raster.stats().bytes, 64);
            assert!(
                surface
                    .data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [expected, expected, expected, 255])
            );
            if expected == 255 {
                assert_eq!(raster.stats().stale, 4);
            }
            raster.switch(true);
        }
        for p in paths {
            std::fs::remove_file(p).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
}
