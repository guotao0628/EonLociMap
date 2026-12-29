use eonloci_core::View;
use eonloci_render::draw;
#[cfg(windows)]
mod win;
fn main() {
    if std::env::args().any(|v| v == "--smoke") {
        let p = draw(View::default(), 960, 600, true);
        assert!(
            p.data()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|c| c[0] == 230 && c[1] == 90)
        );
        println!("{} x {} RGBA OK", p.width(), p.height());
        return;
    }
    #[cfg(windows)]
    win::run();
    #[cfg(not(windows))]
    println!("Use --smoke for the headless renderer or the Web SDK.");
}
