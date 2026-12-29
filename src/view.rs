use super::*;
use crate::activity::Scope;
use crate::design::*;
use chrono::{Datelike, Weekday};
use gpui::{Context, prelude::*, *};
use session::Session;

pub fn weekday(d: NaiveDate) -> &'static str {
    match d.weekday() {
        Weekday::Mon => "星期一",
        Weekday::Tue => "星期二",
        Weekday::Wed => "星期三",
        Weekday::Thu => "星期四",
        Weekday::Fri => "星期五",
        Weekday::Sat => "星期六",
        Weekday::Sun => "星期日",
    }
}
pub fn day_label(d: NaiveDate) -> String {
    format!("{} 月 {} 日    {}", d.month(), d.day(), weekday(d))
}

pub fn tea_picker(bus: &Bus, tea: Tea, small: bool) -> Div {
    row()
        .w_full()
        .gap(px(11.))
        .children(session::TEAS.into_iter().map(|kind| {
            let active = tea == kind;
            let (color, fill) = match kind {
                Tea::Green => (0x618b74, 0xeef4eb),
                Tea::Black => (0xb76d4b, 0xf9eee5),
                Tea::Water => (0x768f96, 0xeef4f4),
            };
            bus.button(
                format!("{} {}", kind.label(), kind.caption()),
                Command::Select(kind),
            )
            .relative()
            .flex_1()
            .min_w(px(0.))
            .flex_col()
            .h(px(if small { 88. } else { 102. }))
            .rounded(px(13.))
            .gap(px(0.))
            .border_1()
            .border_color(rgb(if active { color } else { LINE }))
            .bg(rgb(if active { fill } else { 0xfdfcf8 }))
            .hover(move |s| s.bg(rgb(fill)).border_color(rgb(color)))
            .child(
                img(kind.art())
                    .w(px(if small { 59. } else { 68. }))
                    .h(px(if small { 41. } else { 47. }))
                    .object_fit(ObjectFit::Contain),
            )
            .child(
                row()
                    .gap(px(6.))
                    .mt(px(2.))
                    .child(bold(kind.label(), 14., if active { INK } else { TEXT }))
                    .child(txt(
                        kind.caption(),
                        11.5,
                        if active { color } else { MUTED },
                    )),
            )
            .when(active, |e| {
                e.child(
                    center()
                        .absolute()
                        .top(px(8.))
                        .right(px(8.))
                        .size(px(15.))
                        .rounded_full()
                        .bg(rgb(color))
                        .child(icon("check", 11., 0xffffff)),
                )
            })
        }))
}

