//! A non-activating GPUI window. The main view publishes a small, complete
//! snapshot before any native show/resize. Painting never borrows that window.
use super::*;
use crate::design::*;
use gpui::{Context, prelude::*, *};

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
enum Mode {
    #[default]
    Inactive,
    Devices {
        enabled: bool,
    },
    Work,
    Brewing,
    Paused,
    Preview,
    Nudge,
    AsideDue,
    Idle,
    TeaReady,
    Goal,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BubbleState {
    title: SharedString,
    status: SharedString,
    time: SharedString,
    brew: Option<(Tea, u8)>,
    mode: Mode,
}

impl BubbleState {
    pub fn capture(home: &Home) -> Self {
        let running = home.book.active.as_ref();
        let title = if home.preview {
            "这是一次提醒预览".into()
        } else if !home.book.prefs.show_task {
            "正在专注".into()
        } else {
            running.map_or_else(|| "归舟".into(), |s| s.title.clone().into())
        };
        let (mode, status): (Mode, SharedString) = if home.preview {
            (Mode::Preview, "要回到手头的事吗？".into())
        } else if let Some(p) = home.coach.pending {
            (Mode::Nudge, p.reason.into())
        } else if let Some(s) = running {
            match s.phase {
                Phase::Brew { .. } if s.ready() => (Mode::TeaReady, "茶好了，趁热出汤".into()),
                Phase::Aside { .. } if s.aside_due() => {
                    (Mode::AsideDue, "要回到原来的事吗？".into())
                }
                Phase::Idle => (Mode::Idle, "刚才在读，还是离开了一会儿？".into()),
                Phase::Work if home.goal_prompt => (Mode::Goal, "目标到了。还想继续吗？".into()),
                Phase::Brew { .. } => (
                    Mode::Brewing,
                    format!("{} · 第 {} 泡", s.tea.label(), s.cycle + 1).into(),
                ),
                Phase::Work if s.target > 0 && !s.done() => (Mode::Work, "剩余".into()),
                Phase::Work => (Mode::Work, s.phase_label().into()),
                _ => (Mode::Paused, s.phase_label().into()),
            }
        } else {
            (Mode::Inactive, "归舟".into())
        };
        if home.stats.mini
            && matches!(
                mode,
                Mode::Inactive | Mode::Work | Mode::Brewing | Mode::Paused
            )
        {
            let enabled = home.book.prefs.input.enabled && !home.meter.failed;
            let [first, second] = home.float_numbers();
            let title = if home.meter.failed {
                "统计不可用 · 点右下角重试".into()
            } else if !enabled {
                "今日键鼠 · 已暂停".into()
            } else {
                format!(
                    "今日键鼠  ·  {} 键/秒    {} 击/秒",
                    home.meter.speed.keys, home.meter.speed.clicks
                )
                .into()
            };
            return Self {
                title,
                status: second.into(),
                time: first.into(),
                brew: None,
                mode: Mode::Devices { enabled },
            };
        }
        let status = if mode == Mode::Work
            && let Some(log) = running.and_then(|s| s.input.as_ref())
        {
            let total = log.counts();
            if !total.empty() {
                format!("{} · {} 键", status, crate::metrics::short(total.keys)).into()
            } else {
                status
            }
        } else {
            status
        };
        let seconds = running.map_or(0, |s| match s.phase {
            Phase::Brew { seconds } | Phase::Aside { seconds, .. } => seconds - s.current(),
            Phase::Idle | Phase::Away => s.current(),
            _ if s.target > 0 && !s.done() => s.target - s.work(),
            _ => s.work(),
        });
        let brew = running
            .filter(|s| s.open_pot())
            .map(|s| (s.tea, s.cycle + 1));
        Self {
            title,
            status,
            time: stopwatch(seconds).into(),
            brew,
            mode,
        }
    }
    pub fn tall(&self) -> bool {
        matches!(
            self.mode,
            Mode::Preview | Mode::Nudge | Mode::Idle | Mode::AsideDue | Mode::TeaReady | Mode::Goal
        )
    }
}

pub struct Bubble {
    main: WindowHandle<Home>,
    state: Entity<BubbleState>,
}

impl Bubble {
    pub fn new(
        main: WindowHandle<Home>,
        state: Entity<BubbleState>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // WM_SIZE can arrive with GPUI's App already borrowed by the window
        // that showed us. The platform size is then newer than the viewport.
        // Observers run once that transaction has returned both windows.
        cx.observe_in(&state, w, |_, _, window, cx| {
            if window.viewport_size() != window.bounds().size {
                window.bounds_changed(cx);
            }
            cx.notify();
        })
        .detach();
        // Also refresh when the same content reappears without a state change.
        cx.observe_window_visibility(w, |_, visibility, window, cx| {
            if visibility.is_visible() {
                window.bounds_changed(cx);
            }
        })
        .detach();
        w.on_window_should_close(cx, move |_, cx| {
            let _ = main.update(cx, |home, w, cx| home.act(Command::Dismiss, w, cx));
            false
        });
        Self { main, state }
    }
    fn action(b: &Bus, label: &str, cmd: Command, primary: bool) -> Btn {
        b.button(label.to_owned(), cmd)
            .h(px(32.))
            .flex_1()
            .rounded(px(7.))
            .bg(rgb(if primary { TEAL } else { PALE }))
            .hover(move |s| s.bg(rgb(if primary { DARK } else { 0xe0e9df })))
            .focus_visible(move |s| s.bg(rgb(if primary { DARK } else { 0xcfe0d6 })))
            .child(
                txt(label.to_owned(), 12.5, if primary { PAPER } else { TEAL }).whitespace_nowrap(),
            )
    }
    fn quick(b: &Bus, label: &str, cmd: Command, ic: &str) -> Btn {
        b.button(label.to_owned(), cmd)
            .size(px(30.))
            .rounded(px(8.))
            .hover(|s| s.bg(rgb(0xe5ecdf)))
            .tooltip(tooltip(label.to_owned()))
            .child(icon(ic, 17., TEAL))
    }

