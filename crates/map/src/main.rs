mod raster;
use eonloci_core::View;
use eonloci_render::{
    Pixmap, draw_into,
    vector::{Layers, demo},
};
use eonloci_source::Limits;
use raster::Raster;
#[cfg(windows)]
mod win;
struct Scene {
    layers: Layers,
    home: View,
    local: bool,
    raster: Option<Raster>,
}
impl Scene {
    fn maps_label(&self) -> Option<String> {
        let info = self.layers.maps_info("file").ok()?;
        let truncated = info["truncated"].as_bool()?;
        Some(format!(
            "Maps | EPSG:4326 | truncated={} | count={} | version_id={}",
            truncated, info["count"], info["version_id"]
        ))
    }
    fn render(&mut self, v: View, w: u32, h: u32, previous: Option<Pixmap>) -> Pixmap {
        let mut p = previous
            .filter(|p| p.width() == w && p.height() == h)
            .unwrap_or_else(|| Pixmap::new(w, h).unwrap());
        if let Some(raster) = &mut self.raster {
            p.fill(eonloci_render::BACKGROUND);
            raster.paint(&mut p, v)
        } else if self.local {
            p.fill(eonloci_render::BACKGROUND)
        } else {
            draw_into(&mut p, v, false)
        }
        self.layers.paint(&mut p, v);
        p
    }
}
fn main() -> Result<(), String> {
    let mut scene = Scene {
        layers: demo(),
        home: View::default(),
        local: false,
        raster: None,
    };
    let mut smoke = false;
    let mut rgba = false;
    let mut inspect = None;
    let mut args = std::env::args().skip(1);
    let mut templates = vec![];
    let mut limits = Limits::default();
    while let Some(arg) = args.next() {
        if arg == "--xyz" {
            templates.push(args.next().ok_or("missing XYZ template")?);
            continue;
        }
        if arg == "--tile-cache-bytes" {
            limits.bytes = args
                .next()
                .ok_or("missing bytes")?
                .parse()
                .map_err(|_| "invalid byte limit")?;
            continue;
        }
        if arg == "--tile-concurrency" {
            limits.concurrent = args
                .next()
                .ok_or("missing concurrency")?
                .parse()
                .map_err(|_| "invalid concurrency")?;
            continue;
        }
        if arg == "--version" {
            println!("EonLociMap {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        if arg == "--rgba" {
            rgba = true;
            smoke = true;
            continue;
        }
        if arg == "--smoke" {
            smoke = true;
            continue;
        }
        if arg == "--maps-pick" {
            let mut coordinate = |limit: f64| {
                args.next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|x| x.abs() <= limit)
                    .ok_or("expected Maps longitude and latitude")
            };
            inspect = Some(View::new(coordinate(180.)?, coordinate(90.)?, 18.));
            smoke = true;
            continue;
        }
        let maps = arg == "--maps";
        if scene.local && (maps || scene.layers.maps_info("file")?.is_object()) {
            return Err("open one Maps page at a time".into());
        }
        let path = if maps {
            if args.next().as_deref() != Some("4326") {
                return Err("use --maps 4326 FILE for a verified longitude/latitude export".into());
            }
            args.next().ok_or("missing Maps file")?
        } else {
            arg
        };
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut layers = Layers::default();
        let empty = if maps {
            layers.add_maps("file", &text, 4326, &Default::default())?["count"] == 0
        } else {
            layers.load("file", &text, &Default::default())?;
            false
        };
        scene = Scene {
            home: if empty {
                View::new(0., 0., 1.)
            } else {
                layers.fit("file", 960, 600)?
            },
            layers,
            local: true,
            raster: None,
        };
    }
    if let Some(at) = inspect {
        if rgba
            || !templates.is_empty()
            || !scene.local
            || scene.layers.maps_info("file")?.is_null()
        {
            return Err("--maps-pick requires a Maps page without --rgba or --xyz".into());
        }
        println!("{}", scene.layers.pick(at, 0., 0.));
        return Ok(());
    }
    if !templates.is_empty() {
        if !scene.local {
            scene.layers = Layers::default();
            scene.home = View::new(0., 0., 1.);
        }
        scene.raster = Some(Raster::new(templates, limits)?);
    }
    if smoke {
        let mut p = scene.render(scene.home, 960, 600, None);
        if scene.raster.is_some() {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while scene.raster.as_ref().is_some_and(Raster::busy) {
                if std::time::Instant::now() >= deadline {
                    return Err("XYZ did not settle".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
                p = scene.render(scene.home, 960, 600, Some(p));
            }
            let stats = scene.raster.as_ref().unwrap().stats();
            if stats.failed > 0 {
                return Err(format!("XYZ failed {stats:?}"));
            }
            p = scene.render(scene.home, 960, 600, Some(p));
            if !rgba {
                println!("XYZ {:?}", scene.raster.as_ref().unwrap().stats());
            }
        } else if !scene.local {
            let hit = scene.layers.pick(scene.home, -35., 66.);
            assert_eq!(hit["id"], 3);
            assert_eq!(hit["layer"], "stops");
            if !rgba {
                println!("station=3 layers=park,route,stops");
            }
        }
        if rgba {
            use std::io::Write;
            return std::io::stdout()
                .lock()
                .write_all(p.data())
                .map_err(|e| e.to_string());
        }
        if scene.local
            && let Some(label) = scene.maps_label()
        {
            println!("{label}");
        }
        println!(
            "{} x {} RGBA OK {}",
            p.width(),
            p.height(),
            scene.layers.list()
        );
        return Ok(());
    }
    #[cfg(windows)]
    win::run(scene);
    #[cfg(not(windows))]
    println!("Use --smoke for the headless renderer or the Web SDK.");
    Ok(())
}
