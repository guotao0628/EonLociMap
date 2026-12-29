//! Small local GeoJSON layers. Rendering and picking use the same paths.
use super::*;
use serde_json::{Value as V, json};
type Pos = (f64, f64);
type Result<T> = std::result::Result<T, String>;
struct Feature {
    kind: String,
    parts: Vec<Vec<Pos>>,
    props: V,
    id: V,
}
fn array(v: &V) -> Result<&Vec<V>> {
    v.as_array().ok_or_else(|| "expected array".into())
}
fn pos(v: &V) -> Result<Pos> {
    let a = array(v)?;
    if a.len() >= 2 && a.iter().all(V::is_number) {
        let (x, y) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap());
        if x.abs() <= 180. && y.abs() <= 90. {
            return Ok((x, y));
        }
    }
    Err("expected WGS84 longitude, latitude".into())
}
fn line(v: &V) -> Result<Vec<Pos>> {
    let points = array(v)?.iter().map(pos).collect::<Result<Vec<_>>>()?;
    if points.len() < 2 {
        return Err("line needs at least two positions".into());
    }
    Ok(points)
}
impl Feature {
    fn parse(f: &V) -> Result<Self> {
        let g = if f["type"] == "Feature" {
            &f["geometry"]
        } else {
            f
        };
        let kind = g["type"].as_str().ok_or("missing geometry type")?;
        let c = &g["coordinates"];
        let parts = match kind {
            "Point" => vec![vec![pos(c)?]],
            "LineString" => vec![line(c)?],
            "Polygon" => {
                let rings = array(c)?.iter().map(line).collect::<Result<Vec<_>>>()?;
                if rings.is_empty() || rings.iter().any(|r| r.len() < 4 || r.first() != r.last()) {
                    return Err(
                        "polygon rings must be closed and have at least four positions".into(),
                    );
                }
                rings
            }
            _ => return Err(format!("unsupported geometry: {kind}")),
        };
        if !f["properties"].is_null() && !f["properties"].is_object() {
            return Err("invalid properties".into());
        }
        Ok(Self {
            kind: kind.into(),
            parts,
            props: f["properties"].clone(),
            id: f["id"].clone(),
        })
    }
    fn paint(&self, p: &mut Pixmap, v: View, origin: Pos, s: &Style) {
        let project = |&(x, y): &Pos| {
            let (a, b) = v.project(x, y);
            ((origin.0 + a) as f32, (origin.1 + b) as f32)
        };
        let point = self.kind == "Point";
        let poly = self.kind == "Polygon";
        let path = if point {
            let (x, y) = project(&self.parts[0][0]);
            PathBuilder::from_circle(x, y, s.radius)
        } else {
            let mut b = PathBuilder::new();
            for ring in &self.parts {
                let (x, y) = project(&ring[0]);
                b.move_to(x, y);
                for pt in &ring[1..] {
                    let (x, y) = project(pt);
                    b.line_to(x, y)
                }
                if poly {
                    b.close()
                }
            }
            b.finish()
        };
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        if poly || point {
            paint.set_color(s.fill);
            p.fill_path(
                &path,
                &paint,
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
        }
        paint.set_color(s.stroke);
        p.stroke_path(
            &path,
            &paint,
            &Stroke {
                width: s.width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
}
#[derive(Clone, Copy)]
struct Style {
    stroke: Color,
    fill: Color,
    width: f32,
    radius: f32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            stroke: color(0x084d49),
            fill: Color::from_rgba8(49, 172, 142, 150),
            width: 3.,
            radius: 8.,
        }
    }
}
impl Style {
    fn update(mut self, style: &V) -> Result<Self> {
        if style.is_null() {
            return Ok(self);
        }
        for (key, val) in style.as_object().ok_or("style must be an object")? {
            match key.as_str() {
                "stroke" | "fill" => {
                    let hex = val
                        .as_str()
                        .and_then(|v| v.strip_prefix('#'))
                        .ok_or("expected #RRGGBB or #RRGGBBAA")?;
                    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err("invalid hex color".into());
                    }
                    let n = u32::from_str_radix(hex, 16).unwrap();
                    let c = if hex.len() == 6 {
                        color(n)
                    } else {
                        Color::from_rgba8((n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, n as u8)
                    };
                    if key == "stroke" {
                        self.stroke = c
                    } else {
                        self.fill = c
                    }
                }
                "width" | "radius" => {
                    let n = val
                        .as_f64()
                        .filter(|x| (0.5..=64.).contains(x))
                        .ok_or("size outside 0.5..64")? as f32;
                    if key == "width" {
                        self.width = n
                    } else {
                        self.radius = n
                    }
                }
                _ => return Err(format!("unknown style: {key}")),
            }
        }
        Ok(self)
    }
}
struct Layer {
    name: String,
    features: Vec<Feature>,
    visible: bool,
    style: Style,
}
#[derive(Default)]
pub struct Layers(Vec<Layer>);
impl Layers {
    fn index(&self, name: &str) -> Result<usize> {
        self.0
            .iter()
            .position(|l| l.name == name)
            .ok_or_else(|| format!("unknown layer: {name}"))
    }
    pub fn add(&mut self, name: &str, data: &V, style: &V) -> Result<()> {
        if name.trim().is_empty() || self.index(name).is_ok() {
            return Err("empty or duplicate layer name".into());
        }
        let features = if data["type"] == "FeatureCollection" {
            array(&data["features"])?
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    if f["type"] != "Feature" {
                        return Err(format!("expected Feature at {i}"));
                    }
                    Feature::parse(f).map_err(|e| format!("feature {i}: {e}"))
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![Feature::parse(data)?]
        };
        self.0.push(Layer {
            name: name.into(),
            features,
            visible: true,
            style: Style::default().update(style)?,
        });
        Ok(())
    }
    pub fn load(&mut self, name: &str, text: &str, style: &V) -> Result<()> {
        self.add(
            name,
            &serde_json::from_str(text).map_err(|e| e.to_string())?,
            style,
        )
    }
    pub fn list(&self) -> V {
        V::Array(
            self.0
                .iter()
                .map(|l| json!({"name":l.name,"visible":l.visible,"count":l.features.len()}))
                .collect(),
        )
    }
    pub fn visible(&mut self, name: &str, b: bool) -> Result<()> {
        let i = self.index(name)?;
        self.0[i].visible = b;
        Ok(())
    }
    pub fn style(&mut self, name: &str, s: &V) -> Result<()> {
        let i = self.index(name)?;
        self.0[i].style = self.0[i].style.update(s)?;
        Ok(())
    }
    pub fn remove(&mut self, name: &str) -> Result<()> {
        let i = self.index(name)?;
        self.0.remove(i);
        Ok(())
    }
    pub fn reorder(&mut self, name: &str, to: usize) -> Result<()> {
        let i = self.index(name)?;
        if to >= self.0.len() {
            return Err("invalid layer index".into());
        }
        let l = self.0.remove(i);
        self.0.insert(to, l);
        Ok(())
    }
    pub fn fit(&self, name: &str, w: u32, h: u32) -> Result<View> {
        let layer = &self.0[self.index(name)?];
        let mut lo = (f64::INFINITY, f64::INFINITY);
        let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &(x, y) in layer.features.iter().flat_map(|f| f.parts.iter().flatten()) {
            let (a, b) = View::new(x, y, 1.).pixel();
            lo = (lo.0.min(a), lo.1.min(b));
            hi = (hi.0.max(a), hi.1.max(b))
        }
        if !lo.0.is_finite() {
            return Err("empty layer".into());
        }
        let z = 1.
            + ((w.saturating_sub(64).max(1) as f64 / (hi.0 - lo.0))
                .min(h.saturating_sub(64).max(1) as f64 / (hi.1 - lo.1)))
            .log2();
        let mut v = View::new(0., 0., 1.);
        v.pan(256. - (lo.0 + hi.0) / 2., 256. - (lo.1 + hi.1) / 2.);
        v.zoom_at(z.min(16.) - 1., 0., 0.);
        Ok(v)
    }
    pub fn paint(&self, p: &mut Pixmap, v: View) {
        let origin = (p.width() as f64 / 2., p.height() as f64 / 2.);
        for l in self.0.iter().filter(|l| l.visible) {
            for f in &l.features {
                f.paint(p, v, origin, &l.style)
            }
        }
    }
    /// Topmost painted feature within three pixels of a center-relative position.
    pub fn pick(&self, v: View, x: f64, y: f64) -> V {
        let mut mask = Pixmap::new(7, 7).unwrap();
        for l in self.0.iter().rev().filter(|l| l.visible) {
            for (i, f) in l.features.iter().enumerate().rev() {
                mask.fill(Color::TRANSPARENT);
                f.paint(&mut mask, v, (3.5 - x, 3.5 - y), &l.style);
                if mask.pixels().iter().any(|p| p.alpha() > 0) {
                    return json!({"layer":l.name,"index":i,"id":f.id,"type":f.kind,"properties":f.props});
                }
            }
        }
        V::Null
    }
}
pub fn demo() -> Layers {
    let data: V = serde_json::from_str(include_str!("../../../fixtures/river.geojson")).unwrap();
    let f = data["features"].as_array().unwrap();
    let mut l = Layers::default();
    l.add(
        "park",
        &f[0],
        &json!({"fill":"#42b78f5a","stroke":"#098365","width":2}),
    )
    .unwrap();
    l.add("route", &f[1], &json!({"stroke":"#e65a35","width":5}))
        .unwrap();
    l.add(
        "stops",
        &json!({"type":"FeatureCollection","features":&f[2..]}),
        &json!({"fill":"#113f41","stroke":"#ffffff","radius":8}),
    )
    .unwrap();
    l
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stacking() {
        let mut l = demo();
        let v = View::default();
        let hit = |l: &Layers| l.pick(v, -35., 66.);
        assert_eq!(hit(&l)["properties"]["name"], "观景桥");
        l.visible("stops", false).unwrap();
        assert_eq!(hit(&l)["layer"], "route");
        l.reorder("park", 2).unwrap();
        assert_eq!(hit(&l)["layer"], "park");
        l.remove("park").unwrap();
        assert_eq!(hit(&l)["layer"], "route");
    }
    #[test]
    fn hole() {
        let mut l = Layers::default();
        l.add("area",&json!({"type":"Polygon","coordinates":[[[119,29],[121,29],[121,31],[119,31],[119,29]],[[119.99,29.99],[120.01,29.99],[120.01,30.01],[119.99,30.01],[119.99,29.99]]]}),&V::Null).unwrap();
        assert!(l.pick(View::default(), 0., 0.).is_null());
        assert_eq!(l.pick(View::default(), 60., 0.)["layer"], "area");
    }
    #[test]
    fn invalid_input() {
        let mut l = demo();
        let before = l.list();
        for bad in [
            json!({"type":"Point","coordinates":[2,100]}),
            json!({"type":"Polygon","coordinates":[[[1,1],[2,2],[3,3],[4,4]]]}),
            json!({"type":"Unknown"}),
        ] {
            assert!(l.add("bad", &bad, &V::Null).is_err());
        }
        assert!(l.style("park", &json!({"width":-1})).is_err());
        assert!(l.reorder("route", 4).is_err());
        assert_eq!(l.list(), before)
    }
    #[test]
    fn fit_and_style() {
        let mut l = Layers::default();
        l.add(
            "p",
            &json!({"type":"Point","coordinates":[-74,40]}),
            &V::Null,
        )
        .unwrap();
        let v = l.fit("p", 480, 320).unwrap();
        assert_eq!(l.pick(v, 0., 0.)["layer"], "p");
        assert!(l.pick(v, 20., 0.).is_null());
        l.style("p", &json!({"radius":25,"fill":"#ff0000"}))
            .unwrap();
        assert_eq!(l.pick(v, 20., 0.)["layer"], "p");
    }
}
