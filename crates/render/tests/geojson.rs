use eonloci_core::View;
use eonloci_render::{Pixmap, vector::Layers};
use serde_json::{Value, json};

const SCENE: &str = include_str!("../../../fixtures/dateline.geojson");
const INVALID: &str = include_str!("../../../fixtures/invalid-geometries.json");
const PROBES: &str = include_str!("../../../fixtures/probes.json");

#[test]
fn bundled_samples_have_only_display_labels_in_properties() {
    let district = include_str!("../../../fixtures/river.geojson");
    for (text, fields) in [(district, &["name", "en"][..]), (SCENE, &["name"][..])] {
        let sample: Value = serde_json::from_str(text).unwrap();
        let features = sample["features"].as_array().unwrap();
        assert!(!features.is_empty());
        for (index, feature) in features.iter().enumerate() {
            let labels = feature["properties"].as_object().unwrap();
            assert_eq!(labels.len(), fields.len(), "feature {index}");
            for &field in fields {
                assert!(
                    labels[field].as_str().is_some_and(|s| !s.trim().is_empty()),
                    "missing {field} on feature {index}"
                );
            }
        }
    }
}

fn scene() -> (Layers, View) {
    let mut layers = Layers::default();
    layers.load("data", SCENE, &Value::Null).unwrap();
    let view = layers.fit("data", 960, 600).unwrap();
    (layers, view)
}
fn snapshot(layers: &Layers, v: View) -> (Value, Value, Vec<u8>) {
    let mut image = Pixmap::new(960, 600).unwrap();
    layers.paint(&mut image, v);
    let (x, y) = v.project(177., 2.);
    (layers.list(), layers.pick(v, x, y), image.take())
}

#[test]
fn six_geometries_keep_feature_identity_and_holes() {
    let (layers, v) = scene();
    assert!((v.center().0.abs() - 180.).abs() < 1e-8);
    assert!(v.center().1.abs() < 1e-8 && v.zoom() > 6.);
    assert_eq!(
        layers.list(),
        json!([{"name":"data","count":6,"visible":true}])
    );
    let data: Value = serde_json::from_str(SCENE).unwrap();
    let probes: Vec<(f64, f64, Option<usize>)> = serde_json::from_str(PROBES).unwrap();
    let image = snapshot(&layers, v).2;
    for (lon, lat, index) in probes {
        let (x, y) = v.project(lon, lat);
        assert!(x.abs() < 480. && y.abs() < 300.);
        let offset = ((y + 300.) as usize * 960 + (x + 480.) as usize) * 4;
        assert_eq!(image[offset + 3] > 0, index.is_some(), "pixel {lon} {lat}");
        let hit = layers.pick(v, x, y);
        if let Some(i) = index {
            let f = &data["features"][i];
            assert_eq!(
                hit,
                json!({"layer":"data","index":i,"id":f["id"],"properties":f["properties"],"type":f["geometry"]["type"]})
            );
        } else {
            assert!(hit.is_null());
        }
    }
}

#[test]
fn invalid_batch_preserves_existing_pixels_metadata_and_hit() {
    let (mut layers, v) = scene();
    let before = snapshot(&layers, v);
    let cases: Value = serde_json::from_str(INVALID).unwrap();
    for (label, bad) in cases.as_object().unwrap() {
        let batch = json!({"type":"FeatureCollection","features":[
            {"type":"Feature","geometry":{"type":"Point","coordinates":[177,2]}},
            {"type":"Feature","geometry":bad}
        ]});
        for result in [
            layers.add("trial", &batch, &Value::Null),
            layers.load("trial", &batch.to_string(), &Value::Null),
        ] {
            let error = result.expect_err(label);
            assert!(error.contains("feature 1"), "{label}: {error}");
        }
        assert!(snapshot(&layers, v) == before, "{label}");
    }
    layers.load("trial", SCENE, &Value::Null).unwrap();
    assert_eq!(layers.list()[1]["count"], 6);
}

#[test]
fn order_visibility_transparency_and_failed_edits_are_consistent() {
    let (mut l, v) = scene();
    let (x, y) = v.project(177., 2.);
    let hit = |l: &Layers| l.pick(v, x, y);
    let before = snapshot(&l, v);
    let pin = json!({"type":"Feature","id":0,"properties":null,"geometry":{"type":"Point","coordinates":[177,2]}});
    l.add("pin", &pin, &json!({"fill":"#ff0000"})).unwrap();
    assert_eq!(hit(&l)["id"], 0);
    let above = snapshot(&l, v);
    assert!(above.2 != before.2);
    assert!(l.load("pin", SCENE, &Value::Null).is_err());
    assert!(l.reorder("pin", 2).is_err());
    assert!(
        l.style("pin", &json!({"fill":"#ffff00","width":0}))
            .is_err()
    );
    assert!(l.add("bad", &pin, &json!({"radius":-2})).is_err());
    assert!(snapshot(&l, v) == above);
    l.visible("pin", false).unwrap();
    assert!(snapshot(&l, v).2 == before.2);
    assert_eq!(hit(&l)["id"], "90071992547409931234");
    l.visible("pin", true).unwrap();
    assert!(snapshot(&l, v) == above);
    l.reorder("pin", 0).unwrap();
    assert_eq!(hit(&l)["layer"], "data");
    l.reorder("pin", 1).unwrap();
    l.style("pin", &json!({"fill":"#00000000","stroke":"#ffffff00"}))
        .unwrap();
    assert_eq!(hit(&l)["layer"], "data");
    l.remove("pin").unwrap();
    assert!(snapshot(&l, v) == before);
}

#[test]
fn wide_exterior_keeps_hole_near_its_far_edge() {
    let mut layers = Layers::default();
    let area = json!({"type":"Polygon","coordinates":[
       [[-120,-10],[0,-10],[120,-10],[120,10],[0,10],[-120,10],[-120,-10]],
       [[95,-4],[100,-4],[100,4],[95,4],[95,-4]]
    ]});
    layers.add("wide", &area, &Value::Null).unwrap();
    let v = View::new(97., 0., 6.);
    assert!(layers.pick(v, 0., 0.).is_null());
    let (x, y) = v.project(92., 0.);
    assert_eq!(layers.pick(v, x, y)["layer"], "wide");
    let fitted = layers.fit("wide", 960, 600).unwrap();
    assert!(fitted.center().0.abs() < 1e-8);
}
#[test]
fn hemispheres_and_repeated_vertices_do_not_flip_or_collapse() {
    let mut l = Layers::default();
    let shape =
        json!({"type":"Polygon","coordinates":[[[0,-5],[180,-5],[180,5],[180,5],[0,5],[0,-5]]]});
    l.load("east", &format!("\u{feff}{shape}"), &Value::Null)
        .unwrap();
    assert_eq!(l.pick(View::new(90., 0., 4.), 0., 0.)["layer"], "east");
    assert!(l.pick(View::new(-90., 0., 4.), 0., 0.).is_null());
    let mut triangle = Layers::default();
    triangle
        .add(
            "triangle",
            &json!({"type":"Polygon","coordinates":[[[0,0,1],[1,0,1],[0,1,1],[0.0,0.0,1.0]]]}),
            &Value::Null,
        )
        .unwrap();
}
