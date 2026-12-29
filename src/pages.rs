use super::*;
use crate::activity::Scope;
use crate::{
    design::*,
    view::{day_label, tea_picker},
};
use chrono::Datelike;
use gpui::{Context, prelude::*, *};
use session::Session;

fn meta(head: &str, hint: &str) -> Div {
    col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(bold(head.to_string(), 14., TEXT))
        .when(!hint.is_empty(), |e| {
            e.child(txt(hint.to_owned(), 12., MUTED))
        })
}
fn toggle(bus: &Bus, head: &str, tip: &str, cmd: Command, on: bool) -> Btn {
    bus.button(head.to_owned(), cmd)
        .w_full()
        .justify_between()
        .gap(px(12.))
        .py(px(8.))
        .hover(|s| s.bg(rgb(PALE)))
        .child(meta(head, tip))
        .child(stepper(on))
}
fn stats(s: &Session) -> Div {
    let work = s.work();
    let mut totals = vec![
        ("专注", stopwatch(work), TEAL),
        ("茶歇", stopwatch(s.spent(Kind::Tea)), OCHRE),
        ("离席", stopwatch(s.spent(Kind::Away)), MUTED),
    ];
    if s.spent(Kind::Drift) > 0 {
        totals.push(("走神", stopwatch(s.spent(Kind::Drift)), RUST));
    }
    if s.spent(Kind::Aside) > 0 {
        totals.push(("顺手做", stopwatch(s.spent(Kind::Aside)), 0x62728f));
    }
    let number_size = if totals.len() >= 5 {
        15.
    } else if totals.len() == 4 {
        18.
    } else {
        20.
    };
    row()
        .w_full()
        .gap(px(9.))
        .children(totals.into_iter().map(|(k, value, color)| {
            col().flex_1().gap(px(3.)).child(txt(k, 12., MUTED)).child(
                txt(value, number_size, color)
                    .font_family(LATIN)
                    .font_weight(FontWeight::SEMIBOLD),
            )
        }))
}
fn timeline(s: &Session, height: f32) -> Div {
    let mut chunks = Vec::<(Kind, Sec)>::new();
    for span in &s.spans {
        if span.len() > 0 {
            chunks.push((span.kind, span.len()));
        }
    }
    let sum = chunks.iter().map(|(_, n)| *n).sum::<Sec>().max(1);
    row()
        .h(px(height))
        .w_full()
        .flex_shrink_0()
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(PALE))
        .children(chunks.iter().map(|(k, n)| {
            let fill = match k {
                Kind::Work => 0x538573,
                Kind::Tea => 0xd19b60,
                Kind::Away => 0xc3ccc4,
                Kind::Drift => 0xc6674d,
                Kind::Aside => 0x8593af,
            };
            div()
                .h_full()
                .w(relative(*n as f32 / sum as f32))
                .bg(rgb(fill))
        }))
}
fn explain(title: &str, body: &str, ic: &str) -> Div {
    row()
        .items_start()
        .gap(px(15.))
        .child(
            center()
                .size(px(32.))
                .rounded_full()
                .bg(rgb(MIST))
                .child(icon(ic, 17., TEAL)),
        )
        .child(
            col()
                .flex_1()
                .gap(px(5.))
                .child(bold(title.to_owned(), 15., TEXT))
                .child(txt(body.to_owned(), 13., MUTED)),
        )
}