fn artwork(home: &Home, bus: &Bus, width: f32, compact: bool) -> Div {
    let day = home.book.day(date(now()));
    let counters = home.book.input_day(date(now()));
    let enabled = home.book.prefs.input.enabled && !home.meter.failed;
    let n = if day.focus >= 60 {
        format!("{}", day.focus / 60)
    } else if day.focus == 0 {
        "0".into()
    } else {
        format!("{}", day.focus)
    };
    let unit = if (1..60).contains(&day.focus) {
        "秒"
    } else {
        "分钟"
    };
    let pad = if width < 330. { 23. } else { 34. };
    div()
        .relative()
        .h_full()
        .flex_shrink_0()
        .w(px(width))
        .overflow_hidden()
        .bg(rgb(0xefe6d5))
        .child(
            img("river.png")
                .absolute()
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(67.))
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            row()
                .absolute()
                .top(px(pad - 4.))
                .left(px(pad))
                .gap(px(11.))
                .window_control_area(WindowControlArea::Drag)
                .child(img("mark.svg").size(px(36.)))
                .child(heading("归舟", 25.)),
        )
        .when(home.page == Page::Home && home.dialog.is_none(), |e| {
            e.child(
                bus.button("今日键鼠", Command::Stats(StatsAction::Open(Scope::All)))
                    .absolute()
                    .left(px(pad))
                    .top(px(pad + 45.))
                    .h(px(30.))
                    .px(px(10.))
                    .gap(px(7.))
                    .bg(rgba(0xfffbefb5))
                    .rounded_full()
                    .hover(|s| s.bg(rgb(PAPER)))
                    .tooltip(tooltip(if enabled {
                        "今日累计 · 点开查看统计，右键托盘可暂停"
                    } else {
                        "查看键鼠统计"
                    }))
                    .child(dot(if enabled { LEAF } else { RUST }, 6.))
                    .when(enabled, |e| {
                        e.child(txt("今日", 12., TEXT))
                            .child(icon("keyboard", 14., TEAL))
                            .child(
                                txt(crate::metrics::short(counters.keys), 12.5, INK)
                                    .font_family(LATIN),
                            )
                            .child(icon("mouse", 14., TEAL))
                            .child(
                                txt(crate::metrics::short(counters.clicks()), 12.5, INK)
                                    .font_family(LATIN),
                            )
                    })
                    .when(!enabled, |e| {
                        e.child(txt(
                            if home.meter.failed {
                                "键鼠统计不可用"
                            } else {
                                "键鼠统计已暂停"
                            },
                            12.,
                            TEXT,
                        ))
                    }),
            )
        })
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .h(px(if compact { 100. } else { 134. }))
                .w_full()
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0xfff7e700), 0.),
                    linear_color_stop(rgba(0xfff7e79a), 1.),
                )),
        )
        .child(
            bus.button("查看今日记录", Command::Page(Page::Journal))
                .absolute()
                .bottom(px(if compact { 20. } else { 32. }))
                .left(px(pad))
                .flex_col()
                .items_start()
                .gap(px(2.))
                .tooltip(tooltip("查看专注记录"))
                .hover(|h| h.opacity(0.78))
                .child(
                    row()
                        .gap(px(6.))
                        .child(txt("今日专注", 13., INK))
                        .child(icon("next", 12., TEXT)),
                )
                .child(
                    row()
                        .items_baseline()
                        .gap(px(6.))
                        .child(txt(n, 30., INK).font_family("Georgia"))
                        .child(txt(unit, 13., TEXT))
                        .when(day.cups > 0, |e| {
                            e.child(txt(format!("  ·  {} 泡茶", day.cups), 13., TEXT))
                        }),
                ),
        )
}

