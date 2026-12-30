//! Native companion to web/points.mjs. Each invocation uses one fresh process.
use eonloci_core::View;
use eonloci_render::{Pixmap, vector::Layers};
use std::{hint::black_box, time::Instant};

#[cfg(windows)]
fn peak_bytes() -> usize {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    // SAFETY: valid current process handle and writable buffer of the documented size.
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let len = std::mem::size_of_val(&counters) as u32;
        assert_ne!(
            K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, len),
            0
        );
        counters.PeakWorkingSetSize
    }
}
#[cfg(not(windows))]
fn peak_bytes() -> usize {
    0
}

fn sample(mut f: impl FnMut(usize), n: usize) -> Vec<f64> {
    for i in 0..20 {
        f(i)
    }
    (0..n)
        .map(|i| {
            let start = Instant::now();
            f(i);
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect()
}
fn main() {
    let mut layers = Layers::default();
    let data = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let started = Instant::now();
    layers.load("grid", &data, &Default::default()).unwrap();
    let load = started.elapsed().as_secs_f64() * 1000.;
    drop(data);
    assert_eq!(layers.list()[0]["count"], 10000);
    let mut view = View::new(0., 0., 12.);
    let pan = sample(
        |i| {
            view.pan(if i % 20 < 10 { 3. } else { -3. }, 0.);
            let mut p = Pixmap::new(960, 600).unwrap();
            layers.paint(&mut p, view);
            black_box(p);
        },
        120,
    );
    let hit = sample(
        |_| {
            let result = layers.pick(view, 0., 0.);
            assert_eq!(result["id"], 5050);
        },
        300,
    );
    let miss = sample(|_| assert!(layers.pick(view, 64., 64.).is_null()), 300);
    let peak = peak_bytes();
    println!(r#"{{"render":{pan:?},"hit":{hit:?},"miss":{miss:?},"load":{load},"peak":{peak}}}"#);
}