impl Home {
    pub fn settings(&self, b: &Bus, tab: u8, small: bool) -> Div {
        let p = &self.book.prefs;
        let gap = if small { 10. } else { 16. };
        let mut body = col()
            .gap(px(gap))
            .w_full()
            .child(heading("设置", 28.))
            .child(
                strip().children(
                    ["提醒与隐私", "冲泡时间", "使用习惯"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| {
                            b.option(name, Command::Page(Page::Settings(i as u8)), tab == i as u8)
                        }),
                ),
            );
        match tab {
            0 => {
                body=body.child(toggle(b,"走神提醒","只在专注时，本机分析前台应用名和窗口标题。",Command::Watch,p.watch))
                    .child(row().justify_between().child(meta("键鼠统计",
                        if self.meter.failed{"暂时不可用，可在偏好里重试。"}else if p.input.enabled{"正在本机累计键鼠活动，不保存输入文字。"}else{"已暂停，历史统计仍保留。"}))
                        .child(b.link("键鼠偏好",Command::Stats(StatsAction::Preferences),"keyboard")))
                    .child(col().gap(px(8.)).child(row().justify_between().child(bold("提醒频率",14.,TEXT))
                        .child(b.link("预览提醒",Command::Preview,"bell")))
                        .child(strip().children(["轻柔","适中","及时"].into_iter().enumerate().map(|(i,text)|b.option(text,Command::Sensitivity(i),p.sensitivity==i)))))
                    .child(col().gap(px(9.)).child(meta("自动识别离席","持续无键鼠操作时暂停。阅读时间可以在回来后补记。"))
                        .child(strip().children([(0,"关闭"),(180,"3 分钟"),(300,"5 分钟"),(600,"10 分钟")].into_iter().map(|(n,text)|b.option(text,Command::AutoIdle(n),p.idle_after==n)))))
                    .child(line())
                    .child(col().gap(px(6.)).child(row().justify_between().child(bold("本机学习",14.,TEXT))
                        .child(b.link("了解判断方式",Command::Open(Dialog::Guide),"info")))
                        .child(txt(format!("收到 {} 次反馈。只保存分类计数，不保存窗口标题、应用名或网址。不截屏，不记录按键内容。",self.book.learning.feedback),12.5,MUTED))
                        .child(row().justify_between().child(b.link("重置学习",Command::Open(Dialog::Forget),"history"))
                          .child(b.link("打开数据文件夹",Command::Reveal,"folder"))));
            }
            1 => {
                for tea in [Tea::Green, Tea::Black] {
                    body = body.child(
                        col()
                            .gap(px(6.))
                            .child(
                                row()
                                    .gap(px(9.))
                                    .child(
                                        img(tea.art())
                                            .w(px(52.))
                                            .h(px(36.))
                                            .object_fit(ObjectFit::Contain),
                                    )
                                    .child(bold(tea.label(), 16., TEXT))
                                    .child(txt(tea.caption(), 13., MUTED)),
                            )
                            .child(row().w_full().gap(px(8.)).children((0..tea.rounds()).map(
                                |i| {
                                    let key = i as usize;
                                    let sec = p.steep(tea, i);
                                    col()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .items_center()
                                        .py(px(8.))
                                        .rounded(px(11.))
                                        .bg(rgb(PALE))
                                        .gap(px(5.))
                                        .child(txt(format!("第 {} 泡", i + 1), 12., MUTED))
                                        .child(
                                            row()
                                                .gap(px(4.))
                                                .child(
                                                    b.button(
                                                        format!(
                                                            "{}第{}泡减少 5 秒",
                                                            tea.label(),
                                                            i + 1
                                                        ),
                                                        Command::Recipe(tea, key, -5),
                                                    )
                                                    .size(px(22.))
                                                    .bg(rgb(PAPER))
                                                    .hover(|s| s.bg(rgb(0xd8e6d9)))
                                                    .rounded_full()
                                                    .child(icon("min", 14., TEAL)),
                                                )
                                                .child(
                                                    bold(format!("{sec}s"), 13., INK)
                                                        .font_family(LATIN),
                                                )
                                                .child(
                                                    b.button(
                                                        format!(
                                                            "{}第{}泡增加 5 秒",
                                                            tea.label(),
                                                            i + 1
                                                        ),
                                                        Command::Recipe(tea, key, 5),
                                                    )
                                                    .size(px(22.))
                                                    .bg(rgb(PAPER))
                                                    .hover(|s| s.bg(rgb(0xd8e6d9)))
                                                    .rounded_full()
                                                    .child(icon("plus", 14., TEAL)),
                                                ),
                                        )
                                },
                            ))),
                    );
                }
                body=body.child(txt("每次调整 5 秒，从下一次冲泡起生效。当前这一泡可以提前出汤，也能临时续 15 秒。",12.5,MUTED))
                    .child(line()).child(row().justify_between()
                        .child(b.link("恢复默认时间",Command::ResetRecipe,"history"))
                        .child(b.solid("完成",Command::Back,"check").h(px(38.))));
            }
            _ => {
                body=body.child(col().gap(px(3.))
                    .child(toggle(b,"关闭时收进托盘",
                        if p.close_to_tray {"点 × 后继续计时。右键托盘图标可保存并退出。"}
                        else {"专注中关闭会询问，空闲时关闭直接退出。"},
                        Command::ToggleCloseToTray,p.close_to_tray))
                    .child(toggle(b,"开始后自动收进浮窗","把手头这件事留在屏幕一角，浮窗可拖动。",Command::AutoFloat,p.auto_float))
                    .child(toggle(b,"浮窗显示任务内容","共享屏幕时可以关闭。",Command::ShowTask,p.show_task))
                    .child(toggle(b,"全局快捷键",if p.hotkey&&!self.bridge.hotkey{"快捷键被占用，可用任务栏或托盘打开。"}else{"Ctrl + Alt + G    切换浮窗和主窗口"},Command::Shortcut,p.hotkey))
                    .child(toggle(b,"提示音","出汤、顺手做完或目标达成时，响一次系统提示音。",Command::Sound,p.sound)))
                    .child(row().justify_between().child(b.link("试听提示音",Command::PlaySound,"bell"))
                        .child(b.link("使用说明",Command::Open(Dialog::Guide),"info")))
                    .child(line())
                    .child(row().justify_between().child(txt(concat!("归舟   ·   Stillboat    ",env!("CARGO_PKG_VERSION")),13.,MUTED))
                        .when(self.book.active.is_none(),|e|e.child(b.link("清除历史",Command::Open(Dialog::Clear),"trash")))
                        .when(self.book.active.is_some(),|e|e.child(txt("收工后可以清除历史",12.,MUTED))))
                    .child(txt("任务、念头和历史以本地明文保存，不上传。退出时保存进度，再打开时会等待你确认继续。",12.,MUTED));
            }
        }
        body
    }

