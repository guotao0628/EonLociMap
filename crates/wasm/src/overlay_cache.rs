//! Cache sparse, straight-alpha overlays only after an exact view recurs.
//! The base map and XYZ tiles are composited separately by the host.
use eonloci_core::View;
use eonloci_render::Pixmap;
use std::collections::VecDeque;

// A single FIFO across dimensions, not a separate budget per viewport.
const VIEWS: usize = 48;
const FRAME_BYTES: usize = 128 * 1024;
const CACHE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
struct Camera {
    size: (u32, u32),
    pixel: (f64, f64),
    zoom: f64,
}

// The largest canvas is 4096 x 4096. A pixel index fits in 24 bits.
// The high byte holds a span length minus one (1 to 256 pixels).
#[derive(Clone, Copy)]
struct Span(u32);
impl Span {
    fn new(start: usize, count: usize) -> Self {
        debug_assert!(start < 1 << 24 && (1..=256).contains(&count));
        Self(start as u32 | ((count as u32 - 1) << 24))
    }
    fn range(self) -> std::ops::Range<usize> {
        let start = (self.0 as usize & 0xff_ffff) * 4;
        start..start + ((self.0 >> 24) as usize + 1) * 4
    }
}
struct Sparse {
    runs: Box<[Span]>,
    rgba: Box<[u8]>,
}

impl Sparse {
    fn encode(data: &[u8]) -> Option<Self> {
        let mut runs = Vec::new();
        let mut payload = 0usize;
        let mut start = 0;
        let mut len = 0;
        for (i, pixel) in data.as_chunks::<4>().0.iter().enumerate() {
            if *pixel == [0; 4] {
                if len != 0 {
                    runs.push(Span::new(start, len));
                    len = 0;
                }
                continue;
            }
            if len == 0 {
                // The host caps surfaces at 4096 x 4096 RGBA.
                start = i;
            }
            if (runs.len() + 1) * size_of::<Span>() + payload + 4 > FRAME_BYTES {
                return None;
            }
            payload += 4;
            len += 1;
            if len == 256 {
                runs.push(Span::new(start, len));
                len = 0;
            }
        }
        if len != 0 {
            runs.push(Span::new(start, len));
        }
        // Allocate once after measuring the nonempty spans. Growing a
        // second vector alongside the run table fragments the WASM heap.
        let runs = runs.into_boxed_slice();
        let mut rgba = Vec::with_capacity(payload);
        for span in &runs {
            rgba.extend_from_slice(&data[span.range()]);
        }
        Some(Self {
            runs,
            rgba: rgba.into_boxed_slice(),
        })
    }

    fn bytes(&self) -> usize {
        std::mem::size_of_val(&*self.runs) + self.rgba.len()
    }

    fn restore(&self, pixels: &mut [u8]) {
        let mut src = self.rgba.as_ref();
        for span in &self.runs {
            let dst = &mut pixels[span.range()];
            let (chunk, rest) = src.split_at(dst.len());
            dst.copy_from_slice(chunk);
            src = rest;
        }
    }
}

#[derive(Default)]
pub(super) struct Cache {
    // A dense view should not be encoded again on every redraw.
    recent: VecDeque<(Camera, bool)>,
    frames: VecDeque<(Camera, Sparse)>,
    // Only restored overlays have a known set of nonempty spans.
    restored: Option<Camera>,
}

impl Cache {
    pub(super) fn clear(&mut self) {
        self.forget_surface();
        self.recent.clear();
        self.frames.clear();
    }

    pub(super) fn forget_surface(&mut self) {
        self.restored = None;
    }