impl Home {
    fn header(&self, b: &Bus, max: bool, small: bool) -> Div {
        let home = self.page == Page::Home && self.dialog.is_none();
        let active = self.book.active.is_some();
        let left = if small { 22. } else { 34. };
        row()
            .flex_shrink_0()
            .w_full()
            .h(px(if small { 47. } else { 59. }))
            .pl(px(left))
            .pr(px(9.))
            .when(!home, |e| e.child(b.link("返回", Command::Back, "back")))
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .window_control_area(WindowControlArea::Drag),
            )
            .when(home && active, |e| {
                e.child(
                    b.link("记一笔", Command::Open(Dialog::Idea), "note")
                        .tooltip(tooltip("暂存一个念头    Ctrl + N")),
                )
            })
            .when(home, |e| {
                e.child(
                    b.link(
                        "键鼠",
                        Command::Stats(StatsAction::Open(Scope::All)),
                        "keyboard",
                    )
                    .tooltip(tooltip("查看键鼠统计    Ctrl + Shift + K")),
                )
                .child(
                    b.link("回顾", Command::Page(Page::Journal), "history")
                        .tooltip(tooltip("查看记录    Ctrl + H")),
                )
                .child(b.glyph(
                    "设置",
                    Command::Page(Page::Settings(0)),
                    "settings",
                ))
            })
            .child(div().w(px(1.)).h(px(15.)).bg(rgb(LINE)).mx(px(10.)))
            .child(b.glyph("最小化", Command::Minimize, "min"))
            .child(b.glyph(
                if max { "还原" } else { "最大化" },
                Command::Zoom,
                if max { "restore" } else { "maximize" },
            ))
            .child(b.glyph(
                if self.book.prefs.close_to_tray {
                    "收进托盘"
                } else {
                    "关闭"
                },
                self.close_command(),
                "close",
            ))
    }

    fn start_view(&self, b: &Bus, small: bool, w: &Window, cx: &Context<Self>) -> Div {
        let p = &self.book.prefs;
        let focused = self.intent.focus_handle(cx).is_focused(w) && w.is_window_active();
        let last = self.book.history.len().checked_sub(1);
        let next = last
            .and_then(|i| self.book.history.get(i))
            .filter(|s| !s.next.is_empty());
        let gap = if small { 17. } else { 26. };
        let custom = ![0, 25, 45, 60].contains(&p.minutes);
        let carried = self.book.carried(now());
        let suggest = self.book.suggestion(now()).filter(|n| *n != p.minutes);
        let show_next = next.is_some() && self.intent.read(cx).input().trim().is_empty();
        col()
            .w_full()
            .child(
                row()
                    .gap(px(10.))
                    .child(div().w(px(19.)).h(px(2.)).rounded_full().bg(rgb(0xc6754c)))
                    .child(txt(day_label(date(now())), 13., MUTED)),
            )
            .child(
                heading("此刻，想做什么？", if small { 29. } else { 34. }).mt(px(if small {
                    5.
                } else {
                    9.
                })),
            )
            .child(
                row()
                    .mt(px(if small { 10. } else { 18. }))
                    .pb(px(8.))
                    .gap(px(10.))
                    .w_full()
                    .border_b_1()
                    .border_color(rgb(if focused { LEAF } else { 0xc9cfc3 }))
                    .child(div().flex_1().min_w(px(0.)).child(self.intent.clone()))
                    .child(icon("edit", 17., FAINT)),
            )
            .when(show_next, |e| {
                let name = &next.unwrap().next;
                e.child(
                    b.button("继续上次留下的事", Command::FromNext(last.unwrap()))
                        .mt(px(8.))
                        .justify_start()
                        .h(px(23.))
                        .hover(|s| s.bg(rgb(MIST)))
                        .child(icon("history", 14., LEAF))
                        .child(
                            txt(format!("上次留给自己    {name}"), 12.5, TEAL)
                                .truncate()
                                .flex_1(),
                        ),
                )
            })
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .mt(px(if show_next { gap * 0.55 } else { gap }))
                    .mb(px(10.))
                    .child(label("clock", "专注时长"))
                    .when_some(suggest, |e, n| {
                        e.child(
                            b.link(
                                &format!("按最近节奏，试试 {n} 分钟"),
                                Command::Length(n),
                                "leaf",
                            )
                            .h(px(22.))
                            .tooltip(tooltip("按近期相似时段的连续专注时长估算，点击采用")),
                        )
                    })
                    .when(suggest.is_none(), |e| {
                        e.child(txt(
                            if p.minutes == 0 {
                                "正向计时"
                            } else {
                                "到点轻提醒，仍可继续"
                            },
                            12.,
                            MUTED,
                        ))
                    }),
            )
            .child(
                strip()
                    .children([0, 25, 45, 60].into_iter().map(|m| {
                        let title = if m == 0 {
                            "不限时".into()
                        } else {
                            format!("{m} 分")
                        };
                        b.option(&title, Command::Length(m), p.minutes == m)
                    }))
                    .child(
                        b.option(
                            &if custom {
                                format!("{} 分", p.minutes)
                            } else {
                                "自定".into()
                            },
                            Command::Open(Dialog::Minutes),
                            custom,
                        )
                        .child(icon("down", 12., MUTED))
                        .gap(px(3.)),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .mt(px(gap - 2.))
                    .mb(px(8.))
                    .child(label("cup", "今天喝什么"))
                    .when(carried > 0, |e| {
                        e.child(txt(format!("接着泡第 {} 泡", carried + 1), 12., LEAF))
                    })
                    .child(
                        b.link("冲泡时间", Command::Page(Page::Settings(1)), "")
                            .gap(px(3.))
                            .child(icon("next", 12., LEAF)),
                    ),
            )
            .child(tea_picker(b, p.tea, small))
            .child(
                b.solid("开始专注", Command::Start, "right")
                    .w_full()
                    .rounded(px(12.))
                    .gap(px(13.))
                    .h(px(if small { 48. } else { 54. }))
                    .relative()
                    .mt(px(gap + 3.))
                    .child(
                        div()
                            .absolute()
                            .right(px(18.))
                            .child(icon("enter", 16., 0xc3d6cd)),
                    )
                    .tooltip(tooltip("按 Enter 开始")),
            )
            .child(
                row()
                    .w_full()
                    .mt(px(12.))
                    .gap(px(5.))
                    .child(
                        b.button("走神提醒说明", Command::Open(Dialog::Guide))
                            .h(px(30.))
                            .gap(px(6.))
                            .hover(|s| s.bg(rgb(PALE)))
                            .child(icon("compass", 15., TEAL))
                            .child(txt("走神提醒", 12.5, TEXT))
                            .child(icon("info", 13., FAINT)),
                    )
                    .child(div().flex_1())
                    .child(txt(
                        if p.watch {
                            "仅在本机分析前台窗口标题"
                        } else {
                            "已关闭，不读取窗口标题"
                        },
                        12.,
                        MUTED,
                    ))
                    .child(
                        b.button("开关走神提醒", Command::Watch)
                            .ml(px(4.))
                            .h(px(30.))
                            .child(stepper(p.watch)),
                    ),
            )
    }

    fn tea_box(&self, s: &Session, b: &Bus, small: bool) -> Div {
        let tea = s.tea;
        let brewing = matches!(s.phase, Phase::Brew { .. });
        let available = s.open_pot();
        let secs = self.book.prefs.steep(tea, s.cycle);
        let round = s.cycle + 1;
        let dark = match tea {
            Tea::Green => TEAL,
            Tea::Black => 0x994f36,
            Tea::Water => 0x496571,
        };
        let wash = match tea {
            Tea::Green => 0xeef2e9,
            Tea::Black => 0xf8eee4,
            Tea::Water => 0xeef1ef,
        };
        let status = if tea == Tea::Water {
            "喝口水，松松肩".into()
        } else if !available {
            "这一壶泡完了".into()
        } else if brewing {
            format!("第 {round} 泡   ·   共 {} 泡", tea.rounds())
        } else {
            format!("第 {round} 泡   ·   {secs} 秒")
        };
        let cup_size = if small { 62. } else { 76. };
        row()
            .w_full()
            .px(px(if small { 13. } else { 17. }))
            .h(px(if small { 84. } else { 98. }))
            .rounded(px(15.))
            .bg(rgb(wash))
            .gap(px(12.))
            .child(
                img(tea.art())
                    .w(px(cup_size))
                    .h(px(cup_size * 0.7))
                    .object_fit(ObjectFit::Contain),
            )
            .child(
                col()
                    .flex_1()
                    .gap(px(3.))
                    .child(
                        row()
                            .gap(px(11.))
                            .child(bold(tea.label(), 16., dark))
                            .child(row().gap(px(5.)).children((0..tea.rounds()).map(|i| {
                                div()
                                    .rounded_full()
                                    .size(px(8.))
                                    .border_1()
                                    .border_color(rgb(dark))
                                    .when(i < s.cycle || (brewing && i == s.cycle), |e| {
                                        e.bg(rgb(dark))
                                    })
                            }))),
                    )
                    .child(txt(status, 12.5, MUTED)),
            )
            .when(!brewing, |e| {
                e.when(available, |e| {
                    e.child(
                        b.button("泡茶", Command::Brew)
                            .bg(rgb(PAPER))
                            .h(px(36.))
                            .px(px(16.))
                            .border_1()
                            .border_color(rgb(0xd6dfd1))
                            .hover(|s| s.bg(rgb(0xffffff)).border_color(rgb(dark)))
                            .child(bold("泡茶", 14., dark)),
                    )
                })
                .when(!available, |e| {
                    e.child(b.link(
                        if tea == Tea::Water {
                            "换茶"
                        } else {
                            "换一壶"
                        },
                        Command::Open(Dialog::Pot),
                        "",
                    ))
                })
                .when(available, |e| {
                    e.child(
                        b.glyph("换一壶或换茶", Command::Open(Dialog::Pot), "more")
                            .w(px(23.)),
                    )
                })
            })
            .when(brewing, |e| {
                e.child(b.link("再泡 15 秒", Command::ExtendBrew, "plus"))
            })
    }
    fn prompt_box(&self, b: &Bus) -> Div {
        let title = self
            .coach
            .pending
            .map_or("还在做原来的事吗？", |p| p.reason);
        col()
            .p(px(17.))
            .rounded(px(13.))
            .bg(rgb(0xf7eee1))
            .gap(px(11.))
            .child(
                row()
                    .gap(px(9.))
                    .child(icon("compass", 18., RUST))
                    .child(bold(title, 15., INK)),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(b.solid("回到正事", Command::Drift, "").h(px(35.)))
                    .child(b.light("在查资料", Command::Useful, "").h(px(35.)))
                    .child(b.link("静默 5 分钟", Command::Snooze, "")),
            )
    }

    fn work_view(&self, b: &Bus, s: &Session, small: bool) -> Div {
        let work = s.work();
        let gap = if small { 17. } else { 27. };
        let tea = matches!(s.phase, Phase::Brew { .. });
        let aside = matches!(s.phase, Phase::Aside { .. });
        let go = s.phase == Phase::Work;
        let (display, caption) = match s.phase {
            Phase::Work if s.target == 0 => (stopwatch(work), "已专注 · 不限时".to_string()),
            Phase::Work if s.done() => (
                stopwatch(work),
                format!("已越过 {} 分钟的目标", s.target / 60),
            ),
            Phase::Work => (
                stopwatch(s.target - work),
                format!("还剩这些时间   ·   已专注 {}", stopwatch(work)),
            ),
            Phase::Brew { seconds } if !s.ready() => (
                stopwatch(seconds - s.current()),
                format!("等茶出汤   ·   已专注 {}", stopwatch(work)),
            ),
            Phase::Brew { .. } => (
                "该出汤了".into(),
                format!("趁热喝一口   ·   已专注 {}", stopwatch(work)),
            ),
            Phase::Aside { seconds, .. } => (
                stopwatch(seconds - s.current()),
                format!("顺手做的时间另计   ·   已专注 {}", stopwatch(work)),
            ),
            Phase::Away | Phase::Idle => (
                stopwatch(s.current()),
                format!("离开这段时间不计入专注   ·   已专注 {}", stopwatch(work)),
            ),
            Phase::Reopen => (stopwatch(work), "这是上次保存的专注时长".to_string()),
        };
        let pct = match s.phase {
            Phase::Work if s.target > 0 => Some(work as f32 / s.target as f32),
            Phase::Brew { seconds } => Some(s.current() as f32 / seconds.max(1) as f32),
            Phase::Aside { seconds, .. } => Some(s.current() as f32 / seconds.max(1) as f32),
            _ => None,
        };
        let prompt = self.coach.pending.is_some() && go;
        let goal = self.goal_prompt && go && !prompt;
        let large = if display.len() > 7 {
            56.
        } else if small {
            64.
        } else {
            78.
        };
        let status_color = if go { TEAL } else { OCHRE };
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(row().gap(px(8.)).child(dot(status_color, 8.)).child(bold(
                        s.phase_label(),
                        14.,
                        status_color,
                    )))
                    .child(b.glyph("修改这件事", Command::Open(Dialog::Rename), "edit")),
            )
            .child(
                heading(s.title.clone(), if small { 25. } else { 29. })
                    .mt(px(6.))
                    .line_clamp(2)
                    .overflow_hidden()
                    .id("full-goal")
                    .tooltip(tooltip(s.title.clone())),
            )
            .child(
                txt(
                    display,
                    if s.ready() {
                        if small { 39. } else { 48. }
                    } else {
                        large
                    },
                    INK,
                )
                .font_family(if s.ready() { SERIF } else { LATIN })
                .font_weight(if s.ready() {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::LIGHT
                })
                .line_height(px(large * 1.23))
                .mt(px(gap * 0.65)),
            )
            .child(
                row()
                    .mt(px(3.))
                    .w_full()
                    .justify_between()
                    .child(txt(caption, 13., MUTED).flex_1().min_w(px(0.)).truncate())
                    .when_some(s.input.as_ref(), |e, log| {
                        e.child(
                            b.link(
                                &crate::activity::run_label(&log.counts()),
                                Command::Stats(StatsAction::Open(Scope::Live)),
                                "keyboard",
                            )
                            .tooltip(tooltip("本轮有效专注期间的键鼠活动"))
                            .h(px(25.))
                            .child(icon("next", 12., LEAF)),
                        )
                    }),
            )
            .when_some(pct, |e, f| {
                e.child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(rgb(LINE))
                        .mt(px(14.))
                        .child(
                            div()
                                .rounded_full()
                                .h_full()
                                .w(relative(f.clamp(0., 1.)))
                                .bg(rgb(if tea { 0xbb7851 } else { LEAF })),
                        ),
                )
            })
            .child(div().w_full().mt(px(gap + 3.)).child(if prompt {
                self.prompt_box(b)
            } else if goal {
                col()
                    .rounded(px(13.))
                    .bg(rgb(MIST))
                    .gap(px(8.))
                    .p(px(14.))
                    .child(bold("时间到了。还在状态里，就接着做。", 14., TEAL))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(b.light("再来 15 分钟", Command::Extend, "plus").h(px(35.)))
                            .child(b.link("继续计时", Command::GoOn, "right")),
                    )
            } else if aside {
                col()
                    .rounded(px(14.))
                    .bg(rgb(0xeceff3))
                    .p(px(16.))
                    .gap(px(7.))
                    .child(txt(
                        if s.aside_due() {
                            "这件事告一段落了吗？"
                        } else {
                            "正在顺手做"
                        },
                        13.,
                        MUTED,
                    ))
                    .child(
                        bold(s.aside_title().unwrap_or("另一件事").to_owned(), 16., INK)
                            .line_clamp(2),
                    )
            } else if go || tea {
                self.tea_box(s, b, small)
            } else {
                col()
                    .rounded(px(14.))
                    .bg(rgb(PALE))
                    .p(px(18.))
                    .gap(px(6.))
                    .child(bold(
                        match s.phase {
                            Phase::Idle => "刚才在读东西，还是离开了一会儿？",
                            Phase::Reopen => "上次的专注已暂停。",
                            _ => "去走走，回来再继续。",
                        },
                        15.,
                        TEXT,
                    ))
                    .child(txt(
                        match s.phase {
                            Phase::Idle => "选「刚才在读」，这段时间会计回专注。",
                            Phase::Reopen => "关闭软件期间没有计时，接着做就好。",
                            _ => "不设倒计时，手头的事替你留在这里。",
                        },
                        13.,
                        MUTED,
                    ))
            }))
            .child(
                row()
                    .w_full()
                    .gap(px(11.))
                    .mt(px(gap))
                    .when(go, |e| {
                        e.child(
                            b.solid("收进浮窗", Command::Compact, "mini")
                                .flex_1()
                                .tooltip(tooltip("浮窗置顶    Ctrl + M")),
                        )
                        .child(b.light("离席", Command::Leave, "pause").h(px(48.)))
                    })
                    .when(tea, |e| {
                        e.child(
                            b.solid(
                                if s.ready() {
                                    "端茶回来"
                                } else {
                                    "已出汤"
                                },
                                Command::Pour,
                                "check",
                            )
                            .flex_1(),
                        )
                        .child(b.light("取消冲泡", Command::CancelBrew, "").h(px(48.)))
                    })
                    .when(aside, |e| {
                        e.child(b.solid("回到正事", Command::Resume(false), "play").flex_1())
                            .child(
                                b.light("加 5 分钟", Command::ExtendAside, "plus")
                                    .h(px(48.)),
                            )
                    })
                    .when(!go && !tea && !aside, |e| {
                        e.child(
                            b.solid(
                                if s.phase == Phase::Idle {
                                    "回来了"
                                } else {
                                    "继续专注"
                                },
                                Command::Resume(false),
                                "play",
                            )
                            .flex_1(),
                        )
                        .when(s.phase == Phase::Idle, |e| {
                            e.child(b.light("刚才在读", Command::Resume(true), "").h(px(48.)))
                        })
                    })
                    .child(
                        b.light("收工", Command::Open(Dialog::Finish), "flag")
                            .h(px(48.)),
                    ),
            )
            .child(
                row()
                    .mt(px(14.))
                    .justify_between()
                    .child(b.link(
                        &if s.notes.is_empty() {
                            "暂存念头".into()
                        } else {
                            format!("已记 {} 条", s.notes.len())
                        },
                        Command::Open(Dialog::Idea),
                        "note",
                    ))
                    .when(go, |e| {
                        e.child(txt(
                            if self.bridge.hotkey {
                                "Ctrl + Alt + G   切换浮窗"
                            } else {
                                "Esc   收进浮窗"
                            },
                            12.,
                            MUTED,
                        ))
                    })
                    .when(!go, |e| {
                        e.child(b.link("收进浮窗", Command::Compact, "mini"))
                    }),
            )
    }
}

