//! A second GPUI window. It observes the same Home entity as the main view and
//! never keeps a second timer. Automatic notices use SWP_NOACTIVATE.
use super::*;
use crate::design::*;
use gpui::{Context, prelude::*, *};

pub struct Bubble {
    main: WindowHandle<Home>,
}

impl Bubble {
    pub fn new(main: WindowHandle<Home>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Ok(entity) = main.entity(cx) {
            cx.observe(&entity, |_, _, cx| cx.notify()).detach();
        }
        w.on_window_should_close(cx, move |_, cx| {
            let _ = main.update(cx, |home, w, cx| home.act(Command::Dismiss, w, cx));
            false
        });
        Self { main }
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
    fn panel(&self, home: &Home) -> Div {
        let b = &Bus::Popup(self.main);
        let running = home.book.active.as_ref();
        let preview = home.preview;
        let hidden = !home.book.prefs.show_task;
        let title = if preview {
            "这是一次提醒预览".to_string()
        } else if hidden {
            "正在专注".to_string()
        } else {
            running
                .map(|s| s.title.clone())
                .unwrap_or_else(|| "归舟".into())
        };
        let phase = running.map(|s| s.phase).unwrap_or(Phase::Work);
        let active = phase == Phase::Work;
        let brew = matches!(phase, Phase::Brew { .. });
        let ready = running.is_some_and(|s| s.ready());
        let tall = home.tall();
        let time = running
            .map(|s| match phase {
                Phase::Brew { seconds } | Phase::Aside { seconds, .. } => {
                    stopwatch(seconds - s.current())
                }
                Phase::Idle | Phase::Away => stopwatch(s.current()),
                _ if s.target > 0 && !s.done() => stopwatch(s.target - s.work()),
                _ => stopwatch(s.work()),
            })
            .unwrap_or_else(|| "00:00".into());
        let status = if preview {
            "要回到手头的事吗？".to_string()
        } else if let Some(p) = home.coach.pending {
            p.reason.into()
        } else if ready {
            "茶好了，趁热出汤".into()
        } else if running.is_some_and(|s| s.aside_due()) {
            "要回到原来的事吗？".into()
        } else if phase == Phase::Idle {
            "刚才在读，还是离开了一会儿？".into()
        } else if home.goal_prompt {
            "目标到了。还想继续吗？".into()
        } else {
            running
                .map(|s| match s.phase {
                    Phase::Brew { .. } => format!("{} · 第 {} 泡", s.tea.label(), s.cycle + 1),
                    Phase::Work if s.target > 0 && !s.done() => "剩余".into(),
                    _ => s.phase_label().into(),
                })
                .unwrap_or_default()
        };
        let quick = if !tall {
            let mut controls = row().gap(px(2.));
            if let Some(s) = running {
                if active {
                    if s.open_pot() {
                        controls = controls.child(Self::quick(
                            b,
                            &format!("泡{} · 第 {} 泡", s.tea.label(), s.cycle + 1),
                            Command::Brew,
                            "cup",
                        ));
                    }
                    controls = controls
                        .child(Self::quick(
                            b,
                            "记一笔",
                            Command::Open(Dialog::Idea),
                            "note",
                        ))
                        .child(Self::quick(b, "暂时离席", Command::Leave, "pause"));
                } else if brew {
                    controls = controls
                        .child(Self::quick(b, "已出汤，继续专注", Command::Pour, "check"))
                        .child(Self::quick(b, "再泡 15 秒", Command::ExtendBrew, "plus"));
                } else if phase != Phase::Idle {
                    controls = controls.child(b.link("继续专注", Command::Resume(false), "play"));
                }
            }
            controls
        } else {
            row()
        };
        let actions = if tall {
            let action = row().w_full().gap(px(7.)).mt(px(10.));
            if home.coach.pending.is_some() || preview {
                action
                    .child(Self::action(b, "回到正事", Command::Drift, true))
                    .child(Self::action(b, "在查资料", Command::Useful, false))
                    .child(Self::action(b, "静默 5 分钟", Command::Snooze, false))
            } else if running.is_some_and(|s| s.aside_due()) {
                action
                    .child(Self::action(b, "回到正事", Command::Resume(false), true))
                    .child(Self::action(b, "再给 5 分钟", Command::ExtendAside, false))
            } else if phase == Phase::Idle {
                action
                    .child(Self::action(b, "回来了", Command::Resume(false), true))
                    .child(Self::action(b, "刚才在读", Command::Resume(true), false))
            } else if ready {
                action
                    .child(Self::action(b, "端茶回来", Command::Pour, true))
                    .child(Self::action(b, "再泡 15 秒", Command::ExtendBrew, false))
            } else {
                action
                    .child(Self::action(b, "继续计时", Command::GoOn, true))
                    .child(Self::action(b, "加 15 分钟", Command::Extend, false))
                    .child(Self::action(
                        b,
                        "收工",
                        Command::Open(Dialog::Finish),
                        false,
                    ))
            }
        } else {
            row()
        };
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
                            .child(bold(title, 14., INK).truncate().flex_1()),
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
                                    txt(time.clone(), 21., TEAL)
                                        .font_family(LATIN)
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                            })
                            .child(
                                txt(status, 12., if tall { OCHRE } else { MUTED })
                                    .whitespace_nowrap(),
                            ),
                    )
                    .child(quick)
                    .when(tall && !preview, |e| {
                        e.child(txt(time, 14., MUTED).font_family(LATIN))
                    }),
            )
            .when(tall, |e| e.child(actions))
    }
}
impl Render for Bubble {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.main.read(cx) {
            Ok(home) => self.panel(home),
            Err(_) => canvas_text(),
        }
    }
}