    pub(super) fn draw(&mut self, p: &mut Pixmap, view: View, paint: impl FnOnce(&mut Pixmap)) {
        let camera = Camera {
            size: (p.width(), p.height()),
            pixel: view.pixel(),
            zoom: view.zoom(),
        };
        let pixels = p.data_mut();
        // The SDK reads the surface between calls. After a cached redraw
        // at the same dimensions, only those spans can still contain ink.
        let previous = self
            .restored
            .take()
            .filter(|last| last.size == camera.size)
            .and_then(|last| self.frames.iter().find(|(v, _)| *v == last));
        if let Some((_, frame)) = previous {
            for span in &frame.runs {
                pixels[span.range()].fill(0);
            }
        } else {
            pixels.fill(0);
        }
        if let Some((_, frame)) = self.frames.iter().find(|(v, _)| *v == camera) {
            frame.restore(pixels);
            self.restored = Some(camera);
            return;
        }
        paint(p);
        let Some((_, dense)) = self.recent.iter_mut().find(|(v, _)| *v == camera) else {
            if self.recent.len() == VIEWS {
                self.recent.pop_front();
            }
            self.recent.push_back((camera, false));
            return;
        };
        if *dense {
            return;
        }

        // New views pay no encoding cost. Never retain a partial dense frame.
        let Some(frame) = Sparse::encode(p.data()) else {
            *dense = true;
            return;
        };
        let mut bytes = self
            .frames
            .iter()
            .map(|(_, old)| old.bytes())
            .sum::<usize>();
        while self.frames.len() >= VIEWS || bytes + frame.bytes() > CACHE_BYTES {
            let (_, old) = self.frames.pop_front().unwrap();
            bytes -= old.bytes();
        }
        self.frames.push_back((camera, frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_views_restore_short_tails_and_clear_stale_pixels() {
        let mut cache = Cache::default();
        let mut p = Pixmap::new(65, 1).unwrap();
        let v = View::default();
        for _ in 0..2 {
            cache.draw(&mut p, v, |p| p.data_mut()[259] = 57);
        }
        p.data_mut().fill(123);
        cache.draw(&mut p, v, |_| panic!("expected a cached frame"));
        assert!(p.data()[..259].iter().all(|&b| b == 0));
        assert_eq!(p.data()[259], 57);
        let mut moved = v;
        moved.pan(0.001, 0.);
        cache.draw(&mut p, moved, |p| p.data_mut()[0] = 89);
        assert_eq!(p.data()[0], 89);
        assert_eq!(p.data()[259], 0);
        let mut resized = Pixmap::new(1, 65).unwrap();
        cache.draw(&mut resized, v, |p| p.data_mut()[3] = 99);
        assert_eq!(resized.data()[3], 99);
        assert_eq!(cache.frames.len(), 1);
        cache.draw(&mut p, v, |_| panic!("missed prior dimensions"));
        assert_eq!(p.data()[259], 57);
    }

    #[test]
    fn bounds_history_and_rejects_partial_frames() {
        let mut cache = Cache::default();
        let mut p = Pixmap::new(64, 1).unwrap();
        for x in 0..(VIEWS * 3) {
            for _ in 0..2 {
                cache.draw(&mut p, View::new(x as f64, 0., 10.), |_| {});
            }
        }
        assert_eq!(cache.frames.len(), VIEWS);
        assert_eq!(cache.recent.len(), VIEWS);
        cache.draw(&mut p, View::new(0., 0., 10.), |p| p.data_mut()[3] = 255);
        assert_eq!(p.data()[3], 255);
        cache.clear();
        let mut dense = Pixmap::new(512, 65).unwrap();
        for _ in 0..3 {
            cache.draw(&mut dense, View::default(), |p| p.data_mut().fill(6));
            assert!(dense.data().iter().all(|&x| x == 6));
            assert!(cache.frames.is_empty());
        }
        assert!(cache.recent[0].1);
    }

    #[test]
    fn spans_split_long_runs_and_address_the_last_pixel() {
        let end = 4096 * 4096 * 4;
        assert_eq!(Span::new((1 << 24) - 1, 1).range(), end - 4..end);
        for n in [1, 255, 256, 257, 511, 512, 513] {
            let mut input = vec![0; 4 * (n + 2)];
            input[4..4 + n * 4].fill(73);
            let mut pixels = vec![0; input.len()];
            Sparse::encode(&input).unwrap().restore(&mut pixels);
            assert_eq!(pixels, input);
        }
    }

    #[test]
    fn multiple_sizes_share_a_single_byte_budget() {
        let mut cache = Cache::default();
        let view = View::default();
        for width in 500..580 {
            let mut p = Pixmap::new(width, 48).unwrap();
            let byte = (width % 255) as u8;
            for _ in 0..2 {
                cache.draw(&mut p, view, |p| p.data_mut().fill(byte));
            }
            p.data_mut().fill(0);
            cache.draw(&mut p, view, |_| panic!("last size missing"));
            assert!(p.data().iter().all(|&b| b == byte));
            assert!(cache.frames.len() <= VIEWS && cache.recent.len() <= VIEWS);
            assert!(cache.frames.iter().map(|(_, b)| b.bytes()).sum::<usize>() <= CACHE_BYTES);
        }
        assert!(cache.frames.len() < VIEWS);
        cache.clear();
        assert!(cache.frames.is_empty() && cache.recent.is_empty());
    }

    #[test]
    fn cached_views_clear_each_other_and_survive_full_frame_writes() {
        let mut cache = Cache::default();
        let mut p = Pixmap::new(10, 2).unwrap();
        let views = [
            View::new(0., 0., 8.),
            View::new(1., 0., 8.),
            View::new(2., 0., 8.),
        ];
        for _ in 0..6 {
            for (i, view) in views.into_iter().enumerate() {
                let mut expected = [0u8; 80];
                if i != 2 {
                    expected[i * 76 + 3] = 255;
                }
                cache.draw(&mut p, view, |p| {
                    assert!(p.data().iter().all(|&x| x == 0));
                    p.data_mut().copy_from_slice(&expected);
                });
                assert_eq!(p.data(), expected);
            }
        }
        cache.forget_surface();
        p.data_mut().fill(127);
        cache.draw(&mut p, views[0], |_| panic!("expected a cache hit"));
        assert_eq!(p.data().iter().filter(|&&v| v != 0).count(), 1);
        let mut resized = Pixmap::new(2, 10).unwrap();
        resized.data_mut().fill(127);
        cache.draw(&mut resized, views[0], |_| {});
        assert!(resized.data().iter().all(|&x| x == 0));
        cache.draw(&mut p, views[1], |_| panic!("expected a cache hit"));
        cache.clear();
        cache.draw(&mut p, views[1], |_| {});
        assert!(p.data().iter().all(|&x| x == 0));
    }
}
