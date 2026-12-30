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
        let text = std::fs::read_to_string(&arg).map_err(|e| e.to_string())?;
        let mut layers = Layers::default();
        layers.load("file", &text, &Default::default())?;
        scene = Scene {
            home: layers.fit("file", 960, 600)?,
            layers,
            local: true,
            raster: None,
        };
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
