//! Keep an independent reference that never uses the index or interior test.
use super::*;

fn raster_pick(layers: &Layers, v: View, x: f64, y: f64) -> V {
    let mut mask = Pixmap::new(7, 7).unwrap();
    for layer in layers.0.iter().rev().filter(|l| l.visible) {
        for (i, f) in layer.features.iter().enumerate().rev() {
            mask.fill(Color::TRANSPARENT);
            f.paint(&mut mask, v, (3.5 - x, 3.5 - y), &layer.style);
            if mask.pixels().iter().any(|p| p.alpha() > 0) {
                return json!({"layer":layer.name,"index":i,"id":f.id,"type":f.kind,"properties":f.properties()});
            }
        }
    }
    V::Null
}

fn point(id: usize, lon: f64, lat: f64) -> V {
    json!({"type":"Feature","id":id,"geometry":{"type":"Point","coordinates":[lon,lat]},
        "properties":{"station":id}})
}

#[test]
fn interiors_edges_and_world_copies_match_raster() {
    let mut layers = Layers::default();
    layers
        .add("point", &point(4, -179.9, 45.), &V::Null)
        .unwrap();
    let v = View::new(179.8, 45., 9.5);
    let (x, y) = v.project(-179.9, 45.);
    let layer = &layers.0[0];
    assert!(layer.features[0].covers_center(v, x, y, &layer.style));
    assert!(!layer.features[0].covers_center(v, x + 8., y, &layer.style));
    for style in [
        json!({"radius":0.5,"width":0.5}),
        json!({"radius":2,"width":1,"fill":"#00994480"}),
        json!({"radius":8,"width":3,"fill":"#ffffffff"}),
        json!({"radius":8,"fill":"#00223300"}),
        json!({"radius":12,"fill":"#ffffff01","stroke":"#00000000"}),
        json!({"radius":64,"width":64,"fill":"#00ff00ff","stroke":"#0000ff77"}),
        json!({"stroke":"#00000000","fill":"#00000000"}),
    ] {
        layers.style("point", &style).unwrap();
        let r = f64::from(layers.0[0].style.radius);
        for offset in [0., -v.world(), v.world()] {
            for d in [0., 0.5, r - 1.5, r, r + 3.5, r + 5., r + 37.] {
                for (dx, dy) in [(d, 0.), (-d, 0.5), (0.5, d), (0.7 * d, -0.7 * d)] {
                    let (px, py) = (x + offset + dx, y + dy);
                    assert_eq!(
                        layers.pick(v, px, py),
                        raster_pick(&layers, v, px, py),
                        "style {style} at ({px}, {py})"
                    );
                }
            }
        }
    }
}

#[test]
fn repeated_queries_preserve_topmost_feature_and_recover() {
    let v = View::new(0., 0., 12.);
    let mut layers = Layers::default();
    let features: Vec<_> = (0..10000)
        .map(|i| point(i, (i % 100) as f64 / 20., (i / 100) as f64 / 20.))
        .collect();
    let data = json!({"type":"FeatureCollection","features":features});
    layers.add("grid", &data, &V::Null).unwrap();
    layers
        .add(
            "ring",
            &point(10000, 0., 0.),
            &json!({"radius":12,"fill":"#ffffff00"}),
        )
        .unwrap();
    for x in [0., 7.75, 11., 35.] {
        assert_eq!(layers.pick(v, x, 0.), raster_pick(&layers, v, x, 0.));
    }
    for n in 0..100 {
        layers.visible("ring", n % 2 == 0).unwrap();
        assert!(layers.style("grid", &json!({"radius":0})).is_err());
        for i in 0..100 {
            let (x, y) = v.project(i as f64 / 20., n as f64 / 20.);
            let hit = layers.pick(v, x, y);
            assert_eq!(hit["layer"], "grid");
            assert_eq!(hit["id"], n * 100 + i);
            assert_eq!(hit["properties"]["station"], hit["id"]);
            assert!(layers.pick(v, x + 64., y + 64.).is_null());
        }
    }
    layers.remove("grid").unwrap();
    assert!(layers.pick(v, 0., 0.).is_null());
    layers.add("grid", &point(7, 0., 0.), &V::Null).unwrap();
    assert_eq!(layers.pick(v, 0., 0.)["id"], 7);
}

#[test]
fn equal_latitudes_keep_paint_order_across_wrapped_queries() {
    let mut layers = Layers::default();
    let mut features: Vec<_> = (0..256)
        .map(|i| point(i, (i * 73 % 256) as f64 - 128., 1.))
        .collect();
    for (i, lon) in [0.001, 0., 0., 179.999, -179.999].into_iter().enumerate() {
        features.push(point(256 + i, lon, 1.));
    }
    layers
        .add(
            "row",
            &json!({"type":"FeatureCollection","features":features}),
            &V::Null,
        )
        .unwrap();
    let mut queries = vec![];
    for lon in [0., 179.999, -179.999, 31., -61.5] {
        let v = View::new(lon, 1., 12.5);
        for dx in [0., 3.25, 11., 40., -v.world(), v.world()] {
            queries.push((v, dx));
        }
    }
    for style in [
        json!({"radius":8}),
        json!({"radius":12,"fill":"#ffffff00","width":2}),
    ] {
        layers.style("row", &style).unwrap();
        for &(v, x) in &queries {
            assert_eq!(layers.pick(v, x, 0.), raster_pick(&layers, v, x, 0.));
        }
    }
}

#[test]
fn indexed_single_hits_borrow_and_mixed_rows_match_the_mask() {
    let mut layers = Layers::default();
    let features: Vec<_> = (0..256)
        .map(|i| point(i, (i % 128) as f64 / 20., (i / 128) as f64 / 100.))
        .collect();
    layers
        .add(
            "points",
            &json!({"type":"FeatureCollection","features":features}),
            &V::Null,
        )
        .unwrap();
    let v = View::new(1., 0., 12.);
    let one = layers.0[0].candidates(v, (0., 0.), (3.5, 3.5));
    assert!(matches!(one, Some(Cow::Borrowed([20]))));
    for z in [6., 7.25, 9., 12.] {
        let v = View::new(1., 0., z);
        for x in [-13., 0., 5.5, 12., 42.] {
            assert_eq!(layers.pick(v, x, 0.), raster_pick(&layers, v, x, 0.));
        }
    }
}
