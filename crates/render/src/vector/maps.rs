//! Opt-in reader for an EonLociDB Maps observation page. No database connection.
use super::*;
use std::collections::HashSet;

pub(super) struct PageInfo {
    version: String,
    truncated: bool,
}

fn identifier(v: &V) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty() && !s.contains(char::is_control))
}

fn check_reference(v: &V) -> Result<()> {
    if v.get("crs").is_some() || v.get("srid").is_some_and(|n| n != 4326) {
        return Err("unexpected CRS or conflicting SRID".into());
    }
    Ok(())
}

// The same properties must survive the JavaScript number boundary.
fn safe_numbers(v: &V) -> bool {
    match v {
        V::Number(n) => n
            .as_f64()
            .is_some_and(|x| x.abs() <= 9_007_199_254_740_991.),
        V::Object(o) => o.values().all(safe_numbers),
        V::Array(a) => a.iter().all(safe_numbers),
        _ => true,
    }
}

fn observation<'a>(f: &'a V, seen: &mut HashSet<&'a str>) -> Result<Feature> {
    let g = &f["geometry"];
    check_reference(f)?;
    check_reference(g)?;
    if f["type"] != "Feature" || g["type"] != "Point" || array(&g["coordinates"])?.len() != 2 {
        return Err("expected a 2D Point feature".into());
    }
    let id = identifier(&f["id"]).ok_or("expected string observation ID")?;
    if !seen.insert(id) {
        return Err("duplicate observation ID".into());
    }
    let props = &f["properties"];
    if props["observation_id"] != f["id"] {
        return Err("properties.observation_id must match id".into());
    }
    if let Some(point) = props.get("point")
        && (array(point)?.len() != 2 || pos(point)? != pos(&g["coordinates"])?)
    {
        return Err("point disagrees with geometry".into());
    }
    if !safe_numbers(props) {
        return Err("property outside safe numeric range, use a string".into());
    }
    Feature::parse(f)
}

