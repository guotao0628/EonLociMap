//! Web Mercator camera. Coordinates are longitude, latitude in degrees.
#[derive(Clone, Copy, Debug)]
pub struct View {
    x: f64,
    y: f64,
    z: f64,
}
impl Default for View {
    fn default() -> Self {
        Self::new(120., 30., 12.)
    }
}
impl View {
    pub fn new(lon: f64, lat: f64, z: f64) -> Self {
        let lon = if lon.is_finite() { lon } else { 0. };
        let lat = if lat.is_finite() { lat } else { 0. };
        let z = if z.is_finite() { z } else { 1. };
        let x = (lon / 360. + 0.5).rem_euclid(1.);
        let y = 0.5
            - lat
                .clamp(-85.05112878, 85.05112878)
                .to_radians()
                .tan()
                .asinh()
                / std::f64::consts::TAU;
        Self {
            x,
            y: y.clamp(0., 1.),
            z: z.clamp(1., 19.),
        }
    }
    pub fn center(self) -> (f64, f64) {
        (
            (self.x - 0.5) * 360.,
            ((0.5 - self.y) * std::f64::consts::TAU)
                .sinh()
                .atan()
                .to_degrees(),
        )
    }
    pub fn zoom(self) -> f64 {
        self.z
    }
    pub fn world(self) -> f64 {
        256. * self.z.exp2()
    }
    pub fn pixel(self) -> (f64, f64) {
        (self.x * self.world(), self.y * self.world())
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        self.x = (self.x - dx / self.world()).rem_euclid(1.);
        self.y = (self.y - dy / self.world()).clamp(0., 1.);
    }
    /// Anchor is relative to the viewport center in screen pixels.
    pub fn zoom_at(&mut self, d: f64, x: f64, y: f64) {
        if !d.is_finite() || !x.is_finite() || !y.is_finite() {
            return;
        }
        let old = self.world();
        self.z = (self.z + d).clamp(1., 19.);
        let k = 1. - self.world() / old;
        self.pan(x * k, y * k)
    }
    pub fn project(self, lon: f64, lat: f64) -> (f64, f64) {
        let p = Self::new(lon, lat, self.z);
        (
            ((p.x - self.x + 0.5).rem_euclid(1.) - 0.5) * self.world(),
            (p.y - self.y) * self.world(),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let (a, b) = View::default().center();
        assert!((a - 120.).abs() + (b - 30.).abs() < 1e-9)
    }
    #[test]
    fn anchor() {
        let mut v = View::default();
        let (x, y) = v.project(120.01, 30.02);
        v.zoom_at(1.5, x, y);
        let (a, b) = v.project(120.01, 30.02);
        assert!((a - x).abs() + (b - y).abs() < 1e-7)
    }
    #[test]
    fn invalid_gesture_does_not_poison_view() {
        let mut v = View::default();
        let before = v.pixel();
        v.pan(f64::NAN, 1.);
        v.zoom_at(1., f64::INFINITY, 0.);
        assert_eq!(before, v.pixel());
        assert!(View::new(f64::NAN, 0., f64::NAN).world().is_finite());
    }
    #[test]
    fn limits() {
        let mut v = View::new(179., 90., 30.);
        assert_eq!(v.zoom(), 19.);
        v.pan(-v.world() / 180., 1.);
        assert!((v.center().0 + 179.).abs() < 1e-6);
        assert!(v.center().1 < 86.)
    }
}
