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
                    let mut p = APP.with_borrow(|a| {
                        a.scene.as_ref().unwrap().render(a.view, w as u32, h as u32)
                    });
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
            WM_CAPTURECHANGED | WM_LBUTTONUP => {
                APP.with_borrow_mut(|a| a.drag = None);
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
                        let label = if hit.is_null() {
                            String::from("EonLociMap")
                        } else {
                            format!(
                                "EonLociMap | {} #{} | {}",
                                hit["type"], hit["index"], hit["properties"]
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
                        (pt.x - w / 2) as f64,
                        (pt.y - h / 2) as f64,
                    )
                })
            }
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
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            WM_SIZE => {}
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        InvalidateRect(hwnd, null_mut(), 0);
        0
    }
}
pub fn run(scene: Scene) {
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
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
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
        let mut m = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
