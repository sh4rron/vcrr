//! Windows system tray icon and native notifications (`Shell_NotifyIconW`).
//!
//! Keeps one small hidden Win32 window on a sleeping message-loop thread so closing the launcher
//! can tuck it into the notification area instead of quitting, and community replies or @mentions
//! can pop a native Windows notification that opens the launcher directly to that room.

#[cfg(windows)]
mod win {
    use std::sync::{Arc, Mutex, OnceLock, mpsc};

    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::UI::Shell::{
        ExtractIconExW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_LARGE_ICON,
        NIIF_RESPECT_QUIET_TIME, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK,
        NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDI_APPLICATION,
        LoadIconW, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
        RegisterWindowMessageW, SetForegroundWindow, SetMenuDefaultItem, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WINDOW_EX_STYLE, WM_APP,
        WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL,
        WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPED,
    };
    use windows::core::{PCWSTR, w};

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_NOTIFY_SEND: u32 = WM_APP + 2;
    const ID_TRAY: u32 = 1;
    const CMD_OPEN: usize = 1001;
    const CMD_QUIT: usize = 1002;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut core::ffi::c_void;
    }

    struct Pending {
        title: String,
        body: String,
        room: Option<String>,
    }

    struct State {
        on_open: Box<dyn Fn(Option<String>) + Send + Sync>,
        on_quit: Box<dyn Fn() + Send + Sync>,
        small_icon: isize,
        large_icon: isize,
        owns_icons: bool,
        taskbar_created: u32,
        pending: Mutex<Option<Pending>>,
        last_room: Mutex<Option<String>>,
    }

    static STATE: OnceLock<Arc<State>> = OnceLock::new();

    pub struct Tray {
        hwnd: isize,
    }

    impl Tray {
        pub fn start(
            on_open: impl Fn(Option<String>) + Send + Sync + 'static,
            on_quit: impl Fn() + Send + Sync + 'static,
        ) -> Option<Self> {
            let (tx, rx) = mpsc::sync_channel::<Option<isize>>(1);
            let builder = std::thread::Builder::new().name("tray".into());
            builder
                .spawn(move || {
                    let (small, large, owns) = load_exe_icons();
                    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
                    let state = Arc::new(State {
                        on_open: Box::new(on_open),
                        on_quit: Box::new(on_quit),
                        small_icon: small.0 as isize,
                        large_icon: large.0 as isize,
                        owns_icons: owns,
                        taskbar_created,
                        pending: Mutex::new(None),
                        last_room: Mutex::new(None),
                    });
                    if STATE.set(state).is_err() {
                        let _ = tx.send(None);
                        return;
                    }
                    let hinst = HINSTANCE(unsafe { GetModuleHandleW(std::ptr::null()) });
                    let cls = w!("VCRR_Tray_Window");
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(wnd_proc),
                        hInstance: hinst,
                        lpszClassName: cls,
                        ..Default::default()
                    };
                    unsafe {
                        let _ = RegisterClassW(&wc);
                    }
                    let hwnd = unsafe {
                        CreateWindowExW(
                            WINDOW_EX_STYLE(0),
                            cls,
                            w!("VCRR"),
                            WS_OVERLAPPED,
                            0,
                            0,
                            0,
                            0,
                            None,
                            None,
                            Some(hinst),
                            None,
                        )
                    };
                    let Ok(hwnd) = hwnd else {
                        let _ = tx.send(None);
                        return;
                    };
                    add_icon(hwnd);
                    let _ = tx.send(Some(hwnd.0 as isize));

                    let mut msg = MSG::default();
                    unsafe {
                        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }
                })
                .ok()?;
            let hwnd = rx.recv().ok()??;
            Some(Self { hwnd })
        }

        pub fn notify(&self, title: &str, body: &str, room: Option<String>) {
            let Some(state) = STATE.get() else { return };
            *state.pending.lock().unwrap() = Some(Pending {
                title: title.to_string(),
                body: body.to_string(),
                room,
            });
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd as *mut core::ffi::c_void)),
                    WM_NOTIFY_SEND,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }

        pub fn remove(&self) {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd as *mut core::ffi::c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    fn load_exe_icons() -> (HICON, HICON, bool) {
        if let Ok(exe) = std::env::current_exe() {
            let mut wide: Vec<u16> = exe.to_string_lossy().encode_utf16().collect();
            wide.push(0);
            let mut large = HICON::default();
            let mut small = HICON::default();
            let count = unsafe {
                ExtractIconExW(PCWSTR(wide.as_ptr()), 0, Some(&mut large), Some(&mut small), 1)
            };
            if count > 0 && !small.is_invalid() {
                if large.is_invalid() {
                    large = small;
                }
                return (small, large, true);
            }
            unsafe {
                if !large.is_invalid() {
                    let _ = DestroyIcon(large);
                }
                if !small.is_invalid() {
                    let _ = DestroyIcon(small);
                }
            }
        }
        let fallback = unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() };
        (fallback, fallback, false)
    }

    fn base_nid(hwnd: HWND, state: &State) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ID_TRAY,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: HICON(state.small_icon as *mut core::ffi::c_void),
            ..Default::default()
        };
        super::write_utf16_fixed(&mut nid.szTip, "VCRR");
        nid
    }

    fn add_icon(hwnd: HWND) {
        let Some(state) = STATE.get() else { return };
        let nid = base_nid(hwnd, state);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
    }

    fn remove_icon(hwnd: HWND) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ID_TRAY,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }

    fn show_balloon(hwnd: HWND, state: &State, p: Pending) {
        *state.last_room.lock().unwrap() = p.room;
        let mut nid = base_nid(hwnd, state);
        nid.uFlags |= NIF_INFO;
        super::write_utf16_fixed(&mut nid.szInfoTitle, &p.title);
        super::write_utf16_fixed(&mut nid.szInfo, &p.body);
        if state.owns_icons && state.large_icon != 0 {
            nid.hBalloonIcon = HICON(state.large_icon as *mut core::ffi::c_void);
            nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
        } else {
            nid.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
        }
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn show_menu(hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, w!("Open VCRR"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit"));
            let _ = SetMenuDefaultItem(menu, CMD_OPEN as u32, 0);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                None,
                hwnd,
                None,
            );
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if let Some(state) = STATE.get() {
            if state.taskbar_created != 0 && msg == state.taskbar_created {
                add_icon(hwnd);
                return LRESULT(0);
            }
            match msg {
                WM_TRAY => {
                    let ev = (lparam.0 & 0xFFFF) as u32;
                    match ev {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => (state.on_open)(None),
                        WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                        NIN_BALLOONUSERCLICK => {
                            let room = state.last_room.lock().unwrap().clone();
                            (state.on_open)(room);
                        }
                        _ => {}
                    }
                    return LRESULT(0);
                }
                WM_NOTIFY_SEND => {
                    if let Some(p) = state.pending.lock().unwrap().take() {
                        show_balloon(hwnd, state, p);
                    }
                    return LRESULT(0);
                }
                WM_COMMAND => {
                    let cmd = wparam.0 & 0xFFFF;
                    if cmd == CMD_OPEN {
                        (state.on_open)(None);
                    } else if cmd == CMD_QUIT {
                        remove_icon(hwnd);
                        (state.on_quit)();
                    }
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    remove_icon(hwnd);
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                }
                WM_DESTROY => {
                    remove_icon(hwnd);
                    if state.owns_icons {
                        unsafe {
                            let s = HICON(state.small_icon as *mut core::ffi::c_void);
                            let l = HICON(state.large_icon as *mut core::ffi::c_void);
                            if !s.is_invalid() {
                                let _ = DestroyIcon(s);
                            }
                            if !l.is_invalid() && state.large_icon != state.small_icon {
                                let _ = DestroyIcon(l);
                            }
                        }
                    }
                    unsafe {
                        PostQuitMessage(0);
                    }
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(not(windows))]
mod win {
    pub struct Tray;
    impl Tray {
        pub fn start(
            _on_open: impl Fn(Option<String>) + Send + Sync + 'static,
            _on_quit: impl Fn() + Send + Sync + 'static,
        ) -> Option<Self> {
            None
        }
        pub fn notify(&self, _title: &str, _body: &str, _room: Option<String>) {}
        pub fn remove(&self) {}
    }
}

pub use win::Tray;

/// Copies `s` into a fixed-size UTF-16 buffer with a trailing NUL, never splitting a surrogate pair.
pub(crate) fn write_utf16_fixed<const N: usize>(dst: &mut [u16; N], s: &str) {
    dst.fill(0);
    if N == 0 {
        return;
    }
    let limit = N - 1;
    let mut len = 0;
    for ch in s.chars() {
        let mut buf = [0u16; 2];
        let enc = ch.encode_utf16(&mut buf);
        if len + enc.len() > limit {
            break;
        }
        dst[len..len + enc.len()].copy_from_slice(enc);
        len += enc.len();
    }
    dst[len] = 0;
}

#[cfg(test)]
mod tests {
    use super::write_utf16_fixed;

    #[test]
    fn utf16_fixed_truncates_cleanly_without_splitting_surrogates() {
        let mut buf = [0u16; 6];
        write_utf16_fixed(&mut buf, "VCRR");
        assert_eq!(String::from_utf16_lossy(&buf[..4]), "VCRR");
        assert_eq!(buf[4], 0);

        // Surrogate pair ("🔥" = 2 UTF-16 code units) must not be cut in half when 1 slot remains.
        let mut small = [0u16; 5]; // max 4 code units + NUL
        write_utf16_fixed(&mut small, "abc🔥z");
        let nul = small.iter().position(|&c| c == 0).unwrap();
        assert_eq!(String::from_utf16(&small[..nul]).unwrap(), "abc");
    }
}
