# Changelog

## v0.2.0

- Load WGS84 Point, LineString and Polygon geometries, including polygon holes, Features and FeatureCollections.
- Add layer styles, visibility, ordering, removal, fit and topmost picking in Rust and the Web SDK.
- Open local files on Windows and in the browser. The shared [river dataset](fixtures/river.geojson) contains seven synthetic features.
- CPU preview for small local layers. Multi-geometries, GeometryCollection, null geometries, antimeridian splitting and GPU acceleration remain unsupported.

## v0.1.0

Initial Web Mercator camera, synthetic scene, Windows host and WebAssembly adapter.
