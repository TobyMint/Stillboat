//! User-controlled, local activity meter. Raw Input is registered once, on
//! our own main HWND. Never suppress normal input. Convert each packet to
//! counters before returning to Windows; nothing queues individual events.
use crate::metrics::{Batch, Counts, InputPrefs, Speed};
use std::{cell::RefCell, collections::VecDeque, mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, POINT, WPARAM},
    System::{RemoteDesktop::*, SystemInformation::GetTickCount64, Threading::*},
    UI::{Input::*, WindowsAndMessaging::*},
};

/// A one-second sliding rate. Coalesce times in 50 ms cells. Neither these
/// transient cells nor held-state bits ever leave the input thread.
#[derive(Default)]
struct Rate {
    cells: VecDeque<(u64, Speed)>,
    total: Speed,
}
impl Rate {
    fn at(&mut self, ms: u64) -> Speed {
        let slot = ms / 50;
        while self
            .cells
            .front()
            .is_some_and(|(t, _)| slot.saturating_sub(*t) >= 20 || *t > slot)
        {
            if let Some((_, v)) = self.cells.pop_front() {
                self.total.keys = self.total.keys.saturating_sub(v.keys);
                self.total.clicks = self.total.clicks.saturating_sub(v.clicks);
            }
        }
        self.total
    }
    fn count(&mut self, ms: u64, key: u32, buttons: u32) -> Speed {
        self.at(ms);
        let slot = ms / 50;
        if self.cells.back().is_none_or(|(t, _)| *t != slot) {
            self.cells.push_back((slot, Speed::default()));
        }
        if let Some((_, c)) = self.cells.back_mut() {
            c.keys = c.keys.saturating_add(key);
            c.clicks = c.clicks.saturating_add(buttons);
        }
        self.total.keys = self.total.keys.saturating_add(key);
        self.total.clicks = self.total.clicks.saturating_add(buttons);
        self.total
    }
}

struct Collector {
    prefs: InputPrefs,
    held: [bool; 512],
    pointer: Option<(i32, i32)>,
    last_tick: u64,
    last_day: Option<chrono::NaiveDate>,
    rate: Rate,
    work_rate: Rate,
    working: bool,
    locked: bool,
    packets: VecDeque<Batch>,
    app: Option<(u32, String)>,
    app_tick: u64,
}
impl Collector {
    fn new(prefs: InputPrefs) -> Self {
        Self {
            prefs,
            held: [false; 512],
            pointer: None,
            last_tick: 0,
            last_day: None,
            rate: Rate::default(),
            work_rate: Rate::default(),
            working: false,
            locked: false,
            packets: VecDeque::new(),
            app: None,
            app_tick: 0,
        }
    }
    fn reset_transient(&mut self) {
        self.held.fill(false);
        self.pointer = None;
        self.app = None;
        self.rate = Rate::default();
        self.work_rate = Rate::default();
    }
    fn modifier_bits(&self) -> u16 {
        let ctrl = self.held[0x1d] || self.held[0x11d];
        let alt = self.held[0x38] || self.held[0x138];
        let shift = self.held[0x2a] || self.held[0x36];
        let win = self.held[0x15b] || self.held[0x15c];
        u16::from(ctrl) * 0x200
            + u16::from(alt) * 0x400
            + u16::from(shift) * 0x800
            + u16::from(win) * 0x1000
    }
    fn cursor_step(&mut self, pt: Option<(i32, i32)>) -> u64 {
        let last = std::mem::replace(&mut self.pointer, pt);
        if let (Some((x, y)), Some((a, b))) = (last, pt) {
            let distance = (f64::from(x) - f64::from(a)).hypot(f64::from(y) - f64::from(b));
            if distance <= 250. {
                return (distance * 1000.).round() as u64;
            }
        }
        0
    }

