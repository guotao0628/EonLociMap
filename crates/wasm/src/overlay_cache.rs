//! Cache sparse, straight-alpha overlays only after an exact view recurs.
//! The base map and XYZ tiles are composited separately by the host.
use eonloci_core::View;
use eonloci_render::Pixmap;
use std::collections::VecDeque;

const VIEWS: usize = 16;
const BLOCK_BYTES: usize = 64;
const MAX_BLOCKS: usize = 2048;

#[derive(Clone, Copy, PartialEq)]
struct Camera {
    pixel: (f64, f64),
    zoom: f64,
}

struct Block {
    offset: u32,
    data: [u8; BLOCK_BYTES],
}

#[derive(Default)]
pub(super) struct Cache {
    size: (u32, u32),
    // A dense view should not be encoded again on every redraw.
    recent: VecDeque<(Camera, bool)>,
    frames: VecDeque<(Camera, Vec<Block>)>,
}

impl Cache {
    pub(super) fn clear(&mut self) {
        self.recent.clear();
        self.frames.clear();
    }

    pub(super) fn draw(&mut self, p: &mut Pixmap, view: View, paint: impl FnOnce(&mut Pixmap)) {
        let size = (p.width(), p.height());
        if self.size != size {
            self.clear();
            self.size = size;
        }
        let camera = Camera {
            pixel: view.pixel(),
            zoom: view.zoom(),
        };
        let pixels = p.data_mut();
        pixels.fill(0);
        if let Some((_, blocks)) = self.frames.iter().find(|(v, _)| *v == camera) {
            for block in blocks {
                let dest = &mut pixels[block.offset as usize..];
                let n = dest.len().min(BLOCK_BYTES);
                dest[..n].copy_from_slice(&block.data[..n]);
            }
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
        let mut blocks = Vec::new();
        for (i, span) in p.data().chunks(BLOCK_BYTES).enumerate() {
            if span == [0; BLOCK_BYTES] {
                continue;
            }
            if blocks.len() == MAX_BLOCKS {
                *dense = true;
                return;
            }
            let mut data = [0; BLOCK_BYTES];
            data[..span.len()].copy_from_slice(span);
            // The host limits surfaces to 4096 × 4096 RGBA.
            blocks.push(Block {
                offset: (i * BLOCK_BYTES) as u32,
                data,
            });
        }
        if self.frames.len() == VIEWS {
            self.frames.pop_front();
        }
        self.frames.push_back((camera, blocks));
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
        assert!(cache.frames.is_empty());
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
        let mut dense = Pixmap::new(512, 65).unwrap();
        for _ in 0..3 {
            cache.draw(&mut dense, View::default(), |p| p.data_mut().fill(6));
            assert!(dense.data().iter().all(|&x| x == 6));
            assert!(cache.frames.is_empty());
        }
        assert!(cache.recent[0].1);
    }
}
