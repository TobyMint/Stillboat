//! Win32 bridge. No keyboard hook, no screen capture and no background service.
//! The subclass only processes messages addressed to our own top-level window.
use crate::attention::{Foreground, Target};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT},
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64, Threading::*},
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

pub const TITLE: &str = "归舟 · Stillboat";
const TRAY_MSG: u32 = WM_APP + 511;
const RAISE_MSG: u32 = WM_APP + 512;
const HOTKEY_ID: i32 = 0x4bb;
const SUBCLASS: usize = 0x4bc;
pub const FLOAT_W: i32 = 354;
pub const FLOAT_H: i32 = 90;
pub const ALERT_H: i32 = 136;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Handle(isize);
impl Handle {
    pub fn from(window: &Window) -> Self {
        match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(w)) => Self(w.hwnd.get()),
            _ => Self(0),
        }
    }
    fn raw(self) -> HWND {
        self.0 as HWND
    }
    pub fn exists(self) -> bool {
        self.0 != 0 && unsafe { IsWindow(self.raw()) != 0 }
    }
    pub fn minimized(self) -> bool {
        unsafe { IsIconic(self.raw()) != 0 }
    }
    pub fn visible(self) -> bool {
        unsafe { IsWindowVisible(self.raw()) != 0 && !self.minimized() }
    }
    pub fn foreground(self) -> bool {
        unsafe { GetForegroundWindow() == self.raw() }
    }
    pub fn hide(self) {
        if self.exists() {
            unsafe {
                ShowWindow(self.raw(), SW_HIDE);
            }
        }
    }
    pub fn minimize(self) {
        if self.exists() {
            unsafe {
                ShowWindow(self.raw(), SW_MINIMIZE);
            }
        }
    }
    pub fn zoom(self) {
        if self.exists() {
            unsafe {
                ShowWindowAsync(
                    self.raw(),
                    if IsZoomed(self.raw()) != 0 {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
        }
    }
    pub fn show(self) {
        if self.exists() {
            unsafe {
                if self.minimized() {
                    ShowWindow(self.raw(), SW_RESTORE);
                } else if !self.visible() {
                    ShowWindow(self.raw(), SW_SHOW);
                }
                SetForegroundWindow(self.raw());
            }
        }
    }
    pub fn popup(self, main: Self, alert: bool, place: bool) {
        if !self.exists() {
            return;
        }
        // Size in device pixels on the monitor the user chose. Only the first
        // appearance picks a corner. After a drag, keep the chosen position.
        unsafe {
            let reference = if place { main.raw() } else { self.raw() };
            let monitor = MonitorFromWindow(reference, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            let scale = GetDpiForWindow(reference).max(96) as f32 / 96.;
            let dp = |v: i32| (v as f32 * scale).round() as i32;
            let width = dp(FLOAT_W);
            let height = dp(if alert { ALERT_H } else { FLOAT_H });
            let area = info.rcWork;
            let mut r = RECT::default();
            GetWindowRect(self.raw(), &mut r);
            let x = if place {
                area.right - width - dp(24)
            } else {
                r.left
            };
            let y = if place { area.top + dp(28) } else { r.top };
            let x = x.max(area.left).min((area.right - width).max(area.left));
            let y = y.max(area.top).min((area.bottom - height).max(area.top));
            // Exercise real WM_SIZE / WM_SHOWWINDOW with a test surface entirely
            // outside the virtual desktop. No top-level test UI is shown to users.
            #[cfg(all(test, feature = "native-popup-tests"))]
            let x = x.min(GetSystemMetrics(SM_XVIRTUALSCREEN) - width - dp(256));
            SetWindowPos(
                self.raw(),
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    #[cfg(all(test, feature = "native-popup-tests"))]
    pub fn size_hidden(self, width: f32, height: f32) {
        assert!(self.exists() && !self.visible());
        unsafe {
            let mut outside = RECT::default();
            let mut inner = RECT::default();
            assert_ne!(GetWindowRect(self.raw(), &mut outside), 0);
            assert_ne!(GetClientRect(self.raw(), &mut inner), 0);
            let scale = GetDpiForWindow(self.raw()).max(96) as f32 / 96.;
            let w = (width * scale).round() as i32 + outside.right - outside.left - inner.right;
            let h = (height * scale).round() as i32 + outside.bottom - outside.top - inner.bottom;
            assert_ne!(
                SetWindowPos(
                    self.raw(),
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER
                ),
                0
            );
        }
    }
}

pub fn report(error: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(error).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_ICONERROR | MB_OK,
        );
    }
}

pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire() -> anyhow::Result<Option<Self>> {
        let name = wide("Local\\Stillboat.Session.1");
        unsafe {
            let lock = CreateMutexW(null(), 0, name.as_ptr());
            if lock.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(lock);
                let h = FindWindowW(null(), wide(TITLE).as_ptr());
                if !h.is_null() {
                    let mut pid: u32 = 0;
                    GetWindowThreadProcessId(h, &mut pid);
                    if pid != 0 {
                        AllowSetForegroundWindow(pid);
                    }
                    PostMessageW(h, RAISE_MSG, 0, 0);
                }
                return Ok(None);
            }
            Ok(Some(Self(lock)))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn idle_seconds() -> i64 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        let interval = (GetTickCount64() as u32).wrapping_sub(info.dwTime);
        if interval > i32::MAX as u32 {
            return 0;
        }
        (interval / 1_000) as i64
    }
}

pub fn foreground() -> Option<Foreground> {
    // The test runner uses synthetic titles instead of reading personal windows.
    #[cfg(debug_assertions)]
    if let Ok(title) = std::env::var("STILLBOAT_FIXTURE") {
        return (!title.is_empty()).then_some(Foreground {
            target: Target::default(),
            title,
            app: "fixture".into(),
        });
    }
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() || IsWindowVisible(h) == 0 {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut buffer = [0u16; 512];
        let n = GetWindowTextW(h, buffer.as_mut_ptr(), buffer.len() as i32);
        if n <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buffer[..n as usize]);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let mut app = String::new();
        if !handle.is_null() {
            let mut len = buffer.len() as u32;
            if QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len) != 0 {
                let path = String::from_utf16_lossy(&buffer[..len as usize]);
                app = path.rsplit('\\').next().unwrap_or("").to_string();
            }
            CloseHandle(handle);
        }
        Some(Foreground {
            title,
            app,
            target: Target {
                hwnd: h as isize,
                pid,
            },
        })
    }
}

pub fn restore(target: Target) -> bool {
    let h = target.hwnd as HWND;
    unsafe {
        let mut pid = 0;
        if !h.is_null()
            && IsWindow(h) != 0
            && IsWindowVisible(h) != 0
            && GetWindowThreadProcessId(h, &mut pid) != 0
            && pid == target.pid
        {
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, SW_RESTORE);
            }
            return SetForegroundWindow(h) != 0;
        }
    }
    false
}
pub fn chime() {
    let name = wide("SystemNotification");
    unsafe {
        PlaySoundW(
            name.as_ptr(),
            null_mut(),
            SND_ASYNC | SND_ALIAS | SND_NODEFAULT,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Show,
    Stats,
    ToggleStats,
    Toggle,
    TrayReset,
    Leave,
    Quit,
    Menu,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Signal>> = const {RefCell::new(VecDeque::new())};
    static TASKBAR:Cell<u32>=const {Cell::new(0)};
}
fn send(e: Signal) {
    EVENTS.with(|q| {
        if let Ok(mut q) = q.try_borrow_mut()
            && q.len() < 32
        {
            q.push_back(e);
        }
    });
}
pub fn signals() -> VecDeque<Signal> {
    EVENTS.with(|q| q.take())
}
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_INPUT | WM_INPUT_DEVICE_CHANGE | WM_POWERBROADCAST | WM_WTSSESSION_CHANGE => {
            crate::counter::message(msg, w, l);
        }
        WM_HOTKEY if w == HOTKEY_ID as usize => {
            send(Signal::Toggle);
            return 0;
        }
        RAISE_MSG => {
            send(Signal::Show);
            return 0;
        }
        TRAY_MSG if w == 1 => {
            match l as u32 {
                WM_LBUTTONUP => send(Signal::Show),
                WM_RBUTTONUP => send(Signal::Menu),
                _ => {}
            }
            return 0;
        }
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(hwnd, Some(window_proc), SUBCLASS);
        },
        _ if msg != 0 && TASKBAR.with(|v| v.get() == msg) => send(Signal::TrayReset),
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

pub struct Bridge {
    pub main: Handle,
    pub hotkey: bool,
    pub tray: bool,
    hooked: bool,
    inputs: crate::counter::Subscription,
}
impl Bridge {
    pub fn attach(main: Handle, hotkey: bool) -> Self {
        let mut bridge = Self {
            main,
            hotkey: false,
            tray: false,
            hooked: false,
            inputs: Default::default(),
        };
        if !main.exists() {
            return bridge;
        }
        unsafe {
            TASKBAR.with(|t| t.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
            bridge.hooked = SetWindowSubclass(main.raw(), Some(window_proc), SUBCLASS, 0) != 0;
        }
        bridge.install_tray();
        bridge.toggle_key(hotkey);
        bridge
    }
    pub fn set_input(&mut self, prefs: crate::metrics::InputPrefs) -> bool {
        self.inputs.configure(
            if self.hooked {
                self.main.raw()
            } else {
                null_mut()
            },
            prefs,
        )
    }
    fn data(&self, label: &str) -> NOTIFYICONDATAW {
        // Win32 MAKEINTRESOURCEW(1) encodes the icon identifier in the low word.
        let icon = unsafe {
            LoadIconW(
                GetModuleHandleW(null()),
                std::ptr::without_provenance::<u16>(1),
            )
        };
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.main.raw(),
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: icon,
            ..Default::default()
        };
        // The optional Explorer integration test uses a real but hidden icon.
        #[cfg(test)]
        {
            data.uFlags |= NIF_STATE;
            data.dwStateMask = NIS_HIDDEN;
            data.dwState = NIS_HIDDEN;
            if data.hIcon.is_null() {
                data.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
            }
        }
        for (out, unit) in data.szTip.iter_mut().take(127).zip(label.encode_utf16()) {
            *out = unit;
        }
        data
    }
    fn install_tray(&mut self) {
        if !self.hooked {
            self.tray = false;
            return;
        }
        // Explorer may have restarted since the previous successful registration.
        // Verify that the current shell has our icon before hiding the last window.
        let data = self.data("归舟 · 单击展开，右键保存并退出");
        self.tray = unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data) != 0 || Shell_NotifyIconW(NIM_ADD, &data) != 0
        };
    }
    pub fn park(&mut self) {
        self.install_tray();
        if self.tray {
            self.main.hide();
        } else {
            self.main.minimize();
        }
    }
    pub fn recover_tray(&mut self) {
        self.install_tray();
        if !self.tray && self.main.exists() && unsafe { IsWindowVisible(self.main.raw()) == 0 } {
            // Leave a taskbar entry if Explorer could not recreate our icon.
            unsafe {
                ShowWindow(self.main.raw(), SW_SHOWMINNOACTIVE);
            }
        }
    }
    pub fn tip(&self, title: &str) {
        if self.tray {
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &self.data(title));
            }
        }
    }
    pub fn milestone(&self, number: u64) {
        if !self.tray {
            return;
        }
        let mut note = self.data("归舟 · 键鼠统计");
        note.uFlags = NIF_INFO;
        note.dwInfoFlags = NIIF_NONE | NIIF_NOSOUND;
        for (d, c) in note
            .szInfoTitle
            .iter_mut()
            .zip("归舟 · 今日键鼠".encode_utf16())
        {
            *d = c;
        }
        for (d, c) in note.szInfo.iter_mut().zip(
            format!(
                "今天已敲下 {} 次按键。松松手，喝口茶吧。",
                crate::metrics::number(number)
            )
            .encode_utf16(),
        ) {
            *d = c;
        }
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &note);
        }
    }
    pub fn toggle_key(&mut self, on: bool) {
        if self.hotkey == on || !self.hooked {
            return;
        }
        unsafe {
            if on {
                self.hotkey = RegisterHotKey(
                    self.main.raw(),
                    HOTKEY_ID,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    b'G' as u32,
                ) != 0;
            } else {
                UnregisterHotKey(self.main.raw(), HOTKEY_ID);
                self.hotkey = false;
            }
        }
    }
    pub fn menu(&self, running: bool, away: bool, counting: bool) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            let entry = |id: usize, text: &str| {
                AppendMenuW(menu, MF_STRING, id, wide(text).as_ptr());
            };
            entry(1, "展开归舟");
            entry(5, "键鼠统计");
            entry(
                6,
                if counting {
                    "暂停键鼠统计"
                } else {
                    "开启键鼠统计"
                },
            );
            if running {
                entry(2, "切换浮窗");
                entry(3, if away { "回到专注" } else { "暂时离席" });
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            entry(4, "保存并退出");
            SetForegroundWindow(self.main.raw());
            let answer = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                self.main.raw(),
                null(),
            );
            PostMessageW(self.main.raw(), WM_NULL, 0, 0);
            DestroyMenu(menu);
            match answer {
                1 => send(Signal::Show),
                2 => send(Signal::Toggle),
                3 => send(Signal::Leave),
                4 => send(Signal::Quit),
                5 => send(Signal::Stats),
                6 => send(Signal::ToggleStats),
                _ => (),
            }
        }
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.inputs.stop();
        self.toggle_key(false);
        unsafe {
            if self.tray {
                Shell_NotifyIconW(NIM_DELETE, &self.data(""));
            }
            if self.hooked && self.main.exists() {
                RemoveWindowSubclass(self.main.raw(), Some(window_proc), SUBCLASS);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Windows Explorer in an interactive session"]
    fn native_tray_registration_hide_and_recovery() {
        // No GPUI instance, hotkey, input injection or user data. The zero-size
        // tool window belongs to this test thread and can never take focus.
        struct TestWindow(HWND);
        impl Drop for TestWindow {
            fn drop(&mut self) {
                unsafe {
                    DestroyWindow(self.0);
                }
            }
        }
        let window = TestWindow(unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                wide("STATIC").as_ptr(),
                wide("Stillboat tray test").as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        });
        let main = Handle(window.0 as isize);
        assert!(main.exists());
        let mut bridge = Bridge::attach(main, false);
        assert!(bridge.tray);
        assert!(!bridge.hotkey);
        unsafe {
            ShowWindow(window.0, SW_SHOWNA);
        }
        assert!(main.visible());
        bridge.park();
        assert!(!main.visible() && !main.minimized());
        let data = bridge.data("Stillboat integration test");
        assert_ne!(data.dwState & NIS_HIDDEN, 0);
        // Model Explorer discarding the icon while the app is in the tray.
        assert_ne!(unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }, 0);
        bridge.recover_tray();
        assert!(bridge.tray);
        assert_ne!(unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }, 0);
        drop(bridge);
        assert_eq!(unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }, 0);
    }
}