    /// The byte count returned by GetRawInputData varies between a keyboard
    /// packet (40 bytes on x64) and a mouse packet (48 bytes).
    fn consume(&mut self, raw: &RAWINPUT, bytes: u32, ms: u64, point: Option<(i32, i32)>) {
        if !self.prefs.enabled
            || self.locked
            || bytes == u32::MAX
            || bytes as usize > size_of::<RAWINPUT>()
            || bytes != raw.header.dwSize
        {
            return;
        }
        if self.last_tick > 0 && (self.last_tick.abs_diff(ms) > 30_000 || ms < self.last_tick) {
            self.reset_transient();
        }
        self.last_tick = ms;
        let mut delta = Counts::default();
        let mut position = None;
        let mut chord = None;
        let length = bytes as usize;
        match raw.header.dwType {
            RIM_TYPEKEYBOARD
                if length >= size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>() =>
            {
                // SAFETY: the validated dwType and size identify this union member.
                let key = unsafe { raw.data.keyboard };
                if key.VKey == 255 || key.MakeCode == 255 {
                    return;
                }
                let pos = match key.VKey {
                    0x90 => 0x45,
                    0x13 => 0x145,
                    _ => {
                        (key.MakeCode & 0xff)
                            | if key.Flags as u32 & RI_KEY_E0 != 0 {
                                0x100
                            } else {
                                0
                            }
                    }
                };
                let pos_index = pos as usize;
                if key.Flags as u32 & RI_KEY_BREAK != 0 {
                    self.held[pos_index] = false;
                    return;
                }
                if pos != 0 && self.held[pos_index] {
                    return;
                }
                if pos != 0 && key.Flags as u32 & RI_KEY_E1 == 0 {
                    self.held[pos_index] = true;
                }
                delta.keys = 1;
                if self.prefs.keymap && pos != 0 {
                    position = Some(pos);
                    let mask = self.modifier_bits();
                    if mask & (0x200 | 0x400 | 0x1000) != 0
                        && !matches!(
                            pos,
                            0x1d | 0x11d | 0x38 | 0x138 | 0x2a | 0x36 | 0x15b | 0x15c
                        )
                    {
                        chord = Some(pos | mask);
                    }
                }
            }
            RIM_TYPEMOUSE if length >= size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>() => {
                // SAFETY: the validated dwType and size identify this union member.
                let mouse = unsafe { raw.data.mouse };
                let buttons = unsafe { mouse.Anonymous.Anonymous };
                let flags = buttons.usButtonFlags as u32;
                for (idx, mask) in [
                    RI_MOUSE_LEFT_BUTTON_DOWN,
                    RI_MOUSE_RIGHT_BUTTON_DOWN,
                    RI_MOUSE_MIDDLE_BUTTON_DOWN,
                    RI_MOUSE_BUTTON_4_DOWN,
                    RI_MOUSE_BUTTON_5_DOWN,
                ]
                .into_iter()
                .enumerate()
                {
                    delta.buttons[idx] = u64::from(flags & mask != 0);
                }
                let wheel = u64::from((buttons.usButtonData as i16).unsigned_abs());
                if flags & RI_MOUSE_WHEEL != 0 {
                    delta.wheel[0] = wheel;
                }
                if flags & RI_MOUSE_HWHEEL != 0 {
                    delta.wheel[1] = wheel;
                }
                if mouse.lLastX != 0
                    || mouse.lLastY != 0
                    || mouse.usFlags & MOUSE_MOVE_ABSOLUTE != 0
                {
                    delta.travel = self.cursor_step(point);
                }
                if delta.empty() {
                    return;
                }
            }
            _ => return,
        }
        let at = (ms / 1000) as i64;
        if self.packets.back().is_none_or(|b| b.at != at) {
            let day = crate::session::date(at);
            if self.last_day != Some(day) {
                self.rate = Rate::default();
                self.work_rate = Rate::default();
                self.last_day = Some(day);
            }
            self.packets.push_back(Batch {
                at,
                ..Default::default()
            });
        }
        let mut work = Speed::default();
        if delta.keys != 0 || delta.clicks() != 0 {
            let k = delta.keys as u32;
            let c = delta.clicks() as u32;
            let global = self.rate.count(ms, k, c);
            delta.peak_keys = global.keys;
            delta.peak_clicks = global.clicks;
            if self.working {
                work = self.work_rate.count(ms, k, c);
            }
        }
        let Some(entry) = self.packets.back_mut() else {
            return;
        };
        entry.summary.n.add(&delta);
        entry.focus_peak.keys = entry.focus_peak.keys.max(work.keys);
        entry.focus_peak.clicks = entry.focus_peak.clicks.max(work.clicks);
        if let Some(id) = position {
            *entry.summary.keys.entry(id).or_default() += 1;
        }
        if let Some(id) = chord {
            *entry.summary.combos.entry(id).or_default() += 1;
        }
        if self.prefs.apps
            && let Some((_, name)) = &self.app
        {
            // Avoid a String allocation on every mouse move.
            delta.peak_keys = 0;
            delta.peak_clicks = 0;
            if let Some(counts) = entry.summary.apps.get_mut(name) {
                counts.add(&delta);
            } else {
                entry.summary.apps.insert(name.clone(), delta);
            }
        }
    }
    fn drain(&mut self, ms: u64) -> (VecDeque<Batch>, Speed, Speed) {
        let frames = if self.packets.is_empty() {
            VecDeque::new()
        } else {
            std::mem::take(&mut self.packets)
        };
        (frames, self.rate.at(ms), self.work_rate.at(ms))
    }
    fn working(&mut self, value: bool) {
        if self.working != value {
            self.work_rate = Rate::default();
        }
        self.working = value;
    }
    fn refresh_app(&mut self, ms: u64, important: bool) {
        if !self.prefs.apps
            || (!important && self.app.is_some() && ms.saturating_sub(self.app_tick) < 150)
        {
            return;
        }
        self.app_tick = ms;
        // Only the optional executable-name breakdown uses this. It never
        // requests the window title, and work-path strings are discarded.
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
            if self.app.as_ref().is_some_and(|(old, _)| *old == pid) {
                return;
            }
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            let mut name = "其他应用".to_string();
            if !proc.is_null() {
                let mut buf = [0u16; 1024];
                let mut n = buf.len() as u32;
                if QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut n) != 0 {
                    let base = buf[..n as usize]
                        .rsplit(|c| *c == b'\\' as u16)
                        .next()
                        .unwrap_or_default();
                    name = String::from_utf16_lossy(base);
                    if name.to_ascii_lowercase().ends_with(".exe") {
                        name.truncate(name.len() - 4);
                    }
                    name = name.chars().filter(|c| !c.is_control()).take(80).collect();
                }
                CloseHandle(proc);
            }
            self.app = Some((pid, name));
        }
    }
}