impl Layers {
    /// Supply the verified query SRID. The CLI export does not carry it.
    /// A failed import leaves the existing view and layer stack unchanged.
    pub fn add_maps(&mut self, name: &str, text: &str, srid: u32, style: &V) -> Result<V> {
        if srid != 4326 {
            return Err("Maps requires SRID 4326 (longitude, latitude)".into());
        }
        if name.trim().is_empty() || self.index(name).is_ok() {
            return Err("empty or duplicate layer name".into());
        }
        let page: V = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))
            .map_err(|e| e.to_string())?;
        check_reference(&page)?;
        if page["type"] != "FeatureCollection" {
            return Err("expected Maps FeatureCollection".into());
        }
        let version = identifier(&page["version_id"]).ok_or("expected string version_id")?;
        let truncated = page["truncated"]
            .as_bool()
            .ok_or("expected boolean truncated")?;
        let rows = array(&page["features"])?;
        let mut seen = HashSet::with_capacity(rows.len());
        let features = rows
            .iter()
            .enumerate()
            .map(|(i, f)| observation(f, &mut seen).map_err(|e| format!("feature {i}: {e}")))
            .collect::<Result<Vec<_>>>()?;
        let info = PageInfo {
            version: version.into(),
            truncated,
        };
        self.insert(name, features, style, Some(Box::new(info)))?;
        self.maps_info(name)
    }

    /// Metadata belongs to this layer. Ordinary GeoJSON layers return null.
    pub fn maps_info(&self, name: &str) -> Result<V> {
        let layer = &self.0[self.index(name)?];
        Ok(layer.maps.as_ref().map_or(V::Null, |p| {
            json!({
                "version_id": p.version, "truncated": p.truncated,
                "srid":4326, "count":layer.features.len()
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = include_str!("../../../../fixtures/maps.geojson");

    #[test]
    fn preserves_page_and_pick_through_layer_changes() {
        let mut l = Layers::default();
        let page: V = serde_json::from_str(SAMPLE).unwrap();
        let meta = l
            .add_maps("rain", &format!("\u{feff}{SAMPLE}"), 4326, &V::Null)
            .unwrap();
        assert_eq!(
            meta,
            json!({"srid":4326,"version_id":"sample-01","count":2,"truncated":true})
        );
        l.load("raw", SAMPLE, &V::Null).unwrap();
        l.reorder("rain", 1).unwrap();
        l.style("rain", &json!({"radius":8})).unwrap();
        for f in page["features"].as_array().unwrap() {
            let (x, y) = pos(&f["geometry"]["coordinates"]).unwrap();
            let hit = l.pick(View::new(x, y, 15.), 0., 0.);
            assert_eq!(hit["layer"], "rain");
            assert_eq!(hit["id"], f["id"]);
            assert_eq!(hit["properties"], f["properties"]);
        }
        l.visible("rain", false).unwrap();
        assert_eq!(l.maps_info("rain").unwrap(), meta);
        assert_eq!(l.maps_info("raw").unwrap(), V::Null);
        l.remove("rain").unwrap();
        assert!(l.maps_info("rain").is_err());
        l.load("rain", SAMPLE, &V::Null).unwrap();
        assert_eq!(l.maps_info("rain").unwrap(), V::Null);
    }

    #[test]
    fn empty_page_retains_its_version() {
        let mut l = Layers::default();
        let page = json!({"type":"FeatureCollection","features":[],"version_id":"v2","truncated":false,"srid":4326});
        let meta = l
            .add_maps("empty", &page.to_string(), 4326, &V::Null)
            .unwrap();
        assert_eq!(
            meta,
            json!({"srid":4326,"version_id":"v2","truncated":false,"count":0})
        );
        assert!(l.fit("empty", 960, 600).is_err());
        assert!(l.pick(View::default(), 0., 0.).is_null());
    }

    #[test]
    fn rejects_invalid_page_before_installing_any_rows() {
        let mut l = Layers::default();
        let meta = l.add_maps("base", SAMPLE, 4326, &V::Null).unwrap();
        let before = l.list();
        assert!(l.add_maps("base", SAMPLE, 4326, &V::Null).is_err());
        assert!(l.add_maps("bad", SAMPLE, 3857, &V::Null).is_err());
        assert!(l.add_maps("bad", "{", 4326, &V::Null).is_err());
        assert!(
            l.add_maps("bad", SAMPLE, 4326, &json!({"radius":-1}))
                .is_err()
        );
        for (key, v) in [
            ("/type", json!("Feature")),
            ("/features", V::Null),
            ("/srid", json!(3857)),
            ("/crs", json!({})),
            ("/version_id", json!(" ")),
            ("/version_id", json!(42)),
            ("/truncated", json!("false")),
            ("/features/1/id", json!(1)),
            ("/features/1/properties", V::Null),
            ("/features/1/properties/observation_id", json!("other")),
            (
                "/features/1/properties/rain_mm",
                json!([9007199254740992_u64]),
            ),
            ("/features/1/properties/point", json!([30, 110])),
            ("/features/1/geometry/type", json!("MultiPoint")),
            ("/features/1/geometry/coordinates", json!([110, 30, 123])),
            ("/features/1/geometry/coordinates", json!([200, 30])),
            ("/features/1/geometry/crs", json!({})),
        ] {
            let mut p: V = serde_json::from_str(SAMPLE).unwrap();
            let (parent, field) = key.rsplit_once('/').unwrap();
            p.pointer_mut(parent).unwrap()[field] = v;
            assert!(
                l.add_maps("bad", &p.to_string(), 4326, &V::Null).is_err(),
                "{key}"
            );
        }
        let mut p: V = serde_json::from_str(SAMPLE).unwrap();
        p["features"][1] = p["features"][0].clone();
        assert!(
            l.add_maps("bad", &p.to_string(), 4326, &V::Null)
                .unwrap_err()
                .contains("duplicate")
        );
        assert_eq!(l.list(), before);
        assert_eq!(l.maps_info("base").unwrap(), meta);
    }
}
