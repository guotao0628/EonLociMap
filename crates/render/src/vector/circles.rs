//! Native point sprites for small circles on a flat, transparent or white
//! background. Never retain map imagery. Skip clipped and overlapping marks.
use super::*;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};

const LIMIT: usize = 512;
const BUDGET: usize = 1024 * 1024;
type Key = [u32; 6];
struct Sprite {
    fill: Color,
    stroke: Color,
    background: u8,
    bytes: Box<[u8]>,
}

#[derive(Default)]
struct Circles {
    sprites: HashMap<Key, Sprite>,
    order: VecDeque<Key>,
    bytes: usize,
}
thread_local! {
    static CIRCLES: RefCell<Circles> = RefCell::default();
}

// Include a two-pixel antialiasing margin outside the round stroke.
// The key keeps absolute float coordinates to preserve rasterizer rounding.
pub(super) fn draw(p: &mut Pixmap, x: f32, y: f32, s: &Style, builder: &mut PathStroker) -> bool {
    let pad = (s.radius + s.width * 0.5).ceil() as usize + 2;
    let side = 2 * pad + 1;
    if !x.is_finite()
        || !y.is_finite()
        || side > 32
        || x < pad as f32
        || y < pad as f32
        || x >= p.width() as f32 - pad as f32
        || y >= p.height() as f32 - pad as f32
    {
        return false;
    }
    let stride = p.width() as usize * 4;
    let start = (y as usize - pad) * stride + (x as usize - pad) * 4;
    let rows = || {
        (0..side).map(|r| {
            let a = start + r * stride;
            a..a + side * 4
        })
    };
    let bg = p.data()[start];
    if !matches!(bg, 0 | 255) || !rows().all(|r| p.data()[r].iter().all(|&b| b == bg)) {
        return false;
    }
    let key = [
        x.to_bits(),
        y.to_bits(),
        s.radius.to_bits(),
        s.width.to_bits(),
        p.width(),
        p.height(),
    ];
    CIRCLES.with_borrow_mut(|cache| {
        if let Some(hit) = cache.sprites.get(&key) {
            if hit.background != bg || hit.fill != s.fill || hit.stroke != s.stroke {
                return false;
            }
            for (r, data) in rows().zip(hit.bytes.chunks_exact(side * 4)) {
                p.data_mut()[r].copy_from_slice(data);
            }
            return true;
        }
        Part::paint_path(
            p,
            PathBuilder::from_circle(x, y, s.radius),
            true,
            s,
            Some(builder),
        );
        let len = side * side * 4;
        while cache.order.len() >= LIMIT || cache.bytes + len > BUDGET {
            let oldest = cache.order.pop_front().unwrap();
            cache.bytes -= cache.sprites.remove(&oldest).unwrap().bytes.len();
        }
        let mut bytes = Vec::with_capacity(len);
        for r in rows() {
            bytes.extend_from_slice(&p.data()[r]);
        }
        cache.bytes += len;
        cache.order.push_back(key);
        cache.sprites.insert(
            key,
            Sprite {
                fill: s.fill,
                stroke: s.stroke,
                background: bg,
                bytes: bytes.into_boxed_slice(),
            },
        );
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_points_match_draws_on_changed_backgrounds_and_styles() {
        let mut stroker = PathStroker::new();
        let mut hits = 0;
        for i in 0..LIMIT + 20 {
            let x = (i % 40) as f32 + 16.125;
            let y = (i / 40) as f32 + 17.25;
            for step in 0..6 {
                let mut s = Style::default();
                let mut p = Pixmap::new(80, 60).unwrap();
                if step == 2 {
                    s.fill = color(0x112244);
                }
                if step == 3 {
                    p.fill(Color::WHITE);
                }
                if step == 4 {
                    p.data_mut()[((y as usize * 80 + x as usize) * 4) + 3] = 80;
                }
                if step == 5 {
                    s.stroke = color(0x776655);
                }
                let mut expected = p.clone();
                if draw(&mut p, x, y, &s, &mut stroker) {
                    hits += 1;
                } else {
                    Part::paint_path(
                        &mut p,
                        PathBuilder::from_circle(x, y, s.radius),
                        true,
                        &s,
                        Some(&mut stroker),
                    );
                }
                Part::paint_path(
                    &mut expected,
                    PathBuilder::from_circle(x, y, s.radius),
                    true,
                    &s,
                    None,
                );
                assert!(p.data() == expected.data());
            }
        }
        assert_eq!(hits, (LIMIT + 20) * 2);
        CIRCLES.with_borrow(|cache| {
            assert!(cache.sprites.len() <= LIMIT && cache.bytes <= BUDGET);
            assert_eq!(cache.sprites.len(), cache.order.len());
        });
    }
}