thread_local! {
    static SOURCE:RefCell<Option<Collector>>=const{ RefCell::new(None) };
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn drain() -> (VecDeque<Batch>, Speed, Speed) {
    SOURCE.with(|source| {
        source
            .borrow_mut()
            .as_mut()
            .map(|c| c.drain(now_ms()))
            .unwrap_or_default()
    })
}
pub fn working(value: bool) {
    SOURCE.with(|source| {
        if let Some(c) = source.borrow_mut().as_mut() {
            c.working(value);
        }
    });
}
pub fn reset_speeds() {
    SOURCE.with(|source| {
        if let Some(c) = source.borrow_mut().as_mut() {
            c.reset_transient();
        }
    });
}

fn devices(h: HWND, enable: bool) -> [RAWINPUTDEVICE; 2] {
    [0x06, 0x02].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: usage,
        dwFlags: if enable {
            RIDEV_INPUTSINK | RIDEV_DEVNOTIFY
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if enable { h } else { null_mut() },
    })
}

#[derive(Default)]
pub struct Subscription {
    target: isize,
    session_notices: bool,
}

impl Subscription {
    pub fn configure(&mut self, h: HWND, prefs: InputPrefs) -> bool {
        if cfg!(test) {
            return true;
        }
        if !prefs.enabled {
            self.stop();
            return true;
        }
        if h.is_null() {
            return false;
        }
        if self.target == 0 {
            let specs = devices(h, true);
            // Raw Input registration is per process. This is the single owner.
            if unsafe {
                RegisterRawInputDevices(
                    specs.as_ptr(),
                    specs.len() as u32,
                    size_of::<RAWINPUTDEVICE>() as u32,
                )
            } == 0
            {
                return false;
            }
            self.target = h as isize;
            self.session_notices =
                unsafe { WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION) != 0 };
        }
        SOURCE.with(|source| {
            let mut guard = source.borrow_mut();
            if let Some(c) = guard.as_mut() {
                if c.prefs.apps != prefs.apps {
                    c.app = None;
                }
                c.prefs = prefs;
            } else {
                *guard = Some(Collector::new(prefs));
            }
        });
        true
    }
    pub fn stop(&mut self) {
        if self.target == 0 {
            return;
        }
        SOURCE.with(|s| *s.borrow_mut() = None);
        let specs = devices(null_mut(), false);
        unsafe {
            RegisterRawInputDevices(
                specs.as_ptr(),
                specs.len() as u32,
                size_of::<RAWINPUTDEVICE>() as u32,
            );
            if self.session_notices {
                WTSUnRegisterSessionNotification(self.target as HWND);
            }
        }
        self.target = 0;
        self.session_notices = false;
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Called from our own HWND subclass. Always let the regular window procedure
/// complete WM_INPUT cleanup, and leave ordinary keyboard/mouse messages alone.
pub fn message(msg: u32, w: WPARAM, l: LPARAM) {
    if cfg!(test) {
        return;
    }
    SOURCE.with(|source| {
        let Ok(mut guard) = source.try_borrow_mut() else {
            return;
        };
        let Some(c) = guard.as_mut() else {
            return;
        };
        match msg {
            WM_INPUT_DEVICE_CHANGE | WM_POWERBROADCAST => c.reset_transient(),
            WM_WTSSESSION_CHANGE => {
                match w as u32 {
                    WTS_SESSION_LOCK => c.locked = true,
                    WTS_SESSION_UNLOCK => c.locked = false,
                    _ => return,
                }
                c.reset_transient();
            }
            WM_INPUT if !c.locked => {
                let mut raw = RAWINPUT::default();
                let mut count = size_of::<RAWINPUT>() as u32;
                // SAFETY: WM_INPUT supplies the handle, raw is a zero-initialized,
                // correctly aligned buffer and count is its exact capacity.
                let bytes = unsafe {
                    GetRawInputData(
                        l as HRAWINPUT,
                        RID_INPUT,
                        (&raw mut raw).cast(),
                        &mut count,
                        size_of::<RAWINPUTHEADER>() as u32,
                    )
                };
                if bytes == u32::MAX || bytes < size_of::<RAWINPUTHEADER>() as u32 {
                    return;
                }
                let mut cursor = POINT::default();
                let point = if raw.header.dwType == RIM_TYPEMOUSE
                    && unsafe { GetPhysicalCursorPos(&mut cursor) } != 0
                {
                    Some((cursor.x, cursor.y))
                } else {
                    None
                };
                let lag =
                    unsafe { (GetTickCount64() as u32).wrapping_sub(GetMessageTime() as u32) };
                let ms = now_ms().saturating_sub(if lag < 30_000 { u64::from(lag) } else { 0 });
                // The raw message clock and the wall clock have different resolutions.
                let ms = if ms.abs_diff(c.last_tick) < 1000 {
                    ms.max(c.last_tick)
                } else {
                    ms
                };
                if c.last_tick > 0 && (c.last_tick.abs_diff(ms) > 30_000 || ms < c.last_tick) {
                    c.reset_transient();
                    c.last_tick = 0;
                }
                if c.prefs.apps {
                    let important = raw.header.dwType == RIM_TYPEKEYBOARD
                        || (raw.header.dwType == RIM_TYPEMOUSE
                            && unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags != 0 });
                    c.refresh_app(ms, important);
                }
                c.consume(&raw, bytes, ms, point);
            }
            _ => (),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new(keys: bool) -> Collector {
        Collector::new(InputPrefs {
            keymap: keys,
            ..Default::default()
        })
    }
    fn keyboard(scan: u16, flags: u16) -> RAWINPUT {
        let size = size_of::<RAWINPUTHEADER>() + size_of::<RAWKEYBOARD>();
        RAWINPUT {
            header: RAWINPUTHEADER {
                dwType: RIM_TYPEKEYBOARD,
                dwSize: size as u32,
                ..Default::default()
            },
            data: RAWINPUT_0 {
                keyboard: RAWKEYBOARD {
                    MakeCode: scan,
                    Flags: flags,
                    VKey: 0,
                    ..Default::default()
                },
            },
        }
    }
    fn mouse(flags: u32, data: i16) -> RAWINPUT {
        let size = size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>();
        RAWINPUT {
            header: RAWINPUTHEADER {
                dwType: RIM_TYPEMOUSE,
                dwSize: size as u32,
                ..Default::default()
            },
            data: RAWINPUT_0 {
                mouse: RAWMOUSE {
                    Anonymous: RAWMOUSE_0 {
                        Anonymous: RAWMOUSE_0_0 {
                            usButtonFlags: flags as u16,
                            usButtonData: data as u16,
                        },
                    },
                    lLastX: 1,
                    ..Default::default()
                },
            },
        }
    }
    fn inject(c: &mut Collector, raw: RAWINPUT, t: u64) {
        c.consume(&raw, raw.header.dwSize, t, None);
    }
    #[test]
    fn drop_repeats_ignore_releases_no_default_details() {
        let mut c = new(false);
        for i in 0..30 {
            inject(&mut c, keyboard(0x1e, 0), 1000 + i * 5);
        }
        inject(&mut c, keyboard(0x1e, RI_KEY_BREAK as u16), 1300);
        inject(&mut c, keyboard(0x1e, 0), 1302);
        let (q, s, _) = c.drain(1500);
        assert_eq!(q.len(), 1);
        assert_eq!(s.keys, 2);
        assert_eq!(q[0].summary.n.keys, 2);
        assert!(
            q[0].summary.keys.is_empty()
                && q[0].summary.combos.is_empty()
                && q[0].summary.apps.is_empty()
        );
        assert!(c.drain(1600).0.is_empty());
        assert_eq!(c.drain(2400).1, Speed::default());
        assert_eq!(keyboard(0, 0).header.dwSize, 40);
        assert_eq!(mouse(0, 0).header.dwSize, 48);
    }
    #[test]
    fn optional_aggregate_positions_chords_and_modifiers() {
        let mut c = new(true);
        let down = 0;
        let up = RI_KEY_BREAK as u16;
        inject(&mut c, keyboard(0x1d, down), 0);
        inject(&mut c, keyboard(0x2e, down), 1);
        inject(&mut c, keyboard(0x2e, up), 2);
        inject(&mut c, keyboard(0x1d, up), 3);
        inject(&mut c, keyboard(0x2a, 0), 4);
        inject(&mut c, keyboard(0x20, 0), 5);
        inject(&mut c, keyboard(0x4b, RI_KEY_E0 as u16), 6);
        let (q, _, _) = c.drain(20);
        assert_eq!(q[0].summary.n.keys, 5);
        assert_eq!(q[0].summary.combos.len(), 1);
        assert_eq!(q[0].summary.combos[&0x22e], 1);
        assert_eq!(q[0].summary.keys[&0x14b], 1);
        c.reset_transient();
        inject(&mut c, keyboard(0x2a, 0), 300);
        assert_eq!(c.drain(310).1.keys, 1);
    }
    #[test]
    fn mouse_counts_five_buttons_scroll_and_screen_distance() {
        let mut c = new(false);
        let mask = RI_MOUSE_LEFT_BUTTON_DOWN
            | RI_MOUSE_RIGHT_BUTTON_DOWN
            | RI_MOUSE_MIDDLE_BUTTON_DOWN
            | RI_MOUSE_BUTTON_4_DOWN
            | RI_MOUSE_BUTTON_5_DOWN;
        inject(&mut c, mouse(mask, 0), 1000);
        inject(
            &mut c,
            mouse(RI_MOUSE_LEFT_BUTTON_UP | RI_MOUSE_RIGHT_BUTTON_UP, 0),
            1100,
        );
        for d in [-30, 30, 30, -30] {
            inject(&mut c, mouse(RI_MOUSE_WHEEL, d), 1150);
        }
        inject(&mut c, mouse(RI_MOUSE_HWHEEL, i16::MIN), 1200);
        let m = mouse(0, 0);
        for point in [(0, 0), (3, 4), (6, 8), (1600, 900), (1600, 900)] {
            c.consume(&m, m.header.dwSize, 1350, Some(point));
        }
        let (q, live, _) = c.drain(1595);
        assert_eq!(live.clicks, 5);
        let n = q[0].summary.n;
        assert_eq!(n.buttons, [1; 5]);
        assert_eq!(n.wheel, [120, 32768]);
        assert_eq!(n.travel, 10000);
        assert_eq!(n.peak_clicks, 5);
    }
    #[test]
    fn rolling_peak_crosses_a_second_but_not_a_work_boundary() {
        let mut c = new(false);
        inject(&mut c, keyboard(1, 0), 985);
        c.working(true);
        inject(&mut c, keyboard(2, 0), 1003);
        inject(&mut c, keyboard(3, 0), 1040);
        let (q, all, focus) = c.drain(1100);
        assert_eq!(q.len(), 2);
        assert_eq!(all.keys, 3);
        assert_eq!(focus.keys, 2);
        assert_eq!(q[1].focus_peak.keys, 2);
        assert_eq!(q[1].summary.n.peak_keys, 3);
        c.working(false);
        c.working(true);
        inject(&mut c, keyboard(4, 0), 1220);
        let (_, all, focus) = c.drain(1230);
        assert_eq!(all.keys, 4);
        assert_eq!(focus.keys, 1);
        assert_eq!(c.drain(2250).1, Speed::default());
    }
    #[test]
    fn malformed_packets_are_rejected_before_reading_a_union() {
        let mut c = new(false);
        let mut m = mouse(RI_MOUSE_LEFT_BUTTON_DOWN, 0);
        for n in [0, 1, 39, u32::MAX, 53, 42] {
            c.consume(&m, n, 1200, None);
        }
        m.header.dwSize = 16;
        c.consume(&m, 16, 1200, None);
        m.header.dwType = RIM_TYPEHID;
        m.header.dwSize = 48;
        c.consume(&m, 48, 1200, None);
        assert!(c.drain(1600).0.is_empty());
    }
    #[test]
    fn high_rate_mouse_keeps_only_short_aggregate_buckets() {
        let mut c = new(false);
        let m = mouse(RI_MOUSE_WHEEL, 3);
        for i in 0..100_000 {
            c.consume(&m, m.header.dwSize, 1000 + i / 8000, None);
        }
        let (q, _, _) = c.drain(14000);
        assert!(q.len() <= 13);
        assert_eq!(q.iter().map(|b| b.summary.n.wheel[0]).sum::<u64>(), 300000);
        assert!(crate::windows::signals().is_empty());
    }
    #[test]
    fn registration_is_nonexclusive_and_test_windows_cannot_subscribe() {
        let target = std::ptr::dangling_mut();
        let specs = devices(target, true);
        assert_eq!(specs[0].usUsage, 6);
        assert_eq!(specs[1].usUsage, 2);
        for spec in specs {
            assert_ne!(spec.dwFlags & RIDEV_INPUTSINK, 0);
            assert_eq!(spec.dwFlags & RIDEV_NOLEGACY, 0);
            assert_eq!(spec.hwndTarget, target);
        }
        for spec in devices(target, false) {
            assert_eq!(spec.dwFlags, RIDEV_REMOVE);
            assert!(spec.hwndTarget.is_null());
        }
        let mut test = Subscription::default();
        assert!(test.configure(target, InputPrefs::default()));
        assert_eq!(test.target, 0);
        assert!(SOURCE.with(|v| v.borrow().is_none()));
    }
}

#[cfg(all(test, feature = "ui-tests"))]
pub fn fixture_batch(at: crate::session::Sec, keys: u64) {
    let batch = Batch {
        at,
        summary: crate::metrics::Summary {
            n: Counts {
                keys,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    SOURCE.with(|s| {
        let mut c = Collector::new(InputPrefs::default());
        c.packets.push_back(batch);
        *s.borrow_mut() = Some(c);
    });
}
#[cfg(all(test, feature = "ui-tests"))]
pub fn clear_fixture() {
    SOURCE.with(|s| *s.borrow_mut() = None);
}

#[cfg(test)]
mod os_registration {
    use super::*;
    /// Isolated verification of HID subscription flags. The static message-only
    /// test window has no input handler or message pump. No input is read.
    #[test]
    #[ignore = "requires a Windows desktop, run on its own"]
    fn background_devices_register_and_release_without_sampling() {
        struct Owner(HWND);
        impl Drop for Owner {
            fn drop(&mut self) {
                let specs = devices(null_mut(), false);
                unsafe {
                    RegisterRawInputDevices(specs.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32);
                    DestroyWindow(self.0);
                }
            }
        }
        fn list() -> Vec<RAWINPUTDEVICE> {
            let size = size_of::<RAWINPUTDEVICE>() as u32;
            let mut n = 0;
            assert_ne!(
                unsafe { GetRegisteredRawInputDevices(null_mut(), &mut n, size) },
                u32::MAX
            );
            if n == 0 {
                return vec![];
            }
            let mut specs = vec![RAWINPUTDEVICE::default(); n as usize];
            let count = unsafe { GetRegisteredRawInputDevices(specs.as_mut_ptr(), &mut n, size) };
            assert_ne!(count, u32::MAX);
            specs.truncate(count as usize);
            specs
        }
        assert!(
            !list()
                .iter()
                .any(|s| s.usUsagePage == 1 && matches!(s.usUsage, 2 | 6))
        );
        let name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let h = unsafe {
            CreateWindowExW(
                0,
                name.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!h.is_null());
        let owner = Owner(h);
        let specs = devices(h, true);
        assert_ne!(
            unsafe {
                RegisterRawInputDevices(specs.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32)
            },
            0
        );
        let live = list();
        for item in specs {
            assert!(live.iter().any(|s| s.hwndTarget == h
                && s.usUsagePage == 1
                && s.usUsage == item.usUsage
                && s.dwFlags & RIDEV_INPUTSINK != 0
                && s.dwFlags & RIDEV_NOLEGACY == 0));
        }
        drop(owner);
        assert!(
            !list()
                .iter()
                .any(|s| s.usUsagePage == 1 && matches!(s.usUsage, 2 | 6))
        );
    }
}
