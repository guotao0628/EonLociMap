use eonloci_core::View;
use eonloci_render::draw;
use std::cell::RefCell;
#[derive(Default)]
struct State {
    v: View,
    data: Vec<u8>,
    tiles: Vec<f64>,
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
    MAP.with_borrow_mut(|m| {
        m.data = draw(m.v, w, h, route).take();
        m.data.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn xyz(w: u32, h: u32) -> *const f64 {
    MAP.with_borrow_mut(|m| {
        m.tiles.clear();
        for t in eonloci_source::tiles(m.v, w, h) {
            m.tiles
                .extend([t.z as f64, t.x as f64, t.y as f64, t.left, t.top, t.size])
        }
        m.tiles.as_ptr()
    })
}
