use super::*;
use std::{mem::zeroed, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
#[derive(Default)]
struct App {
    view: View,
    scene: Option<Scene>,
    surface: Option<Pixmap>,
    start: Option<(f64, f64)>,
    drag: Option<(f64, f64)>,
}
thread_local! {static APP:std::cell::RefCell<App>=Default::default();}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: Windows supplies a live window handle for each callback. Painting
    // borrows the local DIB only until StretchDIBits returns on the UI thread.
    unsafe {
        let mut r: RECT = zeroed();
        GetClientRect(hwnd, &mut r);
        let (w, h) = (r.right, r.bottom);
        let (x, y) = (lp as i16 as f64, (lp >> 16) as i16 as f64);
        match msg {
            WM_PAINT => {
                let mut ps = zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                if w > 0 && h > 0 {
                    let mut p = APP.with_borrow_mut(|a| {
                        a.scene.as_mut().unwrap().render(
                            a.view,
                            w as u32,
                            h as u32,
                            a.surface.take(),
                        )
                    });
                    let busy = APP.with_borrow(|a| {
                        a.scene
                            .as_ref()
                            .and_then(|s| s.raster.as_ref())
                            .is_some_and(Raster::busy)
                    });
                    if busy {
                        SetTimer(hwnd, 1, 40, None);
                    } else {
                        KillTimer(hwnd, 1);
                    }
                    for px in p.data_mut().as_chunks_mut::<4>().0.iter_mut() {
                        px.swap(0, 2)
                    }
                    let mut info: BITMAPINFO = zeroed();
                    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                    info.bmiHeader.biWidth = w;
                    info.bmiHeader.biHeight = -h;
                    info.bmiHeader.biPlanes = 1;
                    info.bmiHeader.biBitCount = 32;
                    StretchDIBits(
                        dc,
                        0,
                        0,
                        w,
                        h,
                        0,
                        0,
                        w,
                        h,
                        p.data().as_ptr().cast(),
                        &info,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );
                    APP.with_borrow_mut(|a| a.surface = Some(p));
                }
                EndPaint(hwnd, &ps);
                return 0;
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                APP.with_borrow_mut(|a| {
                    a.drag = Some((x, y));
                    a.start = a.drag
                })
            }
            WM_CANCELMODE | WM_KILLFOCUS => {
                APP.with_borrow_mut(|a| {
                    a.start = None;
                    a.drag = None;
                });
                // Releasing capture may synchronously dispatch WM_CAPTURECHANGED.
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            WM_CAPTURECHANGED | WM_LBUTTONUP => {
                APP.with_borrow_mut(|a| {
                    a.drag = None;
                    if msg == WM_CAPTURECHANGED {
                        a.start = None;
                    }
                });
                if msg == WM_LBUTTONUP {
                    let click = APP.with_borrow_mut(|a| {
                        a.start
                            .take()
                            .is_some_and(|(u, v)| (x - u).hypot(y - v) < 4.)
                    });
                    ReleaseCapture();
                    if click {
                        let hit = APP.with_borrow(|a| {
                            a.scene.as_ref().unwrap().layers.pick(
                                a.view,
                                x - w as f64 / 2.,
                                y - h as f64 / 2.,
                            )
                        });
                        let maps = APP.with_borrow(|a| a.scene.as_ref().unwrap().maps_label());
                        let label = if let Some(meta) = maps {
                            if hit.is_null() {
                                format!("EonLociMap | {meta}")
                            } else {
                                format!("EonLociMap | {meta} | id={}", hit["id"])
                            }
                        } else if hit.is_null() {
                            String::from("EonLociMap")
                        } else {
                            format!(
                                "EonLociMap | {} #{} | id={} | {}",
                                hit["type"], hit["index"], hit["id"], hit["properties"]
                            )
                        };
                        let title: Vec<u16> = label
                            .chars()
                            .take(240)
                            .collect::<String>()
                            .encode_utf16()
                            .chain([0])
                            .collect();
                        SetWindowTextW(hwnd, title.as_ptr());
                    }
                }
            }
            WM_MOUSEMOVE => {
                if !APP.with_borrow_mut(|a| {
                    if let Some((u, v)) = a.drag {
                        if let Some((sx, sy)) = a.start {
                            if (x - sx).hypot(y - sy) < 4. {
                                return false;
                            }
                            a.start = None;
                        }
                        a.view.pan(x - u, y - v);
                        a.drag = Some((x, y));
                        true
                    } else {
                        false
                    }
                }) {
                    return 0;
                }
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT {
                    x: x as i32,
                    y: y as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                APP.with_borrow_mut(|a| {
                    let d = ((wp >> 16) as i16 as f64 / 480.).clamp(-1., 1.);
                    a.view.zoom_at(
                        (a.view.zoom() + d).clamp(1., 19.) - a.view.zoom(),
                        pt.x as f64 - w as f64 / 2.,
                        pt.y as f64 - h as f64 / 2.,
                    )
                })
            }
            // Bit 30 marks auto-repeat. These shortcuts are one action per press.
            WM_KEYDOWN if lp & (1 << 30) != 0 && matches!(wp, 9 | 32 | 49..=51 | 82) => return 0,
            WM_KEYDOWN if wp == 32 => {
                APP.with_borrow_mut(|a| a.view = a.scene.as_ref().unwrap().home)
            }
            WM_KEYDOWN if (49..=51).contains(&wp) => APP.with_borrow_mut(|a| {
                let layers = &mut a.scene.as_mut().unwrap().layers;
                let list = layers.list();
                let item = &list[wp - 49];
                if let Some(name) = item["name"].as_str() {
                    let _ = layers.visible(name, item["visible"] != true);
                }
            }),
            WM_TIMER if wp == 1 => {}
            WM_KEYDOWN if wp == 82 || wp == 9 => APP.with_borrow_mut(|a| {
                if let Some(r) = a.scene.as_mut().and_then(|s| s.raster.as_mut()) {
                    r.switch(wp == 9);
                }
            }),
            WM_DESTROY => {
                KillTimer(hwnd, 1);
                APP.with_borrow_mut(|a| a.scene = None);
                PostQuitMessage(0);
                return 0;
            }
            WM_SIZE if w > 0 && h > 0 => APP.with_borrow_mut(|a| {
                // Update the reset target without moving a manually navigated map.
                if let Some(scene) = a.scene.as_mut()
                    && scene.local
                    && let Ok(home) = scene.layers.fit("file", w as u32, h as u32)
                {
                    if a.view.pixel() == scene.home.pixel() && a.view.zoom() == scene.home.zoom() {
                        a.view = home;
                    }
                    scene.home = home;
                }
            }),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        InvalidateRect(hwnd, null_mut(), 0);
        0
    }
}
fn create_window(scene: Scene, visibility: WINDOW_STYLE) -> HWND {
    let label = scene.maps_label();
    APP.with_borrow_mut(|a| {
        a.view = scene.home;
        a.scene = Some(scene)
    });
    // SAFETY: Class strings are static, and the message loop owns the UI thread.
    unsafe {
        let instance = GetModuleHandleW(null_mut());
        let name = w!("EonLociMap");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: name,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        assert_ne!(RegisterClassW(&class), 0);
        let h = CreateWindowExW(
            0,
            name,
            w!(
                "EonLociMap  /  Click to inspect · 1–3 layers   ·   Drag to pan   ·   Wheel to zoom   ·   Space to reset"
            ),
            WS_OVERLAPPEDWINDOW | visibility,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1040,
            700,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        assert!(!h.is_null());
        if let Some(meta) = label {
            let title: Vec<u16> = format!("EonLociMap | {meta}")
                .encode_utf16()
                .chain([0])
                .collect();
            SetWindowTextW(h, title.as_ptr());
        }
        h
    }
}
pub fn run(scene: Scene) {
    let _window = create_window(scene, WS_VISIBLE);
    // SAFETY: dispatch messages only on the owning thread until WM_QUIT.
    unsafe {
        let mut m = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

#[test]
fn native_window_input() {
    let scene = Scene {
        layers: demo(),
        home: View::default(),
        local: false,
        raster: None,
    };
    let h = create_window(scene, 0);
    let coords = |x: i32, y: i32| ((y as u16 as isize) << 16) | x as u16 as isize;
    // SAFETY: the hidden window is owned by this thread and only receives
    // synchronous messages. GetWindowTextW writes to a live stack buffer.
    unsafe {
        let mut rect: RECT = zeroed();
        assert_ne!(GetClientRect(h, &mut rect), 0);
        let (x, y) = (rect.right / 2 - 35, rect.bottom / 2 + 66);
        let pt = coords(x, y);
        let click = || {
            SendMessageW(h, WM_LBUTTONDOWN, 1, pt);
            SendMessageW(h, WM_LBUTTONUP, 0, pt);
            let mut title = [0u16; 256];
            let n = GetWindowTextW(h, title.as_mut_ptr(), 256);
            String::from_utf16_lossy(&title[..n as usize])
        };
        assert!(click().contains("观景桥"));
        SendMessageW(h, WM_KEYDOWN, 51, 0);
        assert!(click().contains("LineString"));
        // Holding a toggle must not alternate visibility on keyboard repeat.
        SendMessageW(h, WM_KEYDOWN, 51, 1 << 30);
        assert!(click().contains("LineString"), "repeated toggle");
        SendMessageW(h, WM_KEYDOWN, 49, 0);
        SendMessageW(h, WM_KEYDOWN, 50, 0);
        assert_eq!(click(), "EonLociMap");
        SendMessageW(h, WM_KEYDOWN, 49, 0);
        SendMessageW(h, WM_KEYDOWN, 50, 0);
        SendMessageW(h, WM_KEYDOWN, 51, 0);
        let initial = APP.with_borrow(|a| a.view.pixel());
        SendMessageW(h, WM_LBUTTONDOWN, 1, pt);
        SendMessageW(h, WM_MOUSEMOVE, 1, coords(x + 2, y));
        assert_eq!(initial, APP.with_borrow(|a| a.view.pixel()));
        SendMessageW(h, WM_MOUSEMOVE, 1, coords(x + 40, y));
        SendMessageW(h, WM_LBUTTONUP, 0, coords(x + 40, y));
        assert_ne!(initial, APP.with_borrow(|a| a.view.pixel()));
        let mut point = POINT { x, y };
        assert_ne!(ClientToScreen(h, &mut point), 0);
        SendMessageW(h, WM_MOUSEWHEEL, 120 << 16, coords(point.x, point.y));
        assert!(APP.with_borrow(|a| a.view.zoom()) > 12.);
        SendMessageW(h, WM_KEYDOWN, 32, 0);
        assert_eq!(initial, APP.with_borrow(|a| a.view.pixel()));
        assert!(click().contains("观景桥"));
        for msg in [WM_CANCELMODE, WM_KILLFOCUS] {
            SendMessageW(h, WM_LBUTTONDOWN, 1, pt);
            SendMessageW(h, msg, 0, 0);
            SendMessageW(h, WM_MOUSEMOVE, 1, coords(x + 64, y));
            assert_eq!(APP.with_borrow(|a| a.view.pixel()), initial);
            assert!(APP.with_borrow(|a| a.start.is_none() && a.drag.is_none()));
            assert_ne!(GetCapture(), h);
        }
        // Switch to a local layer and exercise the same resize, reset and title path.
        let mut layers = Layers::default();
        layers
            .load(
                "file",
                include_str!("../../../fixtures/dateline.geojson"),
                &Default::default(),
            )
            .unwrap();
        let home = layers.fit("file", 960, 600).unwrap();
        APP.with_borrow_mut(|a| {
            a.view = home;
            a.scene = Some(Scene {
                layers,
                home,
                local: true,
                raster: None,
            });
        });
        SendMessageW(h, WM_SIZE, 0, 0);
        let v = APP.with_borrow(|a| a.view);
        let expected = APP.with_borrow(|a| {
            a.scene
                .as_ref()
                .unwrap()
                .layers
                .fit("file", rect.right as u32, rect.bottom as u32)
                .unwrap()
        });
        assert_eq!(v.zoom(), expected.zoom());
        let (dx, dy) = v.project(177., 2.);
        let pt = coords(
            rect.right / 2 + dx.round() as i32,
            rect.bottom / 2 + dy.round() as i32,
        );
        SendMessageW(h, WM_LBUTTONDOWN, 1, pt);
        SendMessageW(h, WM_LBUTTONUP, 0, pt);
        let mut title = [0u16; 256];
        let n = GetWindowTextW(h, title.as_mut_ptr(), 256);
        assert!(String::from_utf16_lossy(&title[..n as usize]).contains("90071992547409931234"));
        APP.with_borrow_mut(|a| a.view.pan(42., 0.));
        SendMessageW(h, WM_SIZE, 0, 0);
        assert_ne!(APP.with_borrow(|a| a.view.pixel()), v.pixel());
        SendMessageW(h, WM_KEYDOWN, 32, 0);
        assert_eq!(APP.with_borrow(|a| a.view.pixel()), v.pixel());
        let mut layers = Layers::default();
        layers
            .add_maps(
                "file",
                include_str!("../../../fixtures/maps.geojson"),
                4326,
                &Default::default(),
            )
            .unwrap();
        let home = View::new(110.02, 30.04, 15.);
        APP.with_borrow_mut(|a| {
            a.view = home;
            a.scene = Some(Scene {
                layers,
                home,
                local: true,
                raster: None,
            });
        });
        let pt = coords(rect.right / 2, rect.bottom / 2);
        SendMessageW(h, WM_LBUTTONDOWN, 1, pt);
        SendMessageW(h, WM_LBUTTONUP, 0, pt);
        let n = GetWindowTextW(h, title.as_mut_ptr(), 256);
        let caption = String::from_utf16_lossy(&title[..n as usize]);
        assert!(
            caption.contains("truncated=true")
                && caption.contains("sample-01")
                && caption.contains("90071992547409931234")
        );
        assert!(!caption.contains("rain_mm"));
        // R and Tab invalidate the XYZ cache once per press, including
        // when the previous frame still has pending local files.
        let mut raster = Raster::new(
            vec![
                "missing-a/{z}/{x}/{y}.png".into(),
                "missing-b/{z}/{x}/{y}.png".into(),
            ],
            Limits::default(),
        )
        .unwrap();
        let home = View::new(0., 0., 1.);
        let mut target = Pixmap::new(96, 96).unwrap();
        raster.paint(&mut target, home);
        APP.with_borrow_mut(|a| {
            a.view = home;
            a.scene = Some(Scene {
                home,
                local: false,
                layers: Layers::default(),
                raster: Some(raster),
            });
        });
        let started = || {
            APP.with_borrow(|a| {
                a.scene
                    .as_ref()
                    .unwrap()
                    .raster
                    .as_ref()
                    .unwrap()
                    .stats()
                    .started
            })
        };
        for key in [82, 9] {
            assert_eq!(started(), 4);
            SendMessageW(h, WM_KEYDOWN, key, 1 << 30);
            assert_eq!(started(), 4);
            SendMessageW(h, WM_KEYDOWN, key, 0);
            assert_eq!(started(), 0);
            APP.with_borrow_mut(|a| {
                a.scene
                    .as_mut()
                    .unwrap()
                    .raster
                    .as_mut()
                    .unwrap()
                    .paint(&mut target, home)
            });
        }
        assert_ne!(DestroyWindow(h), 0);
    }
}
