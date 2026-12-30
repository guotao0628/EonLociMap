mod overlay_cache;
mod xyz_cache;
use eonloci_core::View;
use eonloci_render::{Pixmap, draw_into};
use std::cell::RefCell;
#[derive(Default)]
struct State {
    v: View,
    layers: Layers,
    io: Vec<u8>,
    surface: Option<Pixmap>,
    overlays: overlay_cache::Cache,
    tiles: Vec<f64>,
    cache: eonloci_source::TileCache,
}
const MAX_INPUT: usize = 8 * 1024 * 1024;
fn valid_size(w: u32, h: u32) -> bool {
    (1..=4096).contains(&w) && (1..=4096).contains(&h)
}
thread_local! {static MAP:RefCell<State>=RefCell::default();}
#[unsafe(no_mangle)]
pub extern "C" fn reset(lon: f64, lat: f64, z: f64) {
    MAP.with_borrow_mut(|m| m.v = View::new(lon, lat, z))
}
#[unsafe(no_mangle)]
pub extern "C" fn pan(dx: f64, dy: f64) {
    MAP.with_borrow_mut(|m| m.v.pan(dx, dy))
}
#[unsafe(no_mangle)]
pub extern "C" fn zoom(d: f64, x: f64, y: f64) {
    MAP.with_borrow_mut(|m| m.v.zoom_at(d, x, y))
}
#[unsafe(no_mangle)]
pub extern "C" fn value(k: u32) -> f64 {
    MAP.with_borrow(|m| match k {
        0 => m.v.center().0,
        1 => m.v.center().1,
        2 => m.v.zoom(),
        _ => m.tiles.len() as f64,
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn frame(w: u32, h: u32, route: bool) -> *const u8 {
    if !valid_size(w, h) {
        return std::ptr::null();
    }
    MAP.with_borrow_mut(|m| {
        let p = surface(&mut m.surface, w, h);
        m.overlays.forget_surface();
        draw_into(p, m.v, route);
        m.layers.paint(p, m.v);
        p.data().as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn xyz(w: u32, h: u32) -> *const f64 {
    MAP.with_borrow_mut(|m| {
        m.tiles.clear();
        if !valid_size(w, h) {
            return std::ptr::null();
        }
        for t in eonloci_source::tiles(m.v, w, h) {
            m.tiles
                .extend([t.z as f64, t.x as f64, t.y as f64, t.left, t.top, t.size])
        }
        m.tiles.as_ptr()
    })
}

use eonloci_render::vector::{Layers, demo};
use serde_json::{Value as V, json};
#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    MAP.with_borrow_mut(|m| {
        if len > MAX_INPUT {
            m.io.clear();
            return std::ptr::null_mut();
        }
        m.io.resize(len, 0);
        m.io.as_mut_ptr()
    })
}
fn surface(slot: &mut Option<Pixmap>, w: u32, h: u32) -> &mut Pixmap {
    if slot
        .as_ref()
        .is_some_and(|p| p.width() != w || p.height() != h)
    {
        // Both draw_into and overlay overwrite every pixel. Keep one
        // allocation across small resizes, but release a large canvas
        // when switching to a much smaller one. Dimensions are validated.
        let mut rgba = slot.take().unwrap().take();
        let len = w as usize * h as usize * 4;
        if len <= rgba.capacity() && rgba.capacity() <= (4 * len).max(256 * 1024) {
            rgba.resize(len, 0);
            *slot = Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(w, h).unwrap());
        }
    }
    slot.get_or_insert_with(|| Pixmap::new(w, h).unwrap())
}
impl State {
    fn apply(&mut self) -> Result<V, String> {
        if self.io.starts_with(br#"["add","#) {
            let args: Vec<&serde_json::value::RawValue> =
                serde_json::from_slice(&self.io).map_err(|e| e.to_string())?;
            if args.len() < 3 {
                return Err("missing layer data".into());
            }
            let name: String = serde_json::from_str(args[1].get()).map_err(|e| e.to_string())?;
            let style: V = serde_json::from_str(args.get(3).map_or("null", |v| v.get()))
                .map_err(|e| e.to_string())?;
            self.layers.load(&name, args[2].get(), &style)?;
            self.overlays.clear();
            return Ok(V::Null);
        }
        let a: V = serde_json::from_slice(&self.io).map_err(|e| e.to_string())?;
        let name = a[1].as_str().unwrap_or_default();
        let op = a[0].as_str().unwrap_or_default();
        // Keep read-only queries and tile requests independent of vector pixels.
        // Default to invalidation for any future layer command.
        if !matches!(
            op,
            "mapsInfo"
                | "list"
                | "pick"
                | "fit"
                | "tileInit"
                | "tileReset"
                | "tileStats"
                | "tilePlan"
        ) {
            self.overlays.clear();
        }
        match op {
            op @ ("tileInit" | "tileReset" | "tileStats" | "tilePlan") => {
                return self.xyz_command(op, &a);
            }
            "demo" => self.layers = demo(),
            "add" => self.layers.add(name, &a[2], &a[3])?,
            "addMaps" => {
                let data = a[2].as_str().ok_or("expected Maps GeoJSON text")?;
                let srid = a[3]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or("expected Maps SRID")?;
                return self.layers.add_maps(name, data, srid, &a[4]);
            }
            "mapsInfo" => return self.layers.maps_info(name),
            "visible" => self
                .layers
                .visible(name, a[2].as_bool().ok_or("expected boolean")?)?,
            "style" => self.layers.style(name, &a[2])?,
            "move" => self.layers.reorder(
                name,
                a[2].as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or("invalid index")?,
            )?,
            "remove" => self.layers.remove(name)?,
            "list" => return Ok(self.layers.list()),
            "pick" => {
                return Ok(self.layers.pick(
                    self.v,
                    a[1].as_f64().ok_or("bad x")?,
                    a[2].as_f64().ok_or("bad y")?,
                ));
            }
            "fit" => {
                let size = |i: usize| {
                    a[i].as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|n| (1..=4096).contains(n))
                        .ok_or("invalid viewport")
                };
                self.v = self.layers.fit(name, size(2)?, size(3)?)?
            }
            _ => return Err("unknown operation".into()),
        }
        Ok(V::Null)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn command() -> *const u8 {
    MAP.with_borrow_mut(|m| {
        let result = match m.apply() {
            Ok(value) => json!({"value":value}),
            Err(error) => json!({"error":error}),
        };
        m.io = result.to_string().into_bytes();
        m.io.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
    MAP.with_borrow(|m| m.io.len())
}
#[unsafe(no_mangle)]
pub extern "C" fn overlay(w: u32, h: u32) -> *const u8 {
    if !valid_size(w, h) {
        return std::ptr::null();
    }
    MAP.with_borrow_mut(|m| {
        let p = surface(&mut m.surface, w, h);
        m.overlays.draw(p, m.v, |p| {
            m.layers.paint(p, m.v);
            straight_rgba(p.data_mut());
        });
        p.data().as_ptr()
    })
}
// Convert premultiplied RGBA for ImageData. Most 16-pixel blocks on a
// sparse layer are clear. Check them a word at a time without requiring
// alignment, and handle the short final block pixel by pixel.
fn straight_rgba(data: &mut [u8]) {
    let (blocks, tail) = data.as_chunks_mut::<64>();
    for block in blocks {
        if block
            .as_chunks::<8>()
            .0
            .iter()
            .fold(0u64, |bits, word| bits | u64::from_ne_bytes(*word))
            != 0
        {
            convert_pixels(block);
        }
    }
    convert_pixels(tail);
}

fn convert_pixels(bytes: &mut [u8]) {
    for px in bytes.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for x in &mut px[..3] {
                *x = ((*x as u32 * 255 + a / 2) / a) as u8
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_overlay_matches_pixel_conversion() {
        for offset in 0..16 {
            for alpha in 0..=255u8 {
                let mut actual = vec![0u8; 64 * 2 + 4 * (offset + 1)];
                let mut expected = actual.clone();
                for i in [4 * offset, 128 + 4 * offset] {
                    let px = [alpha, alpha / 2, alpha / 3, alpha];
                    actual[i..i + 4].copy_from_slice(&px);
                    expected[i..i + 4].copy_from_slice(&px);
                    if alpha != 0 {
                        for x in &mut expected[i..i + 3] {
                            *x = (f64::from(*x) * 255. / f64::from(alpha)).round() as u8;
                        }
                    }
                }
                straight_rgba(&mut actual);
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn bounded_buffers() {
        assert!(input(MAX_INPUT + 1).is_null());
        assert!(overlay(0, 1).is_null());
        assert!(frame(4097, 1, false).is_null());
        assert!(xyz(u32::MAX, u32::MAX).is_null());
        assert_eq!(value(3), 0.);
        assert!(!overlay(1, 1).is_null());
    }

    #[test]
    fn nearby_sizes_reuse_storage_and_large_shrinks_release_it() {
        let mut slot = None;
        let p = surface(&mut slot, 961, 601);
        let ptr = p.data().as_ptr();
        for (w, h) in [(640, 360), (960, 600), (601, 961), (961, 601)] {
            let p = surface(&mut slot, w, h);
            assert_eq!(p.data().as_ptr(), ptr);
            assert_eq!((p.width(), p.height()), (w, h));
            assert_eq!(p.data().len(), (w * h * 4) as usize);
        }
        surface(&mut slot, 1, 1);
        assert!(slot.unwrap().take().capacity() < 1024);
    }
}