    fn panel(&self, view: &BubbleState) -> Div {
        let b = &Bus::Popup(self.main);
        let time = view.time.clone();
        let tall = view.tall();
        let mut quick = row().gap(px(2.));
        let mut actions = row().w_full().gap(px(7.)).mt(px(10.));
        match view.mode {
            Mode::Inactive => {}
            Mode::Devices { enabled } => {
                quick = quick
                    .child(Self::quick(
                        b,
                        if enabled {
                            "暂停统计"
                        } else {
                            "继续统计"
                        },
                        Command::Stats(StatsAction::Toggle),
                        if enabled { "pause" } else { "play" },
                    ))
                    .child(Self::quick(
                        b,
                        "键鼠统计",
                        Command::Stats(StatsAction::Open(crate::activity::Scope::All)),
                        "bars",
                    ));
            }
            Mode::Work => {
                if let Some((tea, round)) = view.brew {
                    quick = quick.child(Self::quick(
                        b,
                        &format!("泡{} · 第 {} 泡", tea.label(), round),
                        Command::Brew,
                        "cup",
                    ));
                }
                quick = quick
                    .child(Self::quick(
                        b,
                        "记一笔",
                        Command::Open(Dialog::Idea),
                        "note",
                    ))
                    .child(Self::quick(b, "暂时离席", Command::Leave, "pause"));
            }
            Mode::Brewing => {
                quick = quick
                    .child(Self::quick(b, "已出汤，继续专注", Command::Pour, "check"))
                    .child(Self::quick(b, "再泡 15 秒", Command::ExtendBrew, "plus"));
            }
            Mode::Paused => {
                quick = quick.child(b.link("继续专注", Command::Resume(false), "play"));
            }
            Mode::Preview | Mode::Nudge => {
                actions = actions
                    .child(Self::action(b, "回到正事", Command::Drift, true))
                    .child(Self::action(b, "在查资料", Command::Useful, false))
                    .child(Self::action(b, "静默 5 分钟", Command::Snooze, false));
            }
            Mode::AsideDue => {
                actions = actions
                    .child(Self::action(b, "回到正事", Command::Resume(false), true))
                    .child(Self::action(b, "再给 5 分钟", Command::ExtendAside, false));
            }
            Mode::Idle => {
                actions = actions
                    .child(Self::action(b, "回来了", Command::Resume(false), true))
                    .child(Self::action(b, "刚才在读", Command::Resume(true), false));
            }
            Mode::TeaReady => {
                actions = actions
                    .child(Self::action(b, "端茶回来", Command::Pour, true))
                    .child(Self::action(b, "再泡 15 秒", Command::ExtendBrew, false));
            }
            Mode::Goal => {
                actions = actions
                    .child(Self::action(b, "继续计时", Command::GoOn, true))
                    .child(Self::action(b, "加 15 分钟", Command::Extend, false))
                    .child(Self::action(
                        b,
                        "收工",
                        Command::Open(Dialog::Finish),
                        false,
                    ));
            }
        }
        canvas_text()
            .border_1()
            .border_color(rgb(0xc7d4c6))
            .px(px(14.))
            .py(px(10.))
            .justify_center()
            .child(
                row()
                    .gap(px(6.))
                    .w_full()
                    .child(
                        row()
                            .h(px(31.))
                            .window_control_area(WindowControlArea::Drag)
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(8.))
                            .child(img("mark.svg").size(px(21.)).flex_shrink_0())
                            .child(bold(view.title.clone(), 14., INK).truncate().flex_1()),
                    )
                    .child(Self::quick(b, "展开归舟", Command::Expand, "extend"))
                    .child(Self::quick(b, "隐藏浮窗", Command::Dismiss, "close")),
            )
            .child(
                row()
                    .w_full()
                    .mt(px(3.))
                    .justify_between()
                    .child(
                        row()
                            .h(px(30.))
                            .window_control_area(WindowControlArea::Drag)
                            .gap(px(8.))
                            .flex_1()
                            .when(!tall, |e| {
                                e.child(
                                    txt(
                                        time.clone(),
                                        if matches!(view.mode, Mode::Devices { .. }) {
                                            16.
                                        } else {
                                            21.
                                        },
                                        TEAL,
                                    )
                                    .font_family(LATIN)
                                    .font_weight(FontWeight::SEMIBOLD),
                                )
                            })
                            .child(
                                txt(
                                    view.status.clone(),
                                    if matches!(view.mode, Mode::Devices { .. }) {
                                        15.
                                    } else {
                                        12.
                                    },
                                    if tall { OCHRE } else { MUTED },
                                )
                                .truncate()
                                .min_w(px(0.)),
                            ),
                    )
                    .child(quick)
                    .when(tall && view.mode != Mode::Preview, |e| {
                        e.child(txt(time, 14., MUTED).font_family(LATIN))
                    }),
            )
            .when(tall, |e| e.child(actions))
    }
}
impl Render for Bubble {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.panel(self.state.read(cx))
    }
}
