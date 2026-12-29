use eonloci_core::View;
use eonloci_render::draw;
use std::cell::RefCell;
#[derive(Default)]
struct State {
    v: View,
    layers: Layers,
    io: Vec<u8>,
    data: Vec<u8>,
    tiles: Vec<f64>,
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
        let mut p = draw(m.v, w, h, route);
        m.layers.paint(&mut p, m.v);
        m.data = p.take();
        m.data.as_ptr()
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
impl State {
    fn apply(&mut self) -> Result<V, String> {
        let a: V = serde_json::from_slice(&self.io).map_err(|e| e.to_string())?;
        let name = a[1].as_str().unwrap_or_default();
        match a[0].as_str().unwrap_or_default() {
            "demo" => self.layers = demo(),
            "add" => self.layers.add(name, &a[2], &a[3])?,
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
        let mut p = eonloci_render::Pixmap::new(w, h).unwrap();
        m.layers.paint(&mut p, m.v);
        m.data = p.take();
        for px in m.data.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                for x in &mut px[..3] {
                    *x = ((*x as u32 * 255 + a / 2) / a) as u8
                }
            }
        }
        m.data.as_ptr()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_buffers() {
        assert!(input(MAX_INPUT + 1).is_null());
        assert!(overlay(0, 1).is_null());
        assert!(frame(4097, 1, false).is_null());
        assert!(xyz(u32::MAX, u32::MAX).is_null());
        assert_eq!(value(3), 0.);
        assert!(!overlay(1, 1).is_null());
    }
}
