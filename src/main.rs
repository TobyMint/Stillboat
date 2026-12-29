#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod attention;
mod bubble;
mod counter;
mod dashboard;
#[cfg(all(test, feature = "native-popup-tests"))]
mod dashboard_frames;
mod design;
mod input;
mod keymap;
mod keystats_import;
mod metrics;
#[cfg(all(test, feature = "native-popup-tests"))]
mod native_popup_tests;
mod pages;
#[cfg(all(test, feature = "ui-tests"))]
mod render_tests;
mod session;
mod store;
mod view;
mod windows;

use activity::{Nav, Scope, StatsAction};
use attention::Coach;
use bubble::{Bubble, BubbleState};
use chrono::NaiveDate;
use gpui::{
    App, Application, Context, Entity, FocusHandle, Focusable, KeyDownEvent, TitlebarOptions,
    Window, WindowBounds, WindowKind, WindowOptions, prelude::*, px, size,
};
use gpui_platform_windows::WindowsPlatform;
use input::TextInput;
use session::{Book, Event, Kind, Phase, Sec, Tea, clock, date, elapsed, now, stopwatch};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use store::Store;
use windows::{Bridge, Handle, Signal};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Home,
    Stats,
    Settings(u8),
    Journal,
    Entry(usize),
    Receipt(usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Minutes,
    Pot,
    Idea,
    Rename,
    Finish,
    Clear,
    Remove(usize),
    Forget,
    Exit,
    Guide,
}
impl Dialog {
    fn has_field(self) -> bool {
        matches!(
            self,
            Self::Minutes | Self::Idea | Self::Rename | Self::Finish
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Stats(StatsAction),
    Page(Page),
    Open(Dialog),
    Back,
    Accept,
    Minimize,
    Zoom,
    Quit,
    Tray,
    Expand,
    Compact,
    Dismiss,
    Start,
    Length(Sec),
    Select(Tea),
    Watch,
    Sensitivity(usize),
    AutoIdle(Sec),
    Sound,
    Shortcut,
    ToggleCloseToTray,
    AutoFloat,
    ShowTask,
    Recipe(Tea, usize, Sec),
    ResetRecipe,
    Adjust(Sec),
    PlaySound,
    Reveal,
    Preview,
    Brew,
    CancelBrew,
    ExtendBrew,
    Pour,
    Leave,
    Resume(bool),
    Extend,
    GoOn,
    Useful,
    Drift,
    Snooze,
    Repeat(usize),
    FromNote(usize, usize),
    FromNext(usize),
    Day(NaiveDate),
    Copy(usize),
    DoNow,
    ExtendAside,
}
const INTENT_HINT: &str = "写下一件事，也可以留空";

struct Home {
    book: Book,
    store: Store,
    bridge: Bridge,
    meter: metrics::Meter,
    stats: Nav,
    bubble: Handle,
    bubble_state: Entity<BubbleState>,
    coach: Coach,
    page: Page,
    dialog: Option<Dialog>,
    date: NaiveDate,
    focus: FocusHandle,
    intent: Entity<TextInput>,
    edit: Entity<TextInput>,
    compact: bool,
    placed: bool,
    popup_tall: bool,
    popup_until: Sec,
    preview: bool,
    return_compact: bool,
    goal_prompt: bool,
    idle_seen: bool,
    last_tick: Sec,
    saved_at: Sec,
    full_day: Option<NaiveDate>,
    saved_draft: String,
    save_error: bool,
    toast: Option<(String, Instant)>,
    scroll: gpui::ScrollHandle,
}

impl Home {
    fn new(
        book: Book,
        store: Store,
        notice: Option<&str>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let intent = cx.new(|cx| TextInput::new(&book.draft, INTENT_HINT, 17., cx));
        let edit = cx.new(|cx| TextInput::new("", "", 16., cx));
        let mut bridge = Bridge::attach(Handle::from(w), book.prefs.hotkey);
        let mut meter = metrics::Meter::default();
        meter.failed = !bridge.set_input(book.prefs.input);
        counter::working(book.active.as_ref().is_some_and(|s| s.phase == Phase::Work));
        if book.active.is_none() {
            intent.focus_handle(cx).focus(w, cx);
        } else {
            focus.focus(w, cx);
        }
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            let _ = weak.update(cx, |home, cx| home.act(home.close_command(), w, cx));
            false
        });
        cx.spawn_in(w, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(210))
                    .await;
                if this.update_in(cx, |home, w, cx| home.poll(w, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let t = now();
        Self {
            saved_draft: book.draft.clone(),
            book,
            store,
            bridge,
            meter,
            stats: Nav::default(),
            bubble: Handle::default(),
            bubble_state: cx.new(|_| BubbleState::default()),
            coach: Coach::default(),
            page: Page::Home,
            dialog: None,
            date: date(t),
            focus,
            intent,
            edit,
            compact: false,
            placed: false,
            popup_tall: false,
            popup_until: 0,
            preview: false,
            return_compact: false,
            goal_prompt: false,
            idle_seen: false,
            last_tick: t,
            saved_at: t,
            full_day: None,
            save_error: false,
            toast: notice.map(|s| (s.to_string(), Instant::now() + Duration::from_secs(5))),
            scroll: gpui::ScrollHandle::new(),
        }
    }
    fn say(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now() + Duration::from_millis(3500)));
    }
    fn save(&mut self, both: bool, cx: &App) {
        if self.book.active.is_none() && !self.intent.read(cx).composing() {
            self.book.draft = self.intent.read(cx).input();
        }
        let result = self.store.save_full(&mut self.book, both);
        self.save_error = result.is_err();
        if let Err(e) = result {
            eprintln!("保存失败：{e:#}");
        } else {
            self.saved_draft.clone_from(&self.book.draft);
            self.meter.dirty = false;
            self.full_day = Some(date(now()));
        }
        self.saved_at = now();
    }
    fn checkpoint(&mut self, t: Sec, cx: &App) {
        let day = date(t);
        if self.save_error
            || self.full_day != Some(day)
            || self.book.revision == 0
            || self.book.active.is_none() && self.intent.read(cx).input() != self.saved_draft
        {
            self.save(false, cx);
            return;
        }
        if self.store.checkpoint(&self.book, day).is_err() {
            self.save(false, cx);
        } else {
            self.meter.dirty = false;
            self.saved_at = t;
        }
    }
    fn reset_scroll(&mut self) {
        self.scroll = gpui::ScrollHandle::new();
    }
    fn input(&self, value: &str, placeholder: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.edit.update(cx, |field, cx| {
            field.set(value, placeholder, w, cx);
            field.choose_all(w, cx);
        });
    }
    fn draft(&mut self, title: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Home;
        self.dialog = None;
        self.intent.update(cx, |field, cx| {
            field.set(title, INTENT_HINT, w, cx);
            field.focus_handle(cx).focus(w, cx);
        });
        self.reset_scroll();
    }
    fn open(&mut self, dialog: Dialog, w: &mut Window, cx: &mut Context<Self>) {
        self.toast = None;
        if self.compact && dialog != Dialog::Exit {
            self.return_compact = true;
            self.expand();
        }
        self.dialog = Some(dialog);
        self.reset_scroll();
        match dialog {
            Dialog::Minutes => self.input(
                &if self.book.prefs.minutes == 0 {
                    "30".into()
                } else {
                    self.book.prefs.minutes.to_string()
                },
                "1 到 480 分钟",
                w,
                cx,
            ),
            Dialog::Idea => self.input("", "想起什么，先放在这里", w, cx),
            Dialog::Finish => self.input("", "下次从哪里接着做？可留空", w, cx),
            Dialog::Rename => {
                if let Some(s) = &self.book.active {
                    self.input(&s.title, "这一刻的事", w, cx);
                }
            }
            _ => self.focus.focus(w, cx),
        }
    }
    fn accept(&mut self, act_now: bool, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.edit.read(cx).composing() {
            return false;
        }
        let t = now();
        let value = self.edit.read(cx).input();
        let value = value.trim();
        let mut reset = false;
        match self.dialog {
            None => return false,
            Some(Dialog::Minutes) => {
                let Ok(n) = value.parse::<Sec>() else {
                    self.say("请输入 1 到 480 之间的整数");
                    return false;
                };
                if !(1..=480).contains(&n) {
                    self.say("时长可以设为 1 到 480 分钟");
                    return false;
                }
                self.book.prefs.minutes = n;
            }
            Some(Dialog::Idea) => {
                if value.is_empty() {
                    self.say("先写下一个念头");
                    return false;
                }
                if let Some(s) = &mut self.book.active {
                    s.add_note(value, act_now);
                    if act_now && matches!(s.phase, Phase::Aside { .. }) {
                        self.quiet(t);
                        self.page = Page::Home;
                    } else {
                        self.say("已记下，收工时再看");
                    }
                }
            }
            Some(Dialog::Rename) => {
                if value.is_empty() {
                    self.say("写下想做的事");
                    return false;
                }
                if let Some(s) = &mut self.book.active {
                    s.title = value.to_owned();
                }
                self.coach = Coach::default();
            }
            Some(Dialog::Finish) => {
                self.book.finish(value.to_owned());
                self.coach = Coach::default();
                self.goal_prompt = false;
                self.preview = false;
                self.popup_until = 0;
                self.return_compact = false;
                self.expand();
                self.page = Page::Receipt(self.book.history.len().saturating_sub(1));
                self.intent.update(cx, |i, cx| i.reset(w, cx));
                self.bridge.tip("归舟 · 本次专注已保存");
            }
            Some(Dialog::Clear) => {
                self.book.history.clear();
                self.book.clear_inputs();
                self.meter.stop();
                self.meter.reset_phase();
                counter::reset_speeds();
                self.book.learning = Default::default();
                self.coach = Coach::default();
                self.intent.update(cx, |i, cx| i.reset(w, cx));
                self.book.draft.clear();
                self.say("已清除历史、键鼠统计、草稿与提醒反馈");
                reset = true;
            }
            Some(Dialog::Remove(index)) => {
                if index < self.book.history.len() {
                    self.book.history.remove(index);
                    self.page = Page::Journal;
                    self.say("已删除这一条记录");
                    reset = true;
                }
            }
            Some(Dialog::Forget) => {
                self.book.learning = Default::default();
                self.coach = Coach::default();
                self.say("已重置走神提醒的学习记录");
                reset = true;
            }
            Some(_) => {}
        }
        self.dialog = None;
        self.reset_scroll();
        self.focus.focus(w, cx);
        self.edit.update(cx, |input, cx| input.reset(w, cx));
        if self.return_compact {
            self.return_compact = false;
            self.enter_compact();
        }
        reset
    }
    fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.take().is_some() {
            self.edit.update(cx, |i, cx| i.reset(w, cx));
            if self.return_compact {
                self.return_compact = false;
                self.enter_compact();
            }
        } else {
            if self.page == Page::Stats && self.stats.go_back_one() {
                self.reset_scroll();
                return;
            }
            self.page = match self.page {
                Page::Entry(_) => Page::Journal,
                Page::Stats => {
                    self.dialog = self.stats.saved_dialog.take();
                    self.return_compact = self.stats.saved_compact;
                    self.stats.saved_compact = false;
                    self.stats.back
                }
                _ => Page::Home,
            };
        }
        self.toast = None;
        self.reset_scroll();
        if self.dialog.is_some_and(Dialog::has_field) {
            self.edit.focus_handle(cx).focus(w, cx);
        } else if self.page == Page::Home && self.book.active.is_none() {
            self.intent.focus_handle(cx).focus(w, cx);
        } else {
            self.focus.focus(w, cx);
        }
    }
    // Both the custom title bar and WM_CLOSE must honour the same preference.
    // An explicit tray-menu quit bypasses this policy.
    fn close_command(&self) -> Command {
        if self.book.prefs.close_to_tray {
            Command::Tray
        } else if self.book.active.is_some() {
            Command::Open(Dialog::Exit)
        } else {
            Command::Quit
        }
    }
    fn expand(&mut self) {
        self.compact = false;
        self.stats.mini = false;
        self.popup_until = 0;
        self.bubble.hide();
        self.bridge.main.show();
    }
    fn enter_compact(&mut self) {
        if self.book.active.is_none() {
            self.expand();
            return;
        }
        if !self.bubble.exists() {
            self.say("浮窗暂时不可用，可最小化后从任务栏返回");
            return;
        }
        self.page = Page::Home;
        self.stats.mini = false;
        self.compact = true;
        self.bridge.main.minimize();
    }
    fn update_bubble(&mut self, t: Sec, cx: &mut Context<Self>) {
        if self.compact && self.bridge.main.visible() {
            self.compact = false;
            self.stats.mini = false;
            self.popup_until = 0;
        }
        // Publish the complete frame before SetWindowPos. Windows can call back
        // into GPUI to paint while the main window is still leased for update.
        let next = BubbleState::capture(self);
        let tall = next.tall();
        if self.bubble_state.read(cx) != &next {
            self.bubble_state.update(cx, |state, cx| {
                *state = next;
                cx.notify();
            });
        }
        let notice_visible =
            self.bridge.main.foreground() && self.page == Page::Home && self.dialog.is_none();
        if self.compact || (self.popup_until > t && tall && (!notice_visible || self.preview)) {
            if self.bubble.exists() && (!self.bubble.visible() || tall != self.popup_tall) {
                self.bubble.popup(self.bridge.main, tall, !self.placed);
                self.popup_tall = tall;
                self.placed = true;
            }
        } else if self.bubble.visible() {
            self.bubble.hide();
        }
    }
    fn remind(&mut self, t: Sec, sound: bool) {
        self.popup_until = t + 45;
        if sound && self.book.prefs.sound {
            windows::chime();
        }
    }
    fn quiet(&mut self, t: Sec) {
        self.coach.quiet(t + 25);
        self.goal_prompt = false;
        self.preview = false;
        self.popup_until = 0;
    }
    fn tip(&self) {
        self.bridge.tip(&self.stats_tip());
    }
    fn update_session(&mut self, t: Sec, check: bool) -> bool {
        if self.book.active.is_none() {
            return false;
        }
        let limit = self.book.prefs.idle_after;
        let idle =
            if !cfg!(test)
                && self.book.active.as_ref().is_some_and(|s| {
                    s.phase == Phase::Idle || (s.phase == Phase::Work && limit > 0)
                })
            {
                windows::idle_seconds()
            } else {
                0
            };
        let event = self
            .book
            .active
            .as_mut()
            .and_then(|s| s.tick(t, idle, limit));
        if let Some(ev) = event {
            match ev {
                Event::Goal => {
                    self.goal_prompt = true;
                    self.remind(t, true);
                }
                Event::Infused | Event::AsideDue => self.remind(t, true),
                Event::Idle | Event::Gap => {
                    if let Some(s) = &mut self.book.active {
                        let from = s.phase_since.saturating_add(1);
                        self.meter.rewind(s, from);
                    }
                    counter::working(false);
                    self.quiet(t);
                    self.idle_seen = false;
                }
            }
        }
        let s = self.book.active.as_ref().unwrap();
        if s.phase == Phase::Idle && !self.idle_seen && idle < 3 {
            self.idle_seen = true;
            self.remind(t, false);
        } else if !cfg!(test) && check && self.book.prefs.watch && s.phase == Phase::Work {
            if let Some(fg) = windows::foreground() {
                if self.coach.observe(
                    t,
                    &s.title,
                    &fg,
                    &self.book.learning,
                    self.book.prefs.sensitivity,
                ) {
                    self.goal_prompt = false;
                    self.remind(t, false);
                }
            } else {
                self.coach.no_window(t);
            }
        }
        event.is_some()
    }
    fn poll(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        for s in windows::signals() {
            let cmd = match s {
                Signal::Stats => Command::Stats(StatsAction::Open(Scope::All)),
                Signal::ToggleStats => Command::Stats(StatsAction::Toggle),
                Signal::Show => Command::Expand,
                Signal::Toggle => {
                    if self.compact || !self.bridge.main.visible() || self.book.active.is_none() {
                        Command::Expand
                    } else {
                        Command::Compact
                    }
                }
                Signal::Leave => match self.book.active.as_ref().map(|s| s.phase) {
                    Some(Phase::Work) => Command::Leave,
                    Some(Phase::Brew { .. }) => Command::Expand,
                    _ => Command::Resume(false),
                },
                Signal::Quit => Command::Quit,
                Signal::TrayReset => {
                    self.bridge.recover_tray();
                    continue;
                }
                Signal::Menu => {
                    self.bridge.menu(
                        self.book.active.is_some(),
                        self.book
                            .active
                            .as_ref()
                            .is_some_and(|s| s.phase != Phase::Work),
                        self.book.prefs.input.enabled && !self.meter.failed,
                    );
                    continue;
                }
            };
            self.act(cmd, w, cx);
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|(_, end)| Instant::now() >= *end)
        {
            self.toast = None;
            cx.notify();
        }
        let t = now();
        if self.compact && self.bridge.main.visible() {
            self.update_bubble(t, cx);
            cx.notify();
        }
        if self.last_tick == t {
            return;
        }
        let day_changed = date(self.last_tick) != date(t);
        self.last_tick = t;
        if self.preview && t >= self.popup_until {
            self.preview = false;
        }
        if self.goal_prompt && self.popup_until > 0 && t >= self.popup_until {
            self.goal_prompt = false;
        }
        let inputs = self.collect_inputs(t);
        let event = self.update_session(t, true);
        self.update_bubble(t, cx);
        if self
            .book
            .active
            .as_ref()
            .is_some_and(|s| s.phase != Phase::Reopen)
        {
            if event {
                self.save(false, cx);
            } else if t.abs_diff(self.saved_at) >= 15 {
                self.checkpoint(t, cx);
            }
            cx.notify();
        } else if self.book.active.is_none()
            && !self.intent.read(cx).composing()
            && self.saved_draft != self.intent.read(cx).input()
            && t.abs_diff(self.saved_at) >= 3
        {
            self.save(false, cx);
        }
        if self.meter.dirty && t.abs_diff(self.saved_at) >= 15 {
            self.checkpoint(t, cx);
        }
        if day_changed || event || t % 15 == 0 || inputs && t % 2 == 0 {
            self.tip();
        }
        if day_changed
            || inputs && self.bridge.main.visible()
            || self.page == Page::Stats
                && self.bridge.main.visible()
                && !self.meter.recent.is_empty()
        {
            cx.notify();
        }
    }

    fn act(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<Self>) {
        use Command::*;
        let t = now();
        self.collect_inputs(t);
        let mut persist = self.update_session(t, false);
        let was_working = self.is_working();
        let mut both = false;
        match cmd {
            Stats(action) => {
                let saved = self.stats_action(action, w, cx);
                persist |= saved.0;
                both = saved.1;
            }
            Page(page) => {
                if self.dialog.is_some() {
                    return;
                }
                self.page = page;
                self.dialog = None;
                self.reset_scroll();
                self.return_compact = false;
                if page == crate::Page::Home && self.book.active.is_none() {
                    self.intent.focus_handle(cx).focus(w, cx);
                } else {
                    self.focus.focus(w, cx);
                }
                if page == crate::Page::Journal {
                    self.date = date(t);
                }
            }
            Open(dialog) => self.open(dialog, w, cx),
            Back => self.back(w, cx),
            Accept | DoNow => {
                both = self.accept(cmd == DoNow, w, cx);
                persist = true;
            }
            Minimize => w.minimize_window(),
            Zoom => self.bridge.main.zoom(),
            Quit => {
                self.save(false, cx);
                if self.save_error {
                    self.expand();
                    windows::report("记录暂时写不进去，请检查可用磁盘空间和数据目录权限。");
                } else {
                    self.bubble.hide();
                    cx.quit();
                }
                return;
            }
            Tray => {
                // Closing the window should not discard a half-written note.
                if self.dialog == Some(Dialog::Exit) {
                    self.dialog = None;
                }
                self.compact = false;
                self.stats.mini = false;
                self.return_compact = false;
                self.popup_until = 0;
                self.preview = false;
                self.bubble.hide();
                self.save(false, cx);
                if self.save_error {
                    self.expand();
                } else {
                    self.bridge.park();
                    self.tip();
                }
                cx.notify();
                return;
            }
            Expand => {
                self.preview = false;
                self.expand();
            }
            Compact => {
                if self.dialog.is_none() {
                    self.enter_compact();
                } else {
                    self.expand();
                }
            }
            Dismiss => {
                if self.preview {
                    self.preview = false;
                } else {
                    self.compact = false;
                    self.stats.mini = false;
                    self.goal_prompt = false;
                    if self.coach.pending.is_some() {
                        self.coach.quiet(t + 300);
                    }
                }
                self.popup_until = 0;
                self.bubble.hide();
            }
            Start => {
                if self.book.active.is_some() || self.intent.read(cx).composing() {
                    return;
                }
                self.book.draft = self.intent.read(cx).input();
                self.book.start(t);
                self.coach = Coach::default();
                self.goal_prompt = false;
                self.preview = false;
                self.dialog = None;
                self.page = crate::Page::Home;
                self.focus.focus(w, cx);
                self.reset_scroll();
                self.tip();
                if self.book.prefs.auto_float {
                    self.enter_compact();
                }
                persist = true;
            }
            Length(n) => {
                self.book.prefs.minutes = n;
                persist = true;
            }
            Select(tea) => {
                self.book.prefs.tea = tea;
                if let Some(s) = &mut self.book.active {
                    s.fresh(tea);
                    self.say(format!("已换成{}", tea.label()));
                }
                if self.dialog == Some(Dialog::Pot) {
                    self.back(w, cx);
                }
                persist = true;
            }
            Adjust(by) => {
                let value = self
                    .edit
                    .read(cx)
                    .input()
                    .trim()
                    .parse::<Sec>()
                    .unwrap_or(30);
                let n = value.saturating_add(by).clamp(1, 480);
                self.input(&n.to_string(), "1 到 480 分钟", w, cx);
            }
            Watch => {
                self.book.prefs.watch = !self.book.prefs.watch;
                self.coach = Coach::default();
                if !self.book.prefs.watch {
                    self.popup_until = 0;
                }
                persist = true;
            }
            Sensitivity(i) => {
                self.book.prefs.sensitivity = i;
                persist = true;
            }
            AutoIdle(n) => {
                self.book.prefs.idle_after = n;
                persist = true;
            }
            Sound => {
                self.book.prefs.sound = !self.book.prefs.sound;
                persist = true;
            }
            Shortcut => {
                self.book.prefs.hotkey = !self.book.prefs.hotkey;
                self.bridge.toggle_key(self.book.prefs.hotkey);
                persist = true;
            }
            ToggleCloseToTray => {
                self.book.prefs.close_to_tray = !self.book.prefs.close_to_tray;
                persist = true;
            }
            AutoFloat => {
                self.book.prefs.auto_float = !self.book.prefs.auto_float;
                persist = true;
            }
            ShowTask => {
                self.book.prefs.show_task = !self.book.prefs.show_task;
                persist = true;
            }
            Recipe(tea, n, by) => {
                let secs = match tea {
                    Tea::Green => self.book.prefs.green.get_mut(n),
                    Tea::Black => self.book.prefs.black.get_mut(n),
                    Tea::Water => None,
                };
                if let Some(value) = secs {
                    *value = (*value + by).clamp(5, 600);
                }
                persist = true;
            }
            ResetRecipe => {
                let defaults = session::Prefs::default();
                self.book.prefs.green = defaults.green;
                self.book.prefs.black = defaults.black;
                self.say("冲泡时长已恢复默认");
                persist = true;
            }
            PlaySound => windows::chime(),
            Reveal => {
                let _ = std::process::Command::new("explorer.exe")
                    .arg(&self.store.dir)
                    .spawn();
            }
            Preview => {
                self.preview = true;
                self.popup_until = t + 25;
            }
            Brew => {
                if let Some(s) = &mut self.book.active {
                    s.begin_tea(&self.book.prefs);
                    self.quiet(t);
                    persist = true;
                }
            }
            ExtendBrew => {
                if let Some(s) = &mut self.book.active {
                    s.add_steep_time(15);
                    self.popup_until = 0;
                    persist = true;
                }
            }
            ExtendAside => {
                if let Some(s) = &mut self.book.active {
                    s.extend_aside();
                    self.popup_until = 0;
                    persist = true;
                }
            }
            Pour | CancelBrew | Resume(_) | Leave => {
                if let Some(s) = &mut self.book.active {
                    match cmd {
                        Leave => s.leave(),
                        Pour => s.pour(),
                        Resume(credit) => s.resume(credit),
                        CancelBrew => s.resume(false),
                        _ => {}
                    }
                    self.quiet(t);
                    self.idle_seen = false;
                    persist = true;
                }
            }
            Extend | GoOn => {
                if let Some(s) = &mut self.book.active {
                    if cmd == Extend {
                        s.target = s.work() + 900;
                        s.target_announced = false;
                    }
                    self.goal_prompt = false;
                    self.popup_until = 0;
                    persist = true;
                }
            }
            Useful | Drift | Snooze => {
                if self.preview {
                    self.preview = false;
                    self.popup_until = 0;
                    self.say("这是演示，未写入学习记录");
                } else if cmd == Snooze {
                    self.coach.quiet(t + 300);
                    self.popup_until = 0;
                } else if let Some(prompt) =
                    self.coach
                        .feedback(&mut self.book.learning, t, cmd == Useful)
                {
                    if cmd == Drift
                        && let Some(s) = &mut self.book.active
                    {
                        let seconds = s.drift(prompt.since);
                        if seconds > 0 {
                            self.meter.rewind(s, s.cursor - seconds);
                            counter::working(false);
                            counter::working(true);
                        }
                        self.say(format!("已将 {} 记为走神", elapsed(seconds)));
                        if !prompt.return_to.is_some_and(windows::restore) {
                            self.expand();
                            self.page = crate::Page::Home;
                        }
                    } else {
                        self.say("记住了，本次不再打扰这个页面");
                    }
                    self.popup_until = 0;
                    persist = true;
                }
            }
            Repeat(i) | FromNext(i) | FromNote(i, _) => {
                if self.book.active.is_some() {
                    self.say("先收好正在进行的这一件事");
                } else if let Some(s) = self.book.history.get(i) {
                    let title = match cmd {
                        FromNext(_) => s.next.clone(),
                        FromNote(_, j) => {
                            s.notes.get(j).map(|n| n.text.clone()).unwrap_or_default()
                        }
                        _ => s.title.clone(),
                    };
                    self.draft(&title, w, cx);
                    persist = true;
                }
            }
            Day(day) => {
                self.date = day;
                self.reset_scroll();
            }
            Copy(i) => {
                if let Some(s) = self.book.history.get(i) {
                    let mut text = format!(
                        "{}  {} – {}\n{}\n专注 {} · 茶歇 {} · 离席 {}\n",
                        date(s.started),
                        clock(s.started),
                        clock(s.cursor),
                        s.title,
                        stopwatch(s.work()),
                        stopwatch(s.spent(Kind::Tea)),
                        stopwatch(s.spent(Kind::Away))
                    );
                    if s.spent(Kind::Aside) > 0 {
                        text.push_str(&format!("顺手做 {}\n", stopwatch(s.spent(Kind::Aside))));
                    }
                    if s.spent(Kind::Drift) > 0 {
                        text.push_str(&format!("走神 {}\n", stopwatch(s.spent(Kind::Drift))));
                    }
                    if let Some(log) = &s.input {
                        let n = log.counts();
                        let parts = metrics::METRICS
                            .into_iter()
                            .map(|m| {
                                let (value, unit) =
                                    metrics::units(n.value(m), m, &self.book.prefs.input);
                                format!(
                                    "{} {}{value} {unit}",
                                    m.label(),
                                    if m == metrics::Metric::Travel && self.book.prefs.input.meters
                                    {
                                        "≈ "
                                    } else {
                                        ""
                                    }
                                )
                            })
                            .collect::<Vec<_>>();
                        text.push_str(&format!("{}\n", parts.join(" · ")));
                    }
                    for note in &s.notes {
                        text.push_str(&format!("\n- {}  {}", clock(note.at), note.text));
                    }
                    if !s.next.is_empty() {
                        text.push_str(&format!("\n下次继续做{}", s.next));
                    }
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    self.say("这次记录已复制");
                }
            }
        }
        if was_working != self.is_working() {
            self.meter.reset_phase();
            counter::working(self.is_working());
            if self.book.prefs.input.enabled
                && self.is_working()
                && let Some(s) = &mut self.book.active
            {
                s.input.get_or_insert_with(metrics::FocusLog::default);
            }
        }
        if persist {
            self.save(both, cx);
            self.tip();
        }
        self.update_bubble(t, cx);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        if e.is_held || self.intent.read(cx).composing() || self.edit.read(cx).composing() {
            return;
        }
        let active = self.book.active.is_some();
        if key == "tab" {
            if mods.shift {
                w.focus_prev(cx);
            } else {
                w.focus_next(cx);
            }
            cx.stop_propagation();
            return;
        }
        let cmd = match key {
            "escape" if self.dialog.is_some() || self.page != Page::Home => Command::Back,
            "escape" if active => Command::Compact,
            "enter"
                if self.dialog.is_some_and(Dialog::has_field)
                    && self.edit.focus_handle(cx).is_focused(w) =>
            {
                Command::Accept
            }
            "enter"
                if self.page == Page::Home
                    && self.dialog.is_none()
                    && !active
                    && (self.focus.is_focused(w) || self.intent.focus_handle(cx).is_focused(w)) =>
            {
                Command::Start
            }
            "k" if mods.control && mods.shift && !mods.alt && self.dialog.is_none() => {
                Command::Stats(StatsAction::Open(Scope::All))
            }
            "n" if mods.control && active && self.dialog.is_none() && self.page != Page::Stats => {
                Command::Open(Dialog::Idea)
            }
            "m" if mods.control && active && self.dialog.is_none() => Command::Compact,
            "h" if mods.control && self.dialog.is_none() => Command::Page(Page::Journal),
            "," if mods.control && self.dialog.is_none() => Command::Page(Page::Settings(0)),
            _ => return,
        };
        cx.stop_propagation();
        self.act(cmd, w, cx);
    }
}
fn popup_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(windows::FLOAT_W as f32), px(windows::FLOAT_H as f32)),
            cx,
        )),
        kind: WindowKind::PopUp,
        show: false,
        focus: false,
        is_resizable: false,
        is_minimizable: false,
        titlebar: Some(TitlebarOptions {
            title: Some("归舟 · 浮窗".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    }
}
fn run() -> anyhow::Result<()> {
    let Some(_instance) = windows::Instance::acquire()? else {
        return Ok(());
    };
    let store = Store::local();
    let (book, notice) = store.load()?;
    let platform = WindowsPlatform::new(false)?;
    Application::with_platform(Rc::new(platform))
        .with_assets(design::Assets)
        .run(move |cx| {
            input::bind(cx);
            let screen = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or_else(|| size(px(1200.), px(800.)));
            let frame = size(
                (screen.width - px(40.)).clamp(px(720.), px(1000.)),
                (screen.height - px(72.)).clamp(px(485.), px(690.)),
            );
            let min = size(px(735.).min(frame.width), px(535.).min(frame.height));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, frame, cx)),
                window_min_size: Some(min),
                titlebar: Some(TitlebarOptions {
                    title: Some(windows::TITLE.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let main = cx.open_window(options, move |w, cx| {
                cx.new(|cx| Home::new(book, store, notice, w, cx))
            });
            cx.spawn(async move |cx| {
                let main = match main.await {
                    Ok(handle) => handle,
                    Err(e) => {
                        windows::report(&format!("无法创建归舟窗口\n{e:#}"));
                        cx.update(|cx| cx.quit());
                        return;
                    }
                };
                let Ok(state) = cx.update(|cx| main.read(cx).map(|home| home.bubble_state.clone()))
                else {
                    return;
                };
                let popup = cx.open_window(cx.update(|cx| popup_options(cx)), move |w, cx| {
                    cx.new(|cx| Bubble::new(main, state, w, cx))
                });
                let popup = popup.await;
                cx.update(|cx| {
                    if let Ok(b) = popup {
                        let _ = b.update(cx, |_, w, cx| {
                            let handle = Handle::from(w);
                            let _ = main.update(cx, move |home, _, _| home.bubble = handle);
                        });
                    }
                    let _ = main.update(cx, |home, _, _| home.bridge.main.show());
                    cx.on_window_closed(move |cx, id| {
                        if id == main.window_id() {
                            cx.quit();
                        }
                    })
                    .detach();
                    cx.activate(true);
                });
            })
            .detach();
        });
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        windows::report(&format!("归舟暂时无法启动\n{error:#}"));
    }
}