impl Render for Home {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bus = Bus::Local(cx.weak_entity());
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let small = height < 635. || width < 860.;
        let analytics = self.page == Page::Stats && self.dialog.is_none();
        let art_width = (height * 0.645)
            .min(width * 0.46)
            .min(width - if width < 840. { 445. } else { 493. })
            .max(186.);
        let margin = if analytics {
            if width < 840. { 22. } else { 39. }
        } else if width - art_width >= 535. {
            52.
        } else if width - art_width >= 485. {
            35.
        } else {
            25.
        };
        let panel = if self.dialog.is_some() {
            self.dialog_view(&bus, small, cx)
        } else {
            match self.page {
                Page::Home => match self.book.active.as_ref() {
                    Some(s) => self.work_view(&bus, s, small),
                    None => self.start_view(&bus, small, w, cx),
                },
                Page::Journal => self.journal(&bus, small),
                Page::Stats => self.dashboard(&bus, (width - 2. * margin).min(960.), height),
                Page::Settings(tab) => self.settings(&bus, tab, small),
                Page::Entry(i) | Page::Receipt(i) => self.entry(&bus, i, small),
            }
        };
        let centered = self.page == Page::Home
            || self.dialog.is_some()
            || matches!(self.page, Page::Receipt(_));
        canvas_text()
            .relative()
            .flex_row()
            .overflow_hidden()
            .track_focus(&self.focus)
            .id("stillboat")
            .role(Role::Application)
            .aria_label("归舟")
            .on_key_down(cx.listener(Self::key))
            .when(!analytics, |e| {
                e.child(artwork(self, &bus, art_width, small))
            })
            .child(
                col()
                    .h_full()
                    .min_w(px(0.))
                    .flex_1()
                    .child(if analytics {
                        self.stats_header(&bus, w.is_maximized(), small)
                    } else {
                        self.header(&bus, w.is_maximized(), small)
                    })
                    .child(
                        div()
                            .id("scroll-content")
                            .track_scroll(&self.scroll)
                            .flex_1()
                            .min_h(px(0.))
                            .w_full()
                            .overflow_y_scroll()
                            .child(
                                col()
                                    .min_h_full()
                                    .w_full()
                                    .items_center()
                                    .px(px(margin))
                                    .pt(px(if analytics {
                                        8.
                                    } else if small {
                                        9.
                                    } else {
                                        14.
                                    }))
                                    .pb(px(if analytics {
                                        12.
                                    } else if small {
                                        19.
                                    } else {
                                        36.
                                    }))
                                    .when(centered, |e| e.justify_center())
                                    .child(
                                        div()
                                            .w_full()
                                            .max_w(px(if analytics { 960. } else { 538. }))
                                            .flex_shrink_0()
                                            .child(panel),
                                    ),
                            ),
                    ),
            )
            .when(self.save_error, |e| {
                e.child(
                    txt("保存失败，请检查磁盘空间与数据目录权限。", 13., PAPER)
                        .absolute()
                        .bottom(px(8.))
                        .right(px(16.))
                        .px(px(14.))
                        .py(px(8.))
                        .rounded(px(8.))
                        .bg(rgb(RUST)),
                )
            })
            .when_some(
                self.toast.as_ref().filter(|_| !self.save_error),
                |e, (message, _)| {
                    e.child(
                        txt(message.clone(), 13., PAPER)
                            .absolute()
                            .bottom(px(13.))
                            .right(px(22.))
                            .px(px(15.))
                            .py(px(8.))
                            .rounded(px(9.))
                            .bg(rgb(INK))
                            .shadow_md(),
                    )
                },
            )
    }
}
