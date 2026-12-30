mod cache;
pub use cache::*;
use eonloci_core::View;
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub z: u32,
    pub x: u32,
    pub y: u32,
    pub left: f64,
    pub top: f64,
    pub size: f64,
}
/// Slippy map tiles with horizontal wrap and no vertical wrap.
pub fn tiles(v: View, w: u32, h: u32) -> Vec<Tile> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let z = v.zoom().floor() as u32;
    let n = 1i64 << z;
    let size = v.world() / n as f64;
    let (cx, cy) = v.pixel();
    let (l, t) = (cx - w as f64 / 2., cy - h as f64 / 2.);
    let mut out = vec![];
    for y in ((t / size).floor() as i64).max(0)..(((t + h as f64) / size).ceil() as i64).min(n) {
        for x in (l / size).floor() as i64..((l + w as f64) / size).ceil() as i64 {
            out.push(Tile {
                z,
                x: x.rem_euclid(n) as u32,
                y: y as u32,
                left: x as f64 * size - l,
                top: y as f64 * size - t,
                size,
            });
        }
    }
    out
}
#[test]
fn wrap() {
    let t = tiles(View::new(180., 0., 2.), 256, 256);
    assert_eq!(t.len(), 4);
    assert_eq!((t[0].x, t[1].x), (3, 0))
}
#[test]
fn pole() {
    assert!(
        tiles(View::new(0., 90., 1.), 800, 800)
            .iter()
            .all(|t| t.y < 2 && t.x < 2)
    )
}
#[test]
fn empty_and_exact_edges() {
    let v = View::default();
    assert!(tiles(v, 0, 600).is_empty());
    assert!(tiles(v, 800, 0).is_empty());
    let t = tiles(View::new(0., 0., 1.), 512, 512);
    assert_eq!(t.len(), 4);
    assert_eq!((t[3].x, t[3].y), (1, 1));
}
