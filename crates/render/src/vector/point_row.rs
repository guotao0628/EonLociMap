//! Decode ordinary two-coordinate points without building a feature object.
//! Everything else uses the general parser, including its error messages.
use super::{Feature, Geometry, V, View, valid_id};
use serde::Deserialize;
use serde_json::value::RawValue;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    geometry: &'a RawValue,
    #[serde(default)]
    properties: V,
    #[serde(default)]
    id: V,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    coordinates: [f64; 2],
}

pub(super) fn decode(text: &str) -> Option<Feature> {
    // Derived structs can also deserialize from arrays. Both GeoJSON
    // records must be objects, even when the array fields happen to fit.
    if !text.starts_with('{') {
        return None;
    }
    let row: Row<'_> = serde_json::from_str(text).ok()?;
    let geom = row.geometry.get();
    if row.kind != "Feature" || !geom.starts_with('{') || !valid_id(&row.id) {
        return None;
    }
    let point: Point<'_> = serde_json::from_str(geom).ok()?;
    let [lon, lat] = point.coordinates;
    if point.kind != "Point" || lon.abs() > 180. || lat.abs() > 90. {
        return None;
    }
    let props = match row.properties {
        V::Null => None,
        V::Object(fields) => Some(fields.into_iter().collect()),
        _ => return None,
    };
    Some(Feature {
        kind: "Point",
        geometry: Geometry::Point(View::new(lon, lat, 1.).pixel()),
        props,
        id: row.id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::Layers;
    use serde_json::json;

    #[test]
    fn point_rows_preserve_attributes_and_coordinate_limits() {
        for coords in [[-180., 90.], [180., -90.], [0.5, -0.125]] {
            let value = json!({"type":"Feature","geometry":{"type":"Point","coordinates":coords},
                "id":9007199254740991_i64,"properties":{"items":[true,{},null],"label":"山"}});
            let actual = decode(&value.to_string()).unwrap();
            let expected = Feature::parse(&value).unwrap();
            assert_eq!(actual.id, expected.id);
            assert_eq!(actual.properties(), expected.properties());
            match (actual.geometry, expected.geometry) {
                (Geometry::Point(a), Geometry::Point(b)) => assert_eq!(a, b),
                _ => panic!("expected points"),
            }
        }
    }

    #[test]
    fn special_rows_use_full_validation_without_partial_inserts() {
        let good = r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]}}"#;
        for row in [
            r#"["Feature",{"type":"Point","coordinates":[0,0]}]"#,
            r#"{"type":"Feature","geometry":["Point",[0,0]]}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[181,0]}}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,91]}}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0],"extra":1e999}}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"properties":[]}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"id":9007199254740992}"#,
        ] {
            assert!(decode(row).is_none());
            let mut layers = Layers::default();
            let text = format!(r#"{{"type":"FeatureCollection","features":[{good},{row}]}}"#);
            assert!(layers.load("a", &text, &V::Null).unwrap_err().contains('1'));
            assert!(layers.0.is_empty());
        }
        for row in [
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0,45]}}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"id":1,"id":2}"#,
            r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[0,0]},"extra":true}"#,
        ] {
            assert!(decode(row).is_none());
            let text = format!(r#"{{"type":"FeatureCollection","features":[{row}]}}"#);
            let mut layers = Layers::default();
            layers.load("a", &text, &V::Null).unwrap();
            let hit = layers.pick(View::new(0., 0., 10.), 0., 0.);
            assert!(!hit.is_null());
            assert_eq!(hit["id"], serde_json::from_str::<V>(row).unwrap()["id"]);
        }
    }
}
