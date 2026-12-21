//! Non-intrusive Windows corner notification popup for track changes.
//!
//! Never steals focus (`WS_EX_NOACTIVATE`) or blocks pointer clicks
//! (`WS_EX_TRANSPARENT`), reuses a single hidden `HWND`, and stays dormant with
//! zero background work when disabled.

/// Pure state tracker that decides whether a playback snapshot should emit a
/// notification, avoiding startup spam and duplicate alerts on seek/resume.
#[derive(Default)]
pub struct NotifyGate {
    primed: bool,
    last_uri: Option<String>,
}

impl NotifyGate {
    pub fn check(&mut self, enabled: bool, now_uri: Option<&str>, playing: bool) -> bool {
        let Some(uri) = now_uri.filter(|u| !u.is_empty()) else {
            self.primed = true;
            return false;
        };
        if !self.primed {
            self.primed = true;
            self.last_uri = Some(uri.to_string());
            return false;
        }
        if !enabled || !playing {
            return false;
        }
        if self.last_uri.as_deref() == Some(uri) {
            return false;
        }
        self.last_uri = Some(uri.to_string());
        true
    }
}

pub struct Notifier {
    enabled: bool,
    #[cfg(windows)]
    worker: Option<win::NotifyWorker>,
}

impl Notifier {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            #[cfg(windows)]
            worker: None,
        }
    }

    pub fn new(live: bool) -> Self {
        Self {
            enabled: live,
            #[cfg(windows)]
            worker: None,
        }
    }

    pub fn notify(
        &mut self,
        title: &str,
        subtitle: &str,
        cover: Option<std::path::PathBuf>,
        dark: bool,
    ) {
        if !self.enabled {
            return;
        }
        #[cfg(windows)]
        {
            let worker = self.worker.get_or_insert_with(win::NotifyWorker::spawn);
            worker.show(win::ToastPayload {
                title: title.to_string(),
                subtitle: subtitle.to_string(),
                cover,
                dark,
            });
        }
        #[cfg(not(windows))]
        let _ = (title, subtitle, cover, dark);
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateRoundRectRgn,
        CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FillRect,
        InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject, SetBkMode, SetDIBitsToDevice, SetTextColor,
        SetWindowRgn, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, GWLP_USERDATA, KillTimer, MSG, PostMessageW, PostQuitMessage,
        RegisterClassW, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, WM_APP, WM_DESTROY,
        WM_ERASEBKGND, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, HWND_TOPMOST, SWP_NOACTIVATE,
    };

    // At 100%; `scaled` takes them to the display's scale.
    const WIDTH: i32 = 340;
    const HEIGHT: i32 = 72;
    const MARGIN: i32 = 16;
    const COVER: i32 = 52;
    const PAD: i32 = 10;
    const WM_SHOW_TOAST: u32 = WM_APP + 10;
    const WM_STOP: u32 = WM_APP + 11;
    const TIMER_HIDE: usize = 1;
    const DISPLAY_MS: u32 = 3800;

    #[derive(Clone, Default)]
    pub struct ToastPayload {
        pub title: String,
        pub subtitle: String,
        /// The cover's file, once downloaded.
        pub cover: Option<std::path::PathBuf>,
        pub dark: bool,
    }

    pub struct NotifyWorker {
        payload: Arc<Mutex<ToastPayload>>,
        hwnd: Arc<AtomicIsize>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl NotifyWorker {
        pub fn spawn() -> Self {
            let payload = Arc::new(Mutex::new(ToastPayload::default()));
            let hwnd = Arc::new(AtomicIsize::new(0));
            let p_clone = Arc::clone(&payload);
            let h_clone = Arc::clone(&hwnd);
            let thread = std::thread::Builder::new()
                .name("spotilite-notify".into())
                .spawn(move || run_loop(p_clone, h_clone))
                .ok();
            Self {
                payload,
                hwnd,
                thread,
            }
        }

        pub fn show(&self, payload: ToastPayload) {
            *self.payload.lock().unwrap_or_else(|p| p.into_inner()) = payload;
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    PostMessageW(raw as HWND, WM_SHOW_TOAST, 0, 0);
                }
            }
        }
    }

    impl Drop for NotifyWorker {
        fn drop(&mut self) {
            let raw = self.hwnd.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    PostMessageW(raw as HWND, WM_STOP, 0, 0);
                }
            }
            // Without its window yet the thread cannot be told to stop, and
            // the process ending ends it.
            if raw != 0
                && let Some(handle) = self.thread.take()
            {
                let _ = handle.join();
            }
        }
    }

    /// `length` at the primary display's scale, where the popup is shown.
    fn scaled(length: i32) -> i32 {
        length * unsafe { GetDpiForSystem() } as i32 / 96
    }

    /// The cover at `side` pixels as the BGRX rows GDI draws.
    fn cover_pixels(path: &std::path::Path, side: i32) -> Option<Vec<u8>> {
        let image = image::load_from_memory(&std::fs::read(path).ok()?).ok()?;
        let side = side as u32;
        let mut pixels = image
            .resize_to_fill(side, side, image::imageops::FilterType::Triangle)
            .to_rgba8()
            .into_raw();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        Some(pixels)
    }

    const fn colorref(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Mutex<ToastPayload>;
        match msg {
            WM_SHOW_TOAST => {
                let mut area = RECT::default();
                let x;
                let y;
                if unsafe {
                    SystemParametersInfoW(
                        SPI_GETWORKAREA,
                        0,
                        &mut area as *mut RECT as *mut c_void,
                        0,
                    )
                } != 0
                {
                    x = area.right - scaled(WIDTH + MARGIN);
                    y = area.bottom - scaled(HEIGHT + MARGIN);
                } else {
                    x = 32;
                    y = 32;
                }
                unsafe {
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        x,
                        y,
                        scaled(WIDTH),
                        scaled(HEIGHT),
                        SWP_NOACTIVATE,
                    );
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                    KillTimer(hwnd, TIMER_HIDE);
                    SetTimer(hwnd, TIMER_HIDE, DISPLAY_MS, None);
                }
                0
            }
            WM_TIMER if wparam == TIMER_HIDE => {
                unsafe {
                    KillTimer(hwnd, TIMER_HIDE);
                    ShowWindow(hwnd, SW_HIDE);
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                let payload = if !ptr.is_null() {
                    unsafe { &*ptr }
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .clone()
                } else {
                    ToastPayload::default()
                };
                // Spotify's own raised surface and text greys.
                let (bg, fg, sub) = if payload.dark {
                    (
                        colorref(40, 40, 40),
                        colorref(255, 255, 255),
                        colorref(179, 179, 179),
                    )
                } else {
                    (
                        colorref(255, 255, 255),
                        colorref(18, 18, 18),
                        colorref(95, 95, 95),
                    )
                };
                let full = RECT {
                    left: 0,
                    top: 0,
                    right: scaled(WIDTH),
                    bottom: scaled(HEIGHT),
                };
                let side = scaled(COVER);
                let cover = payload
                    .cover
                    .as_deref()
                    .and_then(|path| cover_pixels(path, side));
                let text_left = if cover.is_some() {
                    scaled(PAD + COVER + 12)
                } else {
                    scaled(16)
                };
                unsafe {
                    let brush = CreateSolidBrush(bg);
                    FillRect(hdc, &full, brush);
                    DeleteObject(brush as _);

                    if let Some(pixels) = &cover {
                        let info = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER {
                                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                                biWidth: side,
                                // Rows from the top down.
                                biHeight: -side,
                                biPlanes: 1,
                                biBitCount: 32,
                                biCompression: BI_RGB,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                        SetDIBitsToDevice(
                            hdc,
                            scaled(PAD),
                            scaled(PAD),
                            side as u32,
                            side as u32,
                            0,
                            0,
                            0,
                            side as u32,
                            pixels.as_ptr().cast(),
                            &info,
                            DIB_RGB_COLORS,
                        );
                    }

                    SetBkMode(hdc, TRANSPARENT as i32);

                    let font_face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
                    let title_font = CreateFontW(
                        -scaled(14),
                        0,
                        0,
                        0,
                        600,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        OUT_DEFAULT_PRECIS as u32,
                        CLIP_DEFAULT_PRECIS as u32,
                        CLEARTYPE_QUALITY as u32,
                        (DEFAULT_PITCH | FF_DONTCARE) as u32,
                        font_face.as_ptr(),
                    );
                    let sub_font = CreateFontW(
                        -scaled(12),
                        0,
                        0,
                        0,
                        400,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        OUT_DEFAULT_PRECIS as u32,
                        CLIP_DEFAULT_PRECIS as u32,
                        CLEARTYPE_QUALITY as u32,
                        (DEFAULT_PITCH | FF_DONTCARE) as u32,
                        font_face.as_ptr(),
                    );

                    let old_font = SelectObject(hdc, title_font as _);
                    SetTextColor(hdc, fg);
                    let mut title_w: Vec<u16> = payload.title.encode_utf16().collect();
                    let mut title_rect = RECT {
                        left: text_left,
                        top: scaled(14),
                        right: scaled(WIDTH - 14),
                        bottom: scaled(36),
                    };
                    DrawTextW(
                        hdc,
                        title_w.as_mut_ptr(),
                        title_w.len() as i32,
                        &mut title_rect,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );

                    SelectObject(hdc, sub_font as _);
                    SetTextColor(hdc, sub);
                    let mut sub_w: Vec<u16> = payload.subtitle.encode_utf16().collect();
                    let mut sub_rect = RECT {
                        left: text_left,
                        top: scaled(36),
                        right: scaled(WIDTH - 14),
                        bottom: scaled(56),
                    };
                    DrawTextW(
                        hdc,
                        sub_w.as_mut_ptr(),
                        sub_w.len() as i32,
                        &mut sub_rect,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );

                    SelectObject(hdc, old_font);
                    DeleteObject(title_font as _);
                    DeleteObject(sub_font as _);
                    EndPaint(hwnd, &ps);
                }
                0
            }
            WM_STOP => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn run_loop(payload: Arc<Mutex<ToastPayload>>, hwnd_out: Arc<AtomicIsize>) {
        let class_name: Vec<u16> = "SpotiliteTrackToast\0".encode_utf16().collect();
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        unsafe { RegisterClassW(&wc) };
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                WIDTH,
                HEIGHT,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null::<c_void>(),
            )
        };
        if hwnd.is_null() {
            return;
        }
        let payload_ptr = Arc::into_raw(payload);
        unsafe {
            let rgn = CreateRoundRectRgn(
                0,
                0,
                scaled(WIDTH) + 1,
                scaled(HEIGHT) + 1,
                scaled(16),
                scaled(16),
            );
            SetWindowRgn(hwnd, rgn, 0);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, payload_ptr as isize);
        }
        hwnd_out.store(hwnd as isize, Ordering::Release);
        // The first song was handed over before there was a window to tell.
        unsafe { PostMessageW(hwnd, WM_SHOW_TOAST, 0, 0) };

        let mut msg = MSG::default();
        while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        hwnd_out.store(0, Ordering::Release);
        unsafe {
            drop(Arc::from_raw(payload_ptr));
        }
    }

    /// Shows the popup for real, for a look at it: `cargo test -- --ignored popup`.
    #[test]
    #[ignore = "shows a window on the desktop"]
    fn popup() {
        let worker = NotifyWorker::spawn();
        worker.show(ToastPayload {
            title: "Rosewood".into(),
            subtitle: "Bonobo · Fragments".into(),
            cover: std::env::var_os("POPUP_COVER").map(Into::into),
            dark: true,
        });
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
}

#[cfg(test)]
mod tests {
    use super::NotifyGate;

    #[test]
    fn notify_gate_skips_startup_and_duplicate_tracks() {
        let mut gate = NotifyGate::default();
        // Initial track on resume/startup never triggers an alert.
        assert!(!gate.check(true, Some("spotify:track:1"), true));
        // Seeking/pausing/resuming same track never re-triggers.
        assert!(!gate.check(true, Some("spotify:track:1"), false));
        assert!(!gate.check(true, Some("spotify:track:1"), true));
        // Advancing to a new track while playing triggers once.
        assert!(gate.check(true, Some("spotify:track:2"), true));
        assert!(!gate.check(true, Some("spotify:track:2"), true));
        // Disabled suppresses alerts.
        assert!(!gate.check(false, Some("spotify:track:3"), true));
    }
}
