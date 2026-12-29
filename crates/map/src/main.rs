use eonloci_core::View;
use eonloci_render::{
    Pixmap, draw,
    vector::{Layers, demo},
};
#[cfg(windows)]
mod win;
struct Scene {
    layers: Layers,
    home: View,
    local: bool,
}
impl Scene {
    fn render(&self, v: View, w: u32, h: u32) -> Pixmap {
        let mut p = if self.local {
            let mut p = Pixmap::new(w, h).unwrap();
            p.fill(eonloci_render::BACKGROUND);
            p
        } else {
            draw(v, w, h, false)
        };
        self.layers.paint(&mut p, v);
        p
    }
}
fn main() -> Result<(), String> {
    let mut scene = Scene {
        layers: demo(),
        home: View::default(),
        local: false,
    };
    let mut smoke = false;
    let mut rgba = false;
    for arg in std::env::args().skip(1) {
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
        };
    }
    if smoke {
        let p = scene.render(scene.home, 960, 600);
        if !scene.local {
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
