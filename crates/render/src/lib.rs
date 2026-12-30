//! Fictional riverside district in local pixels at zoom 12.
use eonloci_core::View;
pub use tiny_skia::Pixmap;
use tiny_skia::*;
fn color(rgb: u32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}
pub const STOPS: [(f32, f32); 5] = [
    (-300., 126.),
    (-152., 23.),
    (-35., 66.),
    (105., -75.),
    (270., -118.),
];
pub fn transform(v: View, w: u32, h: u32) -> Transform {
    let (x, y) = v.project(120., 30.);
    let s = (v.zoom() - 12.).exp2() as f32;
    Transform::from_row(
        s,
        0.,
        0.,
        s,
        w as f32 / 2. + x as f32,
        h as f32 / 2. + y as f32,
    )
}
pub fn draw(v: View, w: u32, h: u32, route: bool) -> Pixmap {
    let mut p = Pixmap::new(w, h).expect("nonempty viewport");
    draw_into(&mut p, v, route);
    p
}
/// Repaint an existing RGBA surface, clearing all previous contents.
pub fn draw_into(p: &mut Pixmap, v: View, route: bool) {
    let (w, h) = (p.width(), p.height());
    p.fill(color(0xeeeade));
    let tr = transform(v, w, h);
    let s = tr.sx;
    let mut paint = Paint::default();
    let mut seed = 712u32;
    for i in -28..28 {
        for j in -28..28 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = i as f32 * 59. + j as f32 * 12.;
            let y = j as f32 * 41. - i as f32 * 9.;
            let a = x * s + tr.tx;
            let b = y * s + tr.ty;
            if a < -90. * s || b < -52. * s || a > w as f32 || b > h as f32 + 12. * s {
                continue;
            }
            let mut path = PathBuilder::new();
            path.move_to(x, y);
            path.line_to(x + 54., y - 8.);
            path.line_to(x + 64., y + 28.);
            path.line_to(x + 10., y + 36.);
            path.close();
            paint.set_color(color(match seed % 13 {
                0 | 1 => 0xb8d7ad,
                2 => 0xd7e4c1,
                3..=6 => 0xe3dfd3,
                _ => 0xe8e4d9,
            }));
            p.fill_path(&path.finish().unwrap(), &paint, FillRule::Winding, tr, None);
        }
    }
    let mut line = |path: &Path, width: f32, c: u32| {
        paint.set_color(color(c));
        p.stroke_path(
            path,
            &paint,
            &Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            },
            tr,
            None,
        );
    };
    let mut b = PathBuilder::new();
    b.move_to(-1250., -360.);
    b.cubic_to(-460., -310., -470., 180., -195., -67.);
    b.cubic_to(50., -265., -60., 425., 328., 54.);
    b.cubic_to(510., -150., 670., -70., 1250., -70.);
    let river = b.finish().unwrap();
    line(&river, 99., 0xb3d6b3);
    line(&river, 76., 0x7fc6d5);
    let mut b = PathBuilder::new();
    b.move_to(-180., -1000.);
    b.cubic_to(220., -440., -519., -245., -259., -45.);
    let inlet = b.finish().unwrap();
    line(&inlet, 24., 0x7fc6d5);
    for (x, y, u, v) in [
        (-980., 255., 980., -44.),
        (-980., -30., 980., -328.),
        (-219., -660., 155., 640.),
        (80., -695., 475., 657.),
        (-685., -610., -290., 742.),
    ] {
        let mut b = PathBuilder::new();
        b.move_to(x, y);
        b.line_to(u, v);
        let path = b.finish().unwrap();
        line(&path, 12., 0xd5cdb8);
        line(&path, 9., 0xfffdf7);
    }
    if route {
        let mut b = PathBuilder::new();
        b.move_to(-300., 126.);
        for (x, y) in [
            (-256., 119.),
            (-267., 80.),
            (-152., 23.),
            (-91., 14.),
            (-35., 66.),
            (60., 52.),
            (105., -75.),
            (142., -81.),
            (149., -100.),
            (270., -118.),
        ] {
            b.line_to(x, y)
        }
        let path = b.finish().unwrap();
        line(&path, 9. / s, 0xffffff);
        line(&path, 5. / s, 0xe65a35);
        for (x, y) in STOPS {
            for (r, c) in [(10., 0xffffff), (7., 0x143f42), (3., 0xffb16b)] {
                paint.set_color(color(c));
                p.fill_path(
                    &PathBuilder::from_circle(x, y, r / s).unwrap(),
                    &paint,
                    FillRule::Winding,
                    tr,
                    None,
                );
            }
        }
    }
}
#[test]
fn layer() {
    let v = View::default();
    assert_ne!(
        draw(v, 400, 300, true).data(),
        draw(v, 400, 300, false).data()
    );
}
pub mod vector;
pub const BACKGROUND: Color = Color::WHITE;
