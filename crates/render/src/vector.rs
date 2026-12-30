//! Small local GeoJSON layers. Rendering and picking use the same paths.
#[cfg(not(target_arch = "wasm32"))]
mod circles;
mod maps;
#[cfg(test)]
mod pick_tests;
mod point_row;
mod polygon;
use super::*;
use serde_json::{Value as V, json};
use std::borrow::Cow;
type Pos = (f64, f64);
type Result<T> = std::result::Result<T, String>;
enum Geometry {
    Point(Pos),
    Paths(Vec<Part>),
}
// Attributes are immutable once loaded. A contiguous slice avoids keeping
// a tree node per small object. Null remains distinct from an empty object.
type Fields = Box<[(String, V)]>;
struct Feature {
    kind: &'static str,
    geometry: Geometry,
    props: Option<Fields>,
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
fn valid_id(id: &V) -> bool {
    id.is_null() || id.is_string() || id.as_f64().is_some_and(|n| n.abs() <= 9007199254740991.)
}
impl Feature {
    fn validate(f: &V) -> Result<(&'static str, Geometry)> {
        let g = if f["type"] == "Feature" {
            &f["geometry"]
        } else {
            f
        };
        let name = g["type"].as_str().ok_or("missing geometry type")?;
        let kind = [
            "Point",
            "LineString",
            "Polygon",
            "MultiPoint",
            "MultiLineString",
            "MultiPolygon",
        ]
        .into_iter()
        .find(|&k| k == name)
        .ok_or_else(|| format!("unsupported geometry: {name}"))?;
        let c = &g["coordinates"];
        let single = kind.strip_prefix("Multi").unwrap_or(kind);
        let geometry = if kind == "Point" {
            let (x, y) = pos(c)?;
            Geometry::Point(View::new(x, y, 1.).pixel())
        } else if single != kind {
            let items = array(c)?;
            if items.is_empty() {
                return Err("empty multi geometry".into());
            }
            Geometry::Paths(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        Part::new(single, item).map_err(|err| format!("part {i}: {err}"))
                    })
                    .collect::<Result<Vec<_>>>()?,
            )
        } else {
            Geometry::Paths(vec![Part::new(kind, c)?])
        };
        if !valid_id(&f["id"]) {
            return Err("use a string for large IDs; expected string or safe number".into());
        }
        if !f["properties"].is_null() && !f["properties"].is_object() {
            return Err("invalid properties".into());
        }
        Ok((kind, geometry))
    }
    fn parse(f: &V) -> Result<Self> {
        let (kind, geometry) = Self::validate(f)?;
        Ok(Self {
            kind,
            geometry,
            props: f["properties"]
                .as_object()
                .map(|fields| fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
            id: f["id"].clone(),
        })
    }
    // A streamed row is discarded after conversion. Keep its attribute
    // allocations instead of duplicating the property tree and string ID.
    fn from_row(mut row: V) -> Result<Self> {
        let (kind, geometry) = Self::validate(&row)?;
        Ok(Self {
            kind,
            geometry,
            props: match row.get_mut("properties").map(V::take) {
                Some(V::Object(fields)) => Some(fields.into_iter().collect()),
                _ => None,
            },
            id: row.get_mut("id").map_or(V::Null, V::take),
        })
    }
    fn properties(&self) -> V {
        self.props.as_ref().map_or(V::Null, |fields| {
            V::Object(fields.iter().cloned().collect())
        })
    }
    fn paint(&self, p: &mut Pixmap, v: View, origin: Pos, s: &Style) {
        self.paint_with(p, v, origin, s, None)
    }
    fn paint_with(
        &self,
        p: &mut Pixmap,
        v: View,
        origin: Pos,
        s: &Style,
        mut stroker: Option<&mut PathStroker>,
    ) {
        match &self.geometry {
            Geometry::Paths(parts) => {
                for part in parts {
                    part.draw(p, v, origin, s)
                }
            }
            Geometry::Point((x, y)) => {
                let (cx, cy) = v.pixel();
                let world = v.world();
                let scale = world / 512.;
                let top = origin.1 - cy + y * scale;
                let left = origin.0 - cx;
                let pad = f64::from(s.radius + s.width * 0.5) + 1.;
                if top < -pad || top > p.height() as f64 + pad {
                    return;
                }
                let first = ((-pad - left - x * scale) / world).ceil() as i64;
                let last = ((p.width() as f64 + pad - left - x * scale) / world).floor() as i64;
                for copy in first..=last {
                    let sx = (left + copy as f64 * world + x * scale) as f32;
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(builder) = stroker.as_deref_mut().filter(|_| s.width > 1.)
                        && circles::draw(p, sx, top as f32, s, builder)
                    {
                        continue;
                    }
                    Part::paint_path(
                        p,
                        PathBuilder::from_circle(sx, top as f32, s.radius),
                        true,
                        s,
                        stroker.as_deref_mut(),
                    )
                }
            }
        }
    }
    // A filled point well inside the 7x7 pick mask covers its center pixel.
    // Leave more than the half-diagonal for subpixel rasterization. This is
    // only a positive test: edges, faint fills and strokes still use paint().
    fn covers_center(&self, v: View, x: f64, y: f64, style: &Style) -> bool {
        let Geometry::Point((px, py)) = self.geometry else {
            return false;
        };
        if style.fill.alpha() < 0.5 || style.radius < 2. {
            return false;
        }
        let (cx, cy) = v.pixel();
        let world = v.world();
        // Avoid cancellation for out-of-viewport queries many worlds away.
        if x.abs() > 16. * world {
            return false;
        }
        let scale = world / 512.;
        let dx = px * scale - cx - x;
        let dx = dx - (dx / world).round() * world;
        let dy = py * scale - cy - y;
        let inner = f64::from(style.radius) - 1.5;
        dx * dx + dy * dy <= inner * inner
    }
    fn bounds(&self, mut emit: impl FnMut(Pos, Pos)) {
        match &self.geometry {
            Geometry::Point(pt) => emit(*pt, *pt),
            Geometry::Paths(parts) => {
                for part in parts {
                    emit(part.lo, part.hi)
                }
            }
        }
    }
}
// Coordinates in zoom-1 pixels, unwrapped along each path. Keep holes
// in the same copy of the world as the exterior ring.
struct Part {
    rings: Vec<Vec<Pos>>,
    lo: Pos,
    hi: Pos,
    point: bool,
    poly: bool,
}
impl Part {
    fn new(kind: &str, c: &V) -> Result<Self> {
        let mut rings = match kind {
            "Point" => vec![vec![pos(c)?]],
            "LineString" => vec![line(c)?],
            "Polygon" => polygon::parse(c)?,
            _ => return Err(format!("unsupported geometry: {kind}")),
        };
        let mut lo = (f64::INFINITY, f64::INFINITY);
        let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut shell_center = 0.;
        for (i, ring) in rings.iter_mut().enumerate() {
            let mut last = ring[0].0;
            let mut offset = 0.;
            let (mut west, mut east) = (f64::INFINITY, f64::NEG_INFINITY);
            for pt in ring.iter_mut() {
                let (lon, lat) = *pt;
                // Keep the input direction for exactly half a world and preserve +180.
                if lon - last > 180. {
                    offset -= 512.;
                }
                if lon - last < -180. {
                    offset += 512.;
                }
                last = lon;
                let x = (lon / 360. + 0.5) * 512. + offset;
                let y = View::new(lon, lat, 1.).pixel().1;
                west = west.min(x);
                east = east.max(x);
                lo.1 = lo.1.min(y);
                hi.1 = hi.1.max(y);
                *pt = (x, y);
            }
            ring.dedup();
            if kind == "LineString" && ring.len() < 2 {
                return Err("line collapses to a single projected point".into());
            }
            let center = (west + east) * 0.5;
            if i == 0 {
                shell_center = center;
            }
            // A hole may start on the far side of a wide shell or at the dateline.
            let shift = 512. * ((shell_center - center) / 512.).round();
            if shift != 0. {
                for pt in ring {
                    pt.0 += shift;
                }
            }
            lo.0 = lo.0.min(west + shift);
            hi.0 = hi.0.max(east + shift);
        }
        if kind == "Polygon" {
            polygon::validate(&rings)?;
        }
        if hi.0 - lo.0 > 512. {
            return Err("path winds around the world".into());
        }
        Ok(Self {
            rings,
            lo,
            hi,
            point: kind == "Point",
            poly: kind == "Polygon",
        })
    }
    fn draw(&self, p: &mut Pixmap, v: View, origin: Pos, s: &Style) {
        let world = v.world();
        let scale = world / 512.;
        let (cx, cy) = v.pixel();
        let top = origin.1 - cy;
        let left = origin.0 - cx;
        let pad = f64::from(s.width * 0.5 + if self.point { s.radius } else { 0. }) + 1.;
        if top + self.hi.1 * scale < -pad || top + self.lo.1 * scale > p.height() as f64 + pad {
            return;
        }
        let first = ((-pad - left - self.hi.0 * scale) / world).ceil() as i64;
        let last = ((p.width() as f64 + pad - left - self.lo.0 * scale) / world).floor() as i64;
        for k in first..=last {
            self.draw_copy(p, (left + k as f64 * world, top), scale, s)
        }
    }
    fn draw_copy(&self, p: &mut Pixmap, origin: Pos, scale: f64, s: &Style) {
        let project =
            |&(x, y): &Pos| ((origin.0 + x * scale) as f32, (origin.1 + y * scale) as f32);
        let point = self.point;
        let poly = self.poly;
        let path = if point {
            let (x, y) = project(&self.rings[0][0]);
            PathBuilder::from_circle(x, y, s.radius)
        } else {
            let mut b = PathBuilder::new();
            for ring in &self.rings {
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
        Self::paint_path(p, path, poly || point, s, None)
    }
    fn paint_path(
        p: &mut Pixmap,
        path: Option<Path>,
        filled: bool,
        s: &Style,
        stroker: Option<&mut PathStroker>,
    ) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        if filled {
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
        let stroke = Stroke {
            width: s.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        // Circle paths are already in screen coordinates. Reuse the outline
        // builder within the frame, leaving hairlines to the rasterizer.
        if let Some(builder) = stroker.filter(|_| s.width > 1.) {
            if let Some(outline) = builder.stroke(&path, &stroke, 1.) {
                p.fill_path(
                    &outline,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        } else {
            p.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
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
    maps: Option<Box<maps::PageInfo>>,
    // Immutable, sorted feature indices. Style and layer changes need no rebuild.
    by_y: Vec<usize>,
    visible: bool,
    style: Style,
}
impl Layer {
    // Only simple point layers are indexed. Keep the full scan for paths, small
    // collections and views covering most of the index.
    fn candidates(&self, v: View, center: Pos, half: Pos) -> Option<Cow<'_, [usize]>> {
        if self.by_y.is_empty() {
            return None;
        }
        let world = v.world();
        let scale = world / 512.;
        let pad = f64::from(self.style.radius + self.style.width * 0.5) + 2.;
        let (cx, cy) = v.pixel();
        let qx = cx + center.0;
        let qy = cy + center.1;
        let dy = half.1 + pad;
        let at = |i: usize| match self.features[i].geometry {
            Geometry::Point(p) => p,
            _ => unreachable!(),
        };
        let a = self.by_y.partition_point(|&i| at(i).1 * scale < qy - dy);
        let b = self.by_y.partition_point(|&i| at(i).1 * scale <= qy + dy);
        if b - a > self.features.len() / 2 && half.0 > 4. {
            return None;
        }
        let row = &self.by_y[a..b];
        let dx = half.0 + pad;
        // Equal latitudes are ordered west to east. A narrow query can
        // borrow a single result without a scan, allocation or sort.
        // Keep the periodic filter at either edge of the world.
        if row.is_empty() {
            return Some(Cow::Borrowed(row));
        }
        let local = qx > dx && qx + dx < world;
        let slice = if local && at(row[0]).1 == at(row[row.len() - 1]).1 {
            let start = row.partition_point(|&i| at(i).0 * scale - qx < -dx);
            let end = row.partition_point(|&i| at(i).0 * scale - qx <= dx);
            if end - start <= 1 {
                return Some(Cow::Borrowed(&row[start..end]));
            }
            &row[start..end]
        } else {
            row
        };
        let mut ids: Vec<_> = slice
            .iter()
            .copied()
            .filter(|&i| {
                let delta = at(i).0 * scale - qx;
                if local {
                    delta.abs() <= dx
                } else {
                    (delta - world * (delta / world).round()).abs() <= dx
                }
            })
            .collect();
        ids.sort_unstable();
        Some(Cow::Owned(ids))
    }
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
        self.insert(name, features, style, None)
    }
    fn insert(
        &mut self,
        name: &str,
        features: Vec<Feature>,
        style: &V,
        maps: Option<Box<maps::PageInfo>>,
    ) -> Result<()> {
        let mut by_y = Vec::new();
        if features.len() >= 128
            && features
                .iter()
                .all(|f| matches!(f.geometry, Geometry::Point(_)))
        {
            by_y.extend(0..features.len());
            let point = |i: usize| match features[i].geometry {
                Geometry::Point(p) => p,
                _ => unreachable!(),
            };
            by_y.sort_unstable_by(|&a, &b| {
                let (ax, ay) = point(a);
                let (bx, by) = point(b);
                ay.total_cmp(&by).then_with(|| ax.total_cmp(&bx))
            });
        }
        self.0.push(Layer {
            name: name.into(),
            features,
            maps,
            by_y,
            visible: true,
            style: Style::default().update(style)?,
        });
        Ok(())
    }
    pub fn load(&mut self, name: &str, text: &str, style: &V) -> Result<()> {
        use serde_json::value::RawValue;
        use std::collections::BTreeMap;
        if name.trim().is_empty() || self.index(name).is_ok() {
            return Err("empty or duplicate layer name".into());
        }
        // Borrow slices of the input instead of retaining every JSON object.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let fields: BTreeMap<String, &RawValue> =
            serde_json::from_str(text).map_err(|e| e.to_string())?;
        if fields
            .get("type")
            .and_then(|t| serde_json::from_str::<String>(t.get()).ok())
            .as_deref()
            != Some("FeatureCollection")
        {
            return self.add(
                name,
                &serde_json::from_str(text).map_err(|e| e.to_string())?,
                style,
            );
        }
        let rows: Vec<&RawValue> =
            serde_json::from_str(fields.get("features").ok_or("missing features")?.get())
                .map_err(|e| e.to_string())?;
        let mut features = Vec::with_capacity(rows.len());
        for (i, row) in rows.into_iter().enumerate() {
            if let Some(feature) = point_row::decode(row.get()) {
                features.push(feature);
                continue;
            }
            let value: V =
                serde_json::from_str(row.get()).map_err(|e| format!("feature {i}: {e}"))?;
            if value["type"] != "Feature" {
                return Err(format!("expected Feature at {i}"));
            }
            features.push(Feature::from_row(value).map_err(|e| format!("feature {i}: {e}"))?);
        }
        self.insert(name, features, style, None)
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
        if w == 0 || h == 0 {
            return Err("empty viewport".into());
        }
        let mut spans = Vec::with_capacity(layer.features.len());
        let mut lo = (0., f64::INFINITY);
        let mut hi = (0., f64::NEG_INFINITY);
        for f in &layer.features {
            f.bounds(|min, max| {
                lo.1 = lo.1.min(min.1);
                hi.1 = hi.1.max(max.1);
                let x = min.0.rem_euclid(512.);
                spans.push((x, x + (max.0 - min.0)));
            })
        }
        if spans.is_empty() {
            return Err("empty layer".into());
        }
        // Remove the widest uncovered gap on a circular axis, respecting full segments.
        spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut end = spans
            .iter()
            .map(|r| r.1 - 512.)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut gap = 0.;
        for (start, stop) in spans {
            if start - end > gap {
                gap = start - end;
                lo.0 = start
            }
            end = end.max(stop);
        }
        hi.0 = lo.0 + 512. - gap;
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
        let mut stroker = PathStroker::new();
        for l in self.0.iter().filter(|l| l.visible) {
            if let Some(ids) = l.candidates(v, (0., 0.), origin) {
                for &i in ids.iter() {
                    l.features[i].paint_with(p, v, origin, &l.style, Some(&mut stroker))
                }
            } else {
                for f in &l.features {
                    f.paint_with(p, v, origin, &l.style, Some(&mut stroker))
                }
            }
        }
    }
    /// Topmost painted feature within three pixels of a center-relative position.
    pub fn pick(&self, v: View, x: f64, y: f64) -> V {
        if !x.is_finite() || !y.is_finite() {
            return V::Null;
        }
        let mut mask = None;
        for l in self.0.iter().rev().filter(|l| l.visible) {
            if l.style.fill.alpha() == 0. && l.style.stroke.alpha() == 0. {
                continue;
            }
            let ids = l.candidates(v, (x, y), (3.5, 3.5));
            let n = ids.as_ref().map_or(l.features.len(), |list| list.len());
            for rank in (0..n).rev() {
                let i = ids.as_ref().map_or(rank, |list| list[rank]);
                let f = &l.features[i];
                if !f.covers_center(v, x, y, &l.style) {
                    let mask = mask.get_or_insert_with(|| Pixmap::new(7, 7).unwrap());
                    mask.fill(Color::TRANSPARENT);
                    f.paint(mask, v, (3.5 - x, 3.5 - y), &l.style);
                    if !mask.pixels().iter().any(|p| p.alpha() > 0) {
                        continue;
                    }
                }
                let mut hit = json!({"layer":l.name,"index":i,"id":f.id,"type":f.kind});
                hit["properties"] = f.properties();
                return hit;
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
    #[test]
    fn dateline() {
        let mut l = Layers::default();
        l.add(
            "cross",
            &json!({"type":"LineString","coordinates":[[179,0],[-179,0]]}),
            &V::Null,
        )
        .unwrap();
        let v = l.fit("cross", 800, 600).unwrap();
        assert!((v.center().0.abs() - 180.).abs() < 1e-8);
        assert!(v.zoom() > 8.);
        assert_eq!(l.pick(v, 0., 0.)["layer"], "cross");
        assert!(l.pick(View::new(0., 0., 2.), 0., 0.).is_null());
        assert!(l.fit("cross", 0, 10).is_err());
    }
    #[test]
    fn multipart_identity_and_holes() {
        let mut l = Layers::default();
        let v = View::new(0., 0., 7.);
        for (kind, coords) in [
            ("MultiPoint", json!([[10, 1], [0, 0]])),
            (
                "MultiLineString",
                json!([[[5, 1], [6, 1]], [[-1, 0], [1, 0]]]),
            ),
            (
                "MultiPolygon",
                json!([
                    [
                        [[3, 3], [5, 3], [5, 5], [3, 5], [3, 3]],
                        [[3.5, 3.5], [4.5, 3.5], [4.5, 4.5], [3.5, 4.5], [3.5, 3.5]]
                    ],
                    [[[-1, -1], [1, -1], [1, 1], [-1, 1], [-1, -1]]]
                ]),
            ),
        ] {
            l.add("multi",&json!({"type":"Feature","id":"9007199254740993","geometry":{"type":kind,"coordinates":coords}}),&V::Null).unwrap();
            let hit = l.pick(v, 0., 0.);
            assert_eq!(hit["type"], kind);
            assert_eq!(hit["id"], "9007199254740993");
            let (x, y) = v.project(4., 4.);
            assert!(l.pick(v, x, y).is_null());
            assert_eq!(l.list()[0]["count"], 1);
            l.remove("multi").unwrap();
        }
    }
    #[test]
    fn invalid_collection_is_atomic() {
        let mut l = demo();
        let before = l.list();
        for id in [json!(true), json!({}), json!(9007199254740992u64)] {
            let f = json!({"type":"Feature","geometry":{"type":"Point","coordinates":[120,30]},"id":id});
            assert!(l.add("bad",&json!({"type":"FeatureCollection","features":[{"type":"Feature","geometry":f["geometry"]},f]}),&V::Null).is_err());
        }
        assert_eq!(l.list(), before);
    }

    #[test]
    fn indexed_grid_matches_full_scan() {
        let features:Vec<_>=(0..10000).map(|id|json!({"type":"Feature","id":id,"geometry":{"type":"Point","coordinates":[((id%100)-50) as f64/20.,((id/100)-50) as f64/20.]}})).collect();
        let text = json!({"type":"FeatureCollection","features":features}).to_string();
        let mut grid = Layers::default();
        grid.load("grid", &text, &V::Null).unwrap();
        assert_eq!(grid.0[0].by_y.len(), 10000);
        let view = View::new(0., 0., 12.);
        assert!(
            grid.0[0]
                .candidates(view, (64., 64.), (3.5, 3.5))
                .unwrap()
                .is_empty()
        );
        assert_eq!(grid.pick(view, 0., 0.)["id"], 5050);
        let snapshot = |l: &Layers| {
            let mut p = Pixmap::new(960, 600).unwrap();
            l.paint(&mut p, view);
            let hits: Vec<_> = (0..25)
                .map(|n| {
                    l.pick(
                        view,
                        (n % 5 - 2) as f64 * 145.64,
                        (n / 5 - 2) as f64 * 145.64,
                    )
                })
                .collect();
            (p.take(), hits, l.pick(view, 64., 64.))
        };
        let indexed = snapshot(&grid);
        grid.0[0].by_y.clear();
        let reference = snapshot(&grid);
        assert!(indexed.0 == reference.0);
        assert_eq!(indexed.1, reference.1);
        assert_eq!(indexed.2, V::Null);
        assert_eq!(indexed.2, reference.2);
    }
    #[test]
    fn wrapped_and_stacked_candidates_keep_order() {
        let mut data:Vec<_>=(0..160).map(|id|json!({"type":"Feature","id":id,"geometry":{"type":"Point","coordinates":[0,id-80]}})).collect();
        for id in [160, 161] {
            data.push(json!({"type":"Feature","id":id,"geometry":{"type":"Point","coordinates":[-179.9,0]}}));
        }
        let mut l = Layers::default();
        l.add(
            "wrap",
            &json!({"type":"FeatureCollection","features":data}),
            &V::Null,
        )
        .unwrap();
        let v = View::new(179.9, 0., 9.5);
        let (x, y) = v.project(-179.9, 0.);
        assert_eq!(l.pick(v, x, y)["id"], 161);
        assert!(l.pick(v, x + 31., y).is_null());
        l.style("wrap", &json!({"radius":33})).unwrap();
        assert_eq!(l.pick(v, x + 31., y)["id"], 161);
        l.style("wrap", &json!({"fill":"#00000000","stroke":"#00000000"}))
            .unwrap();
        assert_eq!(l.pick(v, x, y), V::Null);
    }
    #[test]
    fn streamed_attributes_match_borrowed_features() {
        let view = View::new(0., 0., 12.);
        for mut row in [
            json!({}),
            json!({"id":0,"properties":null}),
            json!({"id":1,"properties":{}}),
            json!({"id":2,"properties":{"":true}}),
            json!({"id":"a","properties":{"items":[null,false,3],"标记":"水","nested":{"a":1}}}),
            json!({"id":"9007199254740993","properties":{"label":"山","a":[null,{"v":0}]}}),
        ] {
            row["type"] = json!("Feature");
            row["geometry"] = json!({"type":"Point","coordinates":[0,0]});
            let data = json!({"type":"FeatureCollection","features":[row]});
            let mut borrowed = Layers::default();
            let mut streamed = Layers::default();
            borrowed.add("f", &data, &V::Null).unwrap();
            streamed.load("f", &data.to_string(), &V::Null).unwrap();
            let hit = streamed.pick(view, 0., 0.);
            assert!(!hit.is_null());
            assert_eq!(hit["properties"], data["features"][0]["properties"]);
            assert_eq!(hit["id"], data["features"][0]["id"]);
            assert_eq!(hit, borrowed.pick(view, 0., 0.));
            let mut detached = hit;
            detached["properties"] = json!({"edited":true});
            assert_eq!(
                streamed.pick(view, 0., 0.)["properties"],
                data["features"][0]["properties"]
            );
        }
    }
    #[test]
    fn raw_collection_load_is_atomic() {
        let mut l = demo();
        let before = l.list();
        let bad = r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]}},{"type":"Feature","geometry":null}]}"#;
        assert!(
            l.load("bad", bad, &V::Null)
                .unwrap_err()
                .contains("feature 1")
        );
        assert_eq!(l.list(), before);
        l.load(
            "empty",
            r#"{"type":"FeatureCollection","features":[]}"#,
            &V::Null,
        )
        .unwrap();
        assert!(l.fit("empty", 10, 10).is_err());
    }

    #[test]
    fn shared_stroker_matches_individual_strokes() {
        let view = View::new(179.99, 0., 8.);
        let mut layers = Layers::default();
        for (i, width) in [0.5, 1., 1.01, 3., 9., 64.].into_iter().enumerate() {
            let features = [
                (179.99, 0.),
                (-179.99, 0.01),
                (179.89, -0.007),
                (179.63, 0.1),
            ]
            .map(
                |(x, y)| json!({"type":"Feature","geometry":{"type":"Point","coordinates":[x,y]}}),
            );
            layers.add(&i.to_string(),&json!({"type":"FeatureCollection","features":features}),
                &json!({"width":width,"radius":2.25+i as f64,"stroke":"#217fff80","fill":"#c833665a"})).unwrap();
        }
        for (w, h) in [(129, 65), (32, 32), (143, 77)] {
            let mut actual = Pixmap::new(w, h).unwrap();
            actual.fill(color(0xbadbea));
            let mut expected = actual.clone();
            let origin = (w as f64 / 2., h as f64 / 2.);
            for layer in &layers.0 {
                for f in &layer.features {
                    f.paint(&mut expected, view, origin, &layer.style);
                }
            }
            layers.paint(&mut actual, view);
            assert!(actual.data() == expected.data());
        }
    }
}
