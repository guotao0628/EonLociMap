use std::process::Command;

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/maps.geojson");

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_eonloci-map"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn maps_smoke_and_explicit_pick() {
    let out = run(&["--smoke", "--maps", "4326", SAMPLE]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("truncated=true | count=2 | version_id=\"sample-01\""));
    assert!(!text.contains("rain_mm"));
    let pick = run(&["--maps", "4326", SAMPLE, "--maps-pick", "110.02", "30.04"]);
    assert!(pick.status.success());
    let hit = String::from_utf8(pick.stdout).unwrap();
    assert!(hit.contains("\"id\":\"90071992547409931234\"") && hit.contains("\"rain_mm\":12.5"));
}

#[test]
fn rejects_missing_reference_and_ambiguous_inputs() {
    for args in [
        &["--smoke", "--maps", SAMPLE][..],
        &["--smoke", "--maps", "3857", SAMPLE],
        &["--maps", "4326", SAMPLE, "--maps-pick", "NaN", "30"],
        &["--smoke", "--maps", "4326", SAMPLE, SAMPLE],
        &[
            "--rgba",
            "--maps",
            "4326",
            SAMPLE,
            "--maps-pick",
            "110",
            "30",
        ],
        &["--maps-pick", "110", "30"],
    ] {
        let out = run(args);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}