    pub fn dialog_view(&self, b: &Bus, small: bool, _cx: &Context<Self>) -> Div {
        let dialog = self.dialog.unwrap();
        let s = self.book.active.as_ref();
        let p = &self.book.prefs;
        let gap = if small { 15. } else { 22. };
        let input = || {
            row()
                .w_full()
                .border_1()
                .border_color(rgb(0x9fb9a5))
                .rounded(px(10.))
                .bg(rgb(0xfffefa))
                .p(px(12.))
                .gap(px(10.))
                .child(div().flex_1().min_w(px(0.)).child(self.edit.clone()))
        };
        let buttons = |title: &str| {
            row()
                .gap(px(10.))
                .child(b.light("取消", Command::Back, "").h(px(48.)))
                .child(b.solid(title, Command::Accept, "check").flex_1())
        };
        let mut body = col().gap(px(gap)).w_full();
        match dialog {
            Dialog::Minutes => {
                body = body
                    .child(heading("想留多长时间？", 28.))
                    .child(txt(
                        "1 到 480 分钟。到点时提醒一次，专注可以继续。",
                        14.,
                        MUTED,
                    ))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(b.glyph("减 5 分钟", Command::Adjust(-5), "min"))
                            .child(input().flex_1().child(txt("分钟", 14., MUTED)))
                            .child(b.glyph("加 5 分钟", Command::Adjust(5), "plus")),
                    )
                    .child(buttons("设定时长"));
            }
            Dialog::Pot => {
                body = body
                    .child(heading("换一壶茶", 28.))
                    .child(txt(
                        "选中的茶会从第一泡重新开始，已经喝过的仍留在记录里。",
                        14.,
                        MUTED,
                    ))
                    .child(tea_picker(b, s.map(|s| s.tea).unwrap_or(p.tea), small))
                    .child(b.light("保留现在这壶", Command::Back, "back"));
            }
            Dialog::Idea => {
                let can_do = s.is_some_and(|s| s.phase == Phase::Work);
                body=body.child(heading("突然想起一件事",28.))
                    .child(txt(if can_do{"可以先记下，也可以现在处理。选「现在做」会暂停原来的专注，5 分钟后提醒你回来。"}
                    else {"先记在这里。收工时，点任意一条就能带到下一轮。"},13.5,MUTED))
                    .child(input()).child(row().gap(px(12.))
                        .when(can_do,|e|e.child(b.light("现在做 5 分钟",Command::DoNow,"clock").h(px(48.))))
                        .child(b.solid("记下并返回",Command::Accept,"check").flex_1()));
                if let Some(s) = s
                    && !s.notes.is_empty()
                {
                    body = body
                        .child(line())
                        .child(bold(format!("这次记下了 {} 条", s.notes.len()), 13., MUTED))
                        .children(s.notes.iter().rev().map(|n| {
                            row()
                                .items_start()
                                .gap(px(14.))
                                .child(txt(clock(n.at), 13., FAINT))
                                .child(txt(n.text.clone(), 14., TEXT).flex_1())
                        }));
                }
            }
            Dialog::Rename => {
                body = body
                    .child(heading("重新写下这件事", 28.))
                    .child(txt("专注和茶歇的时间都会保留。", 14., MUTED))
                    .child(input())
                    .child(buttons("保存"));
            }
            Dialog::Finish => {
                body = body.child(heading("这次，先到这里。", 30.));
                if let Some(s) = s {
                    body = body
                        .child(txt(s.title.clone(), 16., TEXT).line_clamp(2))
                        .child(stats(s))
                        .child(timeline(s, 7.))
                        .child(txt(
                            format!(
                                "喝了 {} 泡茶，记下 {} 条念头。{}",
                                s.cups.len(),
                                s.notes.len(),
                                if matches!(s.phase, Phase::Brew { .. }) {
                                    "当前未出汤的一泡不计入。"
                                } else {
                                    ""
                                }
                            ),
                            13.,
                            MUTED,
                        ));
                }
                body = body.child(input()).child(
                    row()
                        .gap(px(11.))
                        .child(b.light("再做一会", Command::Back, "").h(px(48.)))
                        .child(b.solid("收工并保存", Command::Accept, "check").flex_1()),
                );
            }
            Dialog::Guide => {
                body=body.child(heading("把心思带回来",28.))
                    .child(explain("写具体一点，更容易认出相关内容","归舟在专注时会在本机读前台应用名和标题，结合任务词、停留时长和切换节奏，估计你是否走远了。可以随时关闭。","compass"))
                    .child(explain("由你判断是否走神","选「在查资料」，本轮不再提醒这个页面。选「回到正事」，把刚才疑似走神的时间单列，并尝试唤回工作窗口。归舟不会切换浏览器标签或拦截网站。","history"))
                    .child(explain("喝茶、离席，都可以慢慢来","点泡茶开始计时，出汤后回来继续。Ctrl + N 暂存念头，Ctrl + Alt + G 切换浮窗。数据保存在本机，可在设置里管理。","cup"))
                    .child(row().gap(px(10.)).child(b.light("预览提醒",Command::Preview,"bell"))
                        .child(b.solid("知道了",Command::Back,"check").flex_1()));
            }
            Dialog::Exit => {
                body = body
                    .child(heading("要把归舟收起来吗？", 28.))
                    .child(txt(
                        if self.bridge.tray {
                            "收进托盘后，计时与提醒继续。退出会暂停这次专注，下一次可以接着做。"
                        } else {
                            "最小化后，计时与提醒继续。退出会暂停这次专注，下一次可以接着做。"
                        },
                        14.,
                        MUTED,
                    ))
                    .child(b.solid(
                        if self.bridge.tray {
                            "收进托盘"
                        } else {
                            "最小化"
                        },
                        Command::Tray,
                        "hide",
                    ))
                    .child(b.light("保存并退出", Command::Quit, ""))
                    .child(b.link("继续留在这里", Command::Back, "back"));
            }
            Dialog::Remove(i) => {
                body = body.child(heading("删除这一条记录？", 28.));
                if let Some(entry) = self.book.history.get(i) {
                    body = body.child(bold(entry.title.clone(), 16., INK).line_clamp(2));
                }
                body=body.child(txt("这次的时间、茶歇、念头和下次计划会一起删除。其他记录和学习反馈不受影响。此操作无法撤回。",14.,TEXT))
                    .child(buttons("确认删除"));
            }
            Dialog::Clear | Dialog::Forget => {
                let all = dialog == Dialog::Clear;
                body=body.child(heading(if all{"清除本机记录？"}else{"重置学习记录？"},28.))
                    .child(txt(if all{"将清除全部历史、键鼠统计、暂存的念头、任务草稿和提醒反馈。你的使用习惯和冲泡时间会保留。此操作无法撤回。"}
                    else{"之前关于走神的反馈会被清除，专注和茶歇记录保留。此操作无法撤回。"},14.,TEXT))
                    .child(buttons(if all{"确认清除"}else{"确认重置"}));
            }
        }
        body
    }

    pub fn journal(&self, b: &Bus, small: bool) -> Div {
        let chosen = self.date;
        let today = date(now());
        let totals = self.book.day(chosen);
        let d = today.signed_duration_since(chosen).num_days().max(0);
        let end = today - chrono::Duration::days(d / 7 * 7);
        let days = (0..7)
            .rev()
            .map(|n| {
                let dt = end - chrono::Duration::days(n);
                (dt, self.book.day(dt))
            })
            .collect::<Vec<_>>();
        let peak = days.iter().map(|(_, v)| v.focus).max().unwrap_or(1).max(60) as f32;
        let gap = if small { 12. } else { 18. };
        let next = chosen.succ_opt().unwrap_or(chosen);
        let prev = chosen.pred_opt().unwrap_or(chosen);
        let items = self
            .book
            .history
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, s)| s.has_day(chosen));
        let mut body = col()
            .gap(px(gap))
            .w_full()
            .child(
                row()
                    .justify_between()
                    .child(heading("专注回顾", 28.))
                    .when(chosen != today, |e| {
                        e.child(b.link("回到今天", Command::Day(today), "sun"))
                    }),
            )
            .child(
                row()
                    .justify_between()
                    .child(b.glyph("前一天", Command::Day(prev), "prev"))
                    .child(bold(day_label(chosen), 15., TEXT))
                    .when(chosen < today, |e| {
                        e.child(b.glyph("后一天", Command::Day(next), "next"))
                    })
                    .when(chosen >= today, |e| {
                        e.child(
                            center()
                                .size(px(32.))
                                .opacity(0.25)
                                .child(icon("next", 18., MUTED)),
                        )
                    }),
            )
            .child(
                row()
                    .w_full()
                    .gap(px(6.))
                    .items_end()
                    .children(days.iter().map(|(day, value)| {
                        let on = *day == chosen;
                        let color = if on { TEAL } else { MUTED };
                        let ht = (value.focus as f32 / peak * if small { 47. } else { 65. })
                            .max(if value.focus > 0 { 6. } else { 2. });
                        b.button(
                            format!("{}月{}日", day.month(), day.day()),
                            Command::Day(*day),
                        )
                        .flex_1()
                        .flex_col()
                        .h(px(if small { 99. } else { 120. }))
                        .pb(px(7.))
                        .gap(px(6.))
                        .justify_end()
                        .when(on, |e| e.bg(rgb(MIST)))
                        .hover(|h| h.bg(rgb(PALE)))
                        .tooltip(tooltip(format!(
                            "{}    {}",
                            day_label(*day),
                            elapsed(value.focus)
                        )))
                        .when(value.focus > 0, |e| {
                            e.child(
                                txt(
                                    if value.focus < 60 {
                                        "<1".to_owned()
                                    } else {
                                        (value.focus / 60).to_string()
                                    },
                                    11.,
                                    color,
                                )
                                .font_family(LATIN),
                            )
                        })
                        .child(div().w(px(16.)).h(px(ht)).rounded(px(5.)).bg(rgb(
                            if value.focus == 0 {
                                0xc9d1c4
                            } else if on {
                                TEAL
                            } else {
                                0x90b59f
                            },
                        )))
                        .child(txt(
                            if *day == today {
                                "今".into()
                            } else {
                                day.day().to_string()
                            },
                            12.,
                            color,
                        ))
                    })),
            )
            .child(
                row()
                    .justify_between()
                    .child(bold(format!("专注 {}", elapsed(totals.focus)), 16., TEAL))
                    .child(txt(
                        format!("{} 次专注    ·    {} 泡茶", totals.visits, totals.cups),
                        13.,
                        MUTED,
                    )),
            )
            .child(line());
        let usage = self.book.input_day(chosen);
        if !usage.empty() {
            body = body.child(
                b.button(
                    "当天键鼠统计",
                    Command::Stats(StatsAction::FromDate(chosen)),
                )
                .h(px(36.))
                .px(px(10.))
                .bg(rgb(0xeff2ea))
                .hover(|s| s.bg(rgb(MIST)))
                .justify_between()
                .child(
                    row()
                        .gap(px(8.))
                        .child(icon("keyboard", 16., TEAL))
                        .child(txt("全天键鼠", 13., TEAL)),
                )
                .child(txt(crate::activity::run_label(&usage), 13., TEXT))
                .child(icon("next", 14., TEAL))
                .tooltip(tooltip(format!(
                    "其中专注   {}",
                    crate::activity::run_label(&self.book.input_focus(chosen))
                ))),
            );
        }
        if let Some(s) = &self.book.active
            && s.has_day(chosen)
        {
            body = body.child(
                b.button("回到当前任务", Command::Page(Page::Home))
                    .justify_between()
                    .h(px(44.))
                    .gap(px(9.))
                    .px(px(10.))
                    .bg(rgb(MIST))
                    .hover(|s| s.bg(rgb(0xdce9de)))
                    .child(badge(s.phase_label(), TEAL, PAPER))
                    .child(txt(s.title.clone(), 14., TEXT).truncate().flex_1())
                    .child(icon("next", 15., TEAL)),
            );
        }
        for (i, s) in items {
            let summary = format!(
                "{} – {}   ·   {} 泡   ·   {} 条念头",
                clock(s.started),
                clock(s.cursor),
                s.cups.len(),
                s.notes.len()
            );
            body = body.child(
                b.button(
                    format!("查看第 {} 次专注", i + 1),
                    Command::Page(Page::Entry(i)),
                )
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.))
                .p(px(13.))
                .border_1()
                .border_color(rgb(LINE))
                .hover(|s| s.bg(rgb(0xf6f5ed)))
                .child(
                    row()
                        .w_full()
                        .gap(px(14.))
                        .child(bold(s.title.clone(), 15., INK).truncate().flex_1())
                        .child(bold(stopwatch(s.work()), 14., TEAL).font_family(LATIN)),
                )
                .child(timeline(s, 5.))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(txt(summary, 12., MUTED))
                        .child(icon("next", 13., FAINT)),
                ),
            );
        }
        if totals.visits == 0 {
            body = body.child(
                col()
                    .items_center()
                    .py(px(22.))
                    .gap(px(9.))
                    .child(icon("leaf", 26., LEAF))
                    .child(bold("这一天还没有记录", 15., TEXT))
                    .child(txt(
                        "每次收工后，专注、茶歇和念头都会留在这里。",
                        13.,
                        MUTED,
                    ))
                    .child(b.link("回到专注", Command::Page(Page::Home), "back")),
            );
        }
        body
    }
    pub fn entry(&self, b: &Bus, i: usize, small: bool) -> Div {
        let Some(s) = self.book.history.get(i) else {
            return col().child(b.link("回到专注", Command::Back, "back"));
        };
        let receipt = self.page == Page::Receipt(i);
        let busy = self.book.active.is_some();
        let mut body = col()
            .w_full()
            .gap(px(if small { 14. } else { 19. }))
            .child(
                row()
                    .justify_between()
                    .child(if receipt {
                        badge("已收工", TEAL, MIST)
                    } else {
                        txt(day_label(date(s.started)), 13., MUTED)
                    })
                    .child(txt(
                        format!("{}  –  {}", clock(s.started), clock(s.cursor)),
                        13.,
                        MUTED,
                    )),
            )
            .child(heading(s.title.clone(), 25.))
            .child(col().gap(px(12.)).child(stats(s)).child(timeline(s, 8.)));
        if let Some(log) = s.input.as_ref() {
            body = body.child(self.session_metrics(b, log.counts(), Scope::Record(i)));
        } else {
            body = body.child(txt("这次没有记录键鼠数据", 12., MUTED));
        }
        let green = s.cups.iter().filter(|c| c.tea == Tea::Green).count();
        let black = s.cups.len() - green;
        let mut recap = vec![];
        if green > 0 {
            recap.push(format!("绿茶 {green} 泡"));
        }
        if black > 0 {
            recap.push(format!("红茶 {black} 泡"));
        }
        if s.returns > 0 {
            recap.push(format!("主动回来 {} 次", s.returns));
        }
        if s.target > 0 {
            recap.push(if s.done() {
                "达到了时间目标".to_string()
            } else {
                format!("原定 {} 分钟", s.target / 60)
            });
        }
        if !recap.is_empty() {
            body = body.child(txt(recap.join("    ·    "), 13., MUTED));
        }
        if !s.next.is_empty() {
            body = body.child(
                col()
                    .p(px(14.))
                    .rounded(px(12.))
                    .bg(rgb(MIST))
                    .gap(px(5.))
                    .child(
                        row()
                            .justify_between()
                            .child(bold("留给下次", 13., TEAL))
                            .when(!busy, |e| {
                                e.child(b.link("带到下一轮", Command::FromNext(i), "right"))
                            }),
                    )
                    .child(txt(s.next.clone(), 14., TEXT)),
            );
        }
        if !s.notes.is_empty() {
            body = body
                .child(line())
                .child(bold(format!("记下的念头    {}", s.notes.len()), 14., TEXT))
                .children(s.notes.iter().enumerate().map(|(j, n)| {
                    row()
                        .w_full()
                        .gap(px(12.))
                        .items_start()
                        .child(txt(clock(n.at), 12., MUTED).pt(px(2.)))
                        .child(txt(n.text.clone(), 14., TEXT).flex_1())
                        .when(!busy, |e| {
                            e.child(b.glyph("带到下一轮", Command::FromNote(i, j), "right"))
                        })
                }));
        }
        body.child(
            row()
                .gap(px(10.))
                .mt(px(3.))
                .when(!busy, |e| {
                    e.child(
                        b.solid("下一件事", Command::Page(Page::Home), "right")
                            .flex_1(),
                    )
                    .child(b.light("接着做", Command::Repeat(i), "history").h(px(48.)))
                })
                .when(busy, |e| {
                    e.child(
                        b.solid("回到当前任务", Command::Page(Page::Home), "back")
                            .flex_1(),
                    )
                })
                .child(b.light("复制记录", Command::Copy(i), "").h(px(48.)))
                .when(!receipt, |e| {
                    e.child(b.glyph("删除这条记录", Command::Open(Dialog::Remove(i)), "trash"))
                }),
        )
    }
}
