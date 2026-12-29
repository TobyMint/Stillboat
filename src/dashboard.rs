//! Activity dashboard. All plots and controls are native GPUI elements.
use super::*;
use crate::activity::{Confirm, Panel, Period, Report, Scope, StatsAction as A, stats};
use crate::design::*;
use crate::metrics::{Counts, InputPrefs, METRICS, Metric, number, short, units};
use chrono::Datelike;
use gpui::{prelude::*, *};

const WHITE: u32 = 0xfffefa;
const MOUSE: u32 = 0xb86742;
const FADE: u32 = 0xc3d9ca;

fn tile() -> Div {
    col()
        .rounded(px(15.))
        .bg(rgb(WHITE))
        .border_1()
        .border_color(rgb(LINE))
        .overflow_hidden()
}
fn legend(name: &'static str, color: u32) -> Div {
    row()
        .gap(px(6.))
        .child(dot(color, 7.))
        .child(txt(name, 12., MUTED))
}
fn two_line(top: &str, bottom: &str) -> Div {
    col()
        .min_w(px(0.))
        .flex_1()
        .gap(px(2.))
        .child(bold(top.to_owned(), 14., INK))
        .child(txt(bottom.to_owned(), 12., MUTED))
}
fn readable(n: &Counts, m: Metric, p: &InputPrefs) -> String {
    let (amount, u) = units(n.value(m), m, p);
    format!(
        "{}{amount} {u}",
        if m == Metric::Travel && p.meters {
            "≈ "
        } else {
            ""
        }
    )
}
fn tag_action(b: &Bus, caption: &str, cmd: A, chosen: bool) -> Btn {
    b.button(caption.to_owned(), stats(cmd))
        .rounded(px(7.))
        .px(px(11.))
        .h(px(30.))
        .when(chosen, |e| {
            e.bg(rgb(WHITE))
                .border_1()
                .border_color(rgb(0xd8dfd5))
                .shadow_sm()
        })
        .when(!chosen, |e| e.hover(|s| s.bg(rgb(0xe5e9e0))))
        .child(
            txt(caption.to_owned(), 13., if chosen { TEAL } else { MUTED })
                .whitespace_nowrap()
                .when(chosen, |e| e.font_weight(FontWeight::SEMIBOLD)),
        )
}
impl Home {
    pub fn session_metrics(&self, b: &Bus, n: Counts, scope: Scope) -> Btn {
        b.button("本轮键鼠统计", stats(A::Open(scope)))
            .w_full()
            .justify_start()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .p(px(14.))
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(13.))
            .bg(rgb(WHITE))
            .hover(|e| e.bg(rgb(MIST)).border_color(rgb(0xc3d7c4)))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(
                        row()
                            .gap(px(7.))
                            .child(icon("keyboard", 16., TEAL))
                            .child(bold("专注时的键鼠活动", 13., TEXT)),
                    )
                    .child(icon("next", 15., MUTED)),
            )
            .child(
                row()
                    .w_full()
                    .gap(px(7.))
                    .children(METRICS.into_iter().map(|m| {
                        col()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(txt(m.label(), 11.5, MUTED))
                            .child(
                                bold(readable(&n, m, &self.book.prefs.input), 13., TEAL).truncate(),
                            )
                    })),
            )
    }
    pub fn stats_header(&self, b: &Bus, max: bool, small: bool) -> Div {
        let active = self.book.prefs.input.enabled && !self.meter.failed;
        let status = if self.meter.failed {
            "重试统计"
        } else if active {
            "统计中"
        } else {
            "已暂停"
        };
        row()
            .w_full()
            .flex_shrink_0()
            .h(px(if small { 52. } else { 61. }))
            .px(px(if small { 18. } else { 26. }))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(b.glyph("返回", Command::Back, "back"))
            .child(div().h(px(18.)).w(px(1.)).mx(px(14.)).bg(rgb(LINE)))
            .child(
                row()
                    .gap(px(10.))
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .child(img("mark.svg").size(px(27.)))
                    .child(heading("键鼠统计", 20.)),
            )
            .child(
                b.button(status, stats(A::Toggle))
                    .gap(px(7.))
                    .h(px(30.))
                    .px(px(10.))
                    .rounded_full()
                    .bg(rgb(if active { MIST } else { 0xfae9db }))
                    .hover(|s| s.opacity(0.78))
                    .tooltip(tooltip(if active {
                        "暂停键盘和鼠标统计"
                    } else {
                        "开启键盘和鼠标统计"
                    }))
                    .child(dot(if active { LEAF } else { RUST }, 7.))
                    .child(txt(status, 12., if active { TEAL } else { RUST })),
            )
            .child(
                b.link("浮窗", stats(A::Mini), "mini")
                    .ml(px(12.))
                    .tooltip(tooltip("置顶显示今日键鼠数据")),
            )
            .child(
                b.glyph("键鼠偏好", stats(A::View(Panel::Options)), "settings")
                    .when(self.stats.panel == Panel::Options, |e| e.bg(rgb(MIST))),
            )
            .child(div().h(px(17.)).w(px(1.)).mx(px(11.)).bg(rgb(LINE)))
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
    pub fn dashboard(&self, b: &Bus, width: f32, height: f32) -> Div {
        let tight = width < 755. || height < 635.;
        let nav = &self.stats;
        if nav.panel == Panel::Options {
            return self.stats_options(b, width, tight);
        }
        let report = Report::build(&self.book, nav);
        let gap = if tight { 9. } else { 13. };
        col()
            .gap(px(gap))
            .pt(px(4.))
            .w_full()
            .child(self.filter_bar(b, &report, tight))
            .child(self.cards(b, &report, width, tight))
            .child(self.tabs(b, tight))
            .child(match nav.panel {
                Panel::Keys => self.keyboard_body(b, &report, width),
                Panel::Calendar => self.calendar_body(b, &report, width, tight),
                Panel::Apps => self.app_body(b, &report),
                _ => self.trend_body(b, &report, height, tight),
            })
    }
    fn filter_bar(&self, b: &Bus, report: &Report, tight: bool) -> Div {
        let nav = &self.stats;
        let day = nav.current_day();
        let now_day = date(now());
        let period = nav.period;
        let scope = nav.scope;
        let session = scope.session();
        let mut group = strip().w_auto().gap(px(1.));
        for (value, name) in [(Scope::All, "全天"), (Scope::Focus, "仅专注")] {
            group = group.child(tag_action(b, name, A::Scope(value), scope == value));
        }
        if let Page::Entry(i) | Page::Receipt(i) = nav.back {
            group = group.child(tag_action(
                b,
                "该次",
                A::Scope(Scope::Record(i)),
                scope == Scope::Record(i),
            ));
        } else if self.book.active.is_some() {
            group = group.child(tag_action(
                b,
                "本轮",
                A::Scope(Scope::Live),
                scope == Scope::Live,
            ));
        }
        if nav.panel == Panel::Calendar {
            return row()
                .w_full()
                .h(px(37.))
                .gap(px(9.))
                .child(b.glyph("上一年", stats(A::Shift(-1)), "prev"))
                .child(bold(report.caption.clone(), 16., INK))
                .when(day.year() < now_day.year(), |e| {
                    e.child(b.glyph("下一年", stats(A::Shift(1)), "next"))
                        .child(b.link("今年", stats(A::Today), ""))
                })
                .child(div().flex_1())
                .child(group);
        }
        let ranges = strip().w_auto().gap(px(1.)).children(
            [
                (
                    Period::Day,
                    if day == now_day || period != Period::Day {
                        "今天"
                    } else {
                        "单日"
                    },
                ),
                (Period::Week, "7 天"),
                (Period::Month, "30 天"),
                (Period::All, "全部"),
            ]
            .into_iter()
            .map(|(which, name)| {
                tag_action(b, name, A::Period(which), period == which).px(px(if tight {
                    8.
                } else {
                    11.
                }))
            }),
        );
        row()
            .w_full()
            .h(px(37.))
            .gap(px(12.))
            .when(!session, |e| e.child(ranges))
            .when(!session && period != Period::All, |e| {
                e.child(
                    row()
                        .gap(px(3.))
                        .child(
                            b.glyph("向前查看", stats(A::Shift(-1)), "prev")
                                .size(px(25.)),
                        )
                        .child(
                            b.button("回到今天", stats(A::Today))
                                .px(px(5.))
                                .h(px(30.))
                                .hover(|s| s.bg(rgb(PALE)))
                                .tooltip(tooltip("回到当前日期"))
                                .child(txt(
                                    report.caption.clone(),
                                    if tight { 12. } else { 13. },
                                    TEXT,
                                )),
                        )
                        .when(day < now_day, |e| {
                            e.child(
                                b.glyph("向后查看", stats(A::Shift(1)), "next")
                                    .size(px(25.)),
                            )
                        })
                        .when(day >= now_day, |e| {
                            e.child(center().size(px(25.)).child(icon("next", 16., 0xc1c6be)))
                        }),
                )
            })
            .when(session, |e| {
                e.child(
                    bold(report.caption.clone(), 17., INK)
                        .flex_1()
                        .min_w(px(0.))
                        .truncate(),
                )
            })
            .when(!session && period == Period::All, |e| {
                e.child(txt(format!("{} 个活动日", report.days), 13., MUTED))
            })
            .when(!session, |e| e.child(div().flex_1()))
            .child(group)
    }
    fn cards(&self, b: &Bus, r: &Report, width: f32, tight: bool) -> Div {
        let nav = &self.stats;
        let p = &self.book.prefs.input;
        let n = r.summary.n;
        row()
            .w_full()
            .items_stretch()
            .gap(px(if tight { 9. } else { 13. }))
            .children(METRICS.into_iter().map(|m| {
                let is_on = nav.metric == m;
                let (amount, u) = units(n.value(m), m, p);
                let value = if !r.has_data && nav.scope.session() {
                    "—".into()
                } else {
                    amount
                };
                let detail = match m {
                    Metric::Keys => format!("峰值  {} 键/秒", number(u64::from(n.peak_keys))),
                    Metric::Clicks => format!("峰值  {} 击/秒", number(u64::from(n.peak_clicks))),
                    Metric::Travel if p.meters => format!("{} px  ·  估算", short(n.travel / 1000)),
                    Metric::Travel => "屏幕像素".to_string(),
                    Metric::Wheel => format!(
                        "纵向 {}  ·  横向 {}",
                        short(n.wheel[0] / 120),
                        short(n.wheel[1] / 120)
                    ),
                };
                let accent = if is_on {
                    0xd9eddf
                } else {
                    match m {
                        Metric::Clicks => MOUSE,
                        Metric::Wheel => 0x737c9a,
                        _ => TEAL,
                    }
                };
                let size = (if width < 750. { 26. } else { 32. }) as f32;
                let font_size = size
                    .min((width / 4. - 78.) / (value.len().max(1) as f32 * 0.55))
                    .max(15.);
                b.button(m.label(), stats(A::Metric(m)))
                    .flex_1()
                    .min_w(px(0.))
                    .items_start()
                    .justify_between()
                    .flex_col()
                    .h(px(if tight { 96. } else { 111. }))
                    .relative()
                    .overflow_hidden()
                    .rounded(px(15.))
                    .px(px(if tight { 13. } else { 18. }))
                    .py(px(if tight { 9. } else { 12. }))
                    .gap(px(0.))
                    .border_1()
                    .border_color(rgb(if is_on { TEAL } else { LINE }))
                    .bg(rgb(if is_on { TEAL } else { WHITE }))
                    .focus_visible(move |s| {
                        s.border_color(rgb(0xba704f))
                            .bg(rgb(if is_on { DARK } else { MIST }))
                    })
                    .hover(move |s| {
                        s.bg(rgb(if is_on { DARK } else { 0xf5f7ef }))
                            .border_color(rgb(if is_on { DARK } else { 0xbacebb }))
                    })
                    .when(is_on, |e| e.child(waves()))
                    .child(
                        row()
                            .gap(px(7.))
                            .child(icon(m.icon(), 16., accent))
                            .child(txt(m.label(), 13., if is_on { 0xf5f6ee } else { TEXT })),
                    )
                    .child(
                        row()
                            .gap(px(6.))
                            .items_baseline()
                            .child(
                                bold(value, font_size, if is_on { PAPER } else { INK })
                                    .font_family(LATIN)
                                    .line_height(px(font_size * 1.25)),
                            )
                            .child(txt(u, 12., if is_on { 0xd9eddf } else { MUTED })),
                    )
                    .child(
                        txt(detail, 11.5, if is_on { 0xc4dbce } else { MUTED })
                            .w_full()
                            .truncate(),
                    )
            }))
    }
    fn tabs(&self, b: &Bus, tight: bool) -> Div {
        let nav = &self.stats;
        row()
            .w_full()
            .border_b_1()
            .border_color(rgb(LINE))
            .gap(px(if tight { 14. } else { 22. }))
            .children(
                [
                    (Panel::Trend, "活动趋势", "bars"),
                    (Panel::Keys, "键盘热图", "keyboard"),
                    (Panel::Apps, "应用排行", "apps"),
                    (Panel::Calendar, "活动日历", "calendar"),
                ]
                .into_iter()
                .map(|(which, name, ic)| {
                    let active = nav.panel == which;
                    let color = if active { TEAL } else { MUTED };
                    b.button(name, stats(A::View(which)))
                        .h(px(if tight { 34. } else { 38. }))
                        .px(px(2.))
                        .rounded(px(0.))
                        .gap(px(7.))
                        .hover(|s| s.opacity(0.75))
                        .border_b_2()
                        .border_color(rgb(if active { TEAL } else { PAPER }))
                        .child(icon(ic, 16., color))
                        .child(
                            txt(name, 14., color)
                                .when(active, |e| e.font_weight(FontWeight::SEMIBOLD)),
                        )
                }),
            )
            .child(div().flex_1())
            .when(nav.panel == Panel::Trend, |e| {
                e.child(
                    row()
                        .gap(px(3.))
                        .child(
                            b.glyph("柱状图", stats(A::Bars(false)), "bars")
                                .size(px(28.))
                                .when(!nav.line, |e| e.bg(rgb(MIST))),
                        )
                        .child(
                            b.glyph("折线图", stats(A::Bars(true)), "plot")
                                .size(px(28.))
                                .when(nav.line, |e| e.bg(rgb(MIST))),
                        ),
                )
            })
            .when(matches!(nav.panel, Panel::Keys | Panel::Apps), |e| {
                let keys = nav.panel == Panel::Keys;
                let on = if keys {
                    self.book.prefs.input.keymap
                } else {
                    self.book.prefs.input.apps
                };
                e.child(
                    b.button(
                        if keys {
                            "切换键位统计"
                        } else {
                            "切换应用统计"
                        },
                        stats(if keys { A::Map } else { A::Apps }),
                    )
                    .h(px(32.))
                    .child(txt(
                        if keys {
                            "键位统计"
                        } else {
                            "按应用统计"
                        },
                        12.,
                        MUTED,
                    ))
                    .child(stepper(on)),
                )
            })
            .child(
                b.glyph("复制当前汇总", stats(A::Copy), "copy")
                    .size(px(28.)),
            )
    }
}

fn waves() -> Div {
    let xml=br#"<svg xmlns="http://www.w3.org/2000/svg" width="142" height="78" viewBox="0 0 142 78"><g fill="none" stroke="black" stroke-width=".85">
    <path d="M0 75 Q35 45 63 51 T113 28 T160 17 M0 81 Q35 51 63 57 T113 34 T160 23 M0 87 Q35 57 63 63 T113 40 T160 29 M0 93 Q35 63 63 69 T113 46 T160 35 M8 62 Q35 39 63 45 T113 22 T160 11 M16 51 Q35 33 63 39 T113 16 T160 5 M25 41 Q35 27 63 33 T113 10 T160 -1"/></g></svg>"#;
    div().absolute().bottom_0().right_0().opacity(0.13).child(
        svg()
            .data(xml)
            .w(px(142.))
            .h(px(78.))
            .text_color(rgb(0xe7f5ea)),
    )
}

fn chart_label(value: u64, m: Metric, p: &InputPrefs) -> String {
    let (v, unit) = units(value, m, p);
    if matches!(m, Metric::Keys | Metric::Clicks) {
        short(value)
    } else if m == Metric::Travel && !p.meters {
        format!("{} px", short(value / 1000))
    } else {
        format!("{v} {unit}")
    }
}

/// Paint the chart as a native GPUI path. The companion hit areas above it
/// provide tooltips, date selection, and keyboard navigation without a web view.
fn trace(values: Vec<f32>, color: u32, area: bool, stroke: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, win, _| {
            if values.len() < 2 {
                return;
            }
            let step = bounds.size.width / values.len() as f32;
            let start = bounds.left() + step * 0.5;
            let x = |i: usize| start + step * i as f32;
            let y = |v: f32| bounds.bottom() - bounds.size.height * v.clamp(0., 1.);
            if area {
                let mut path = PathBuilder::fill();
                path.move_to(point(x(0), bounds.bottom()));
                for (i, v) in values.iter().enumerate() {
                    path.line_to(point(x(i), y(*v)));
                }
                path.line_to(point(x(values.len() - 1), bounds.bottom()));
                path.close();
                if let Ok(path) = path.build() {
                    win.paint_path(
                        path,
                        linear_gradient(
                            180.,
                            linear_color_stop(rgba((color << 8) | 0x37), 0.),
                            linear_color_stop(rgba((color << 8) | 0x03), 1.),
                        ),
                    );
                }
            }
            let mut line = PathBuilder::stroke(px(stroke));
            line.move_to(point(x(0), y(values[0])));
            for (i, v) in values.iter().enumerate().skip(1) {
                line.line_to(point(x(i), y(*v)));
            }
            if let Ok(path) = line.build() {
                win.paint_path(path, rgb(color))
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}
fn split_number(n: u64) -> String {
    if n > 9999 { short(n) } else { number(n) }
}
fn rounded_ceiling(peak: u64, m: Metric, p: &InputPrefs) -> u64 {
    let factor = match m {
        Metric::Travel if p.meters => 1e9 / p.um_per_px.max(1) as f64,
        Metric::Travel => 1000.,
        Metric::Wheel => 120.,
        _ => 1.,
    };
    let v = peak.max(1) as f64 / 3. / factor;
    let base = 10_f64.powf(v.log10().floor());
    let step = [1., 2., 2.5, 5., 10.]
        .into_iter()
        .map(|n| n * base)
        .find(|&n| n >= v)
        .unwrap_or(v);
    let raw = if matches!(m, Metric::Keys | Metric::Clicks) {
        step.ceil()
    } else {
        step * factor
    };
    ((3. * raw).ceil() as u64).max(peak).max(3)
}
fn clock_chart(r: &Report, b: &Bus, h: &Home, tight: bool, high: f32) -> Div {
    let nav = &h.stats;
    let p = &h.book.prefs.input;
    let metric = nav.metric;
    let all = nav.scope == Scope::All;
    let paired = all && r.focus.value(metric) > 0;
    let peak = r
        .columns
        .iter()
        .map(|c| c.value(nav.scope, metric))
        .max()
        .unwrap_or(0);
    let max = rounded_ceiling(peak, metric, p);
    let relative_height = |n: u64| ((n as f64 / max as f64).min(1.)) as f32;
    let col_count = r.columns.len();
    let spacing = if col_count <= 10 {
        1
    } else if col_count <= 24 {
        if tight { 4 } else { 3 }
    } else {
        5
    };
    let top = r
        .columns
        .iter()
        .filter(|c| c.value(nav.scope, metric) > 0)
        .max_by_key(|c| c.value(nav.scope, metric));
    let cadence = if nav.scope.session() {
        format!("每 {} 分钟", r.step_minutes)
    } else if nav.period == Period::Day {
        "每小时".into()
    } else if nav.period == Period::All && r.columns.iter().any(|c| c.day.is_none()) {
        "分段".into()
    } else {
        "每日".into()
    };
    let label = match metric {
        Metric::Keys => "按键次数",
        Metric::Clicks => "点击次数",
        Metric::Travel => "移动距离",
        Metric::Wheel => "滚动量",
    };
    let title = format!("{label} · {cadence}");
    let diff = r
        .prior
        .map(|p| p.value(metric))
        .filter(|v| *v > 0)
        .map(|prev| {
            let n = r.summary.n.value(metric);
            let change = 100. * (n as f64 / prev as f64 - 1.);
            let when = if nav.period == Period::Day {
                "较前日"
            } else {
                "较上期"
            };
            format!("{when} {change:+.0}%")
        });
    let note = if !r.has_data && nav.scope.session() {
        "这次没有键鼠统计记录"
    } else if r.imported && nav.period == Period::Day {
        "导入的每日汇总没有小时分布"
    } else if nav.scope == Scope::Focus {
        "这段时间还没有专注中的操作"
    } else if !p.enabled {
        "键鼠统计已暂停，开启后将继续累计"
    } else if h.meter.failed {
        "统计暂不可用，请点击右上角重试"
    } else if !r.has_data && nav.current_day() != date(now()) {
        "这个时段没有统计记录"
    } else {
        "这段时间还没有这项操作"
    };
    let format_value = |n: u64| chart_label(n, metric, p);
    let labels = col()
        .h(px(high + 16.))
        .justify_between()
        .items_end()
        .w(px(if tight { 61. } else { 73. }))
        .pr(px(11.))
        .children((0..=3u64).rev().map(|i| {
            let value = (max as f64 * i as f64 / 3.).round() as u64;
            txt(
                if peak == 0 {
                    String::new()
                } else if i == 0 {
                    "0".into()
                } else {
                    format_value(value)
                },
                11.,
                FAINT,
            )
            .font_family(LATIN)
            .line_height(px(16.))
            .whitespace_nowrap()
        }));
    let mut plot = div()
        .relative()
        .h(px(high))
        .mt(px(8.))
        .w_full()
        .children((0..=3).map(|i| {
            div()
                .absolute()
                .w_full()
                .h(px(1.))
                .bg(rgb(if i == 3 { 0xdedfd5 } else { 0xeceee6 }))
                .top(px(i as f32 * high / 3.))
        }));
    if nav.line && peak > 0 {
        let ys = r
            .columns
            .iter()
            .map(|c| relative_height(c.value(nav.scope, metric)))
            .collect();
        plot = plot.child(trace(ys, if paired { 0x8ebaab } else { TEAL }, true, 2.1));
        if paired {
            plot = plot.child(trace(
                r.columns
                    .iter()
                    .map(|c| relative_height(c.focus.value(metric)))
                    .collect(),
                TEAL,
                false,
                2.3,
            ));
        }
    }
    if peak == 0 {
        plot = plot.child(
            center().size_full().child(
                row()
                    .gap(px(9.))
                    .px(px(13.))
                    .py(px(8.))
                    .bg(rgb(WHITE))
                    .rounded(px(9.))
                    .child(icon("leaf", 17., LEAF))
                    .child(txt(note, 13., MUTED)),
            ),
        );
    } else {
        plot = plot.child(row().absolute().inset_0().size_full().items_end().children(
            r.columns.iter().enumerate().map(|(i, c)| {
                let n = c.value(nav.scope, metric);
                let f = c.focus.value(metric);
                let height = (high * relative_height(n)).max(if n > 0 { 2.5 } else { 0. });
                let sub = (high * relative_height(f))
                    .max(if f > 0 { 2.5 } else { 0. })
                    .min(height);
                let highlighted = top.is_some_and(|high| std::ptr::eq(high, c));
                let tip = if paired {
                    format!(
                        "{}    全天 {}   ·   专注 {}",
                        c.detail,
                        format_value(n),
                        format_value(f)
                    )
                } else {
                    format!("{}    {} {}", c.detail, metric.label(), format_value(n))
                };
                let drill = c.day;
                let bar = if nav.line {
                    col()
                        .items_center()
                        .justify_end()
                        .when(n > 0, |e| {
                            e.child(
                                dot(
                                    if highlighted {
                                        MOUSE
                                    } else if paired {
                                        0x87b29f
                                    } else {
                                        TEAL
                                    },
                                    if highlighted { 8. } else { 6. },
                                )
                                .border_1()
                                .border_color(rgb(WHITE))
                                .absolute()
                                .bottom(px(height - 3.)),
                            )
                        })
                        .when(paired && f > 0, |e| {
                            e.child(
                                dot(TEAL, 6.)
                                    .border_1()
                                    .border_color(rgb(WHITE))
                                    .absolute()
                                    .bottom(px(sub - 3.)),
                            )
                        })
                } else {
                    col()
                        .justify_end()
                        .rounded_t(px(4.))
                        .w(relative(if col_count < 10 { 0.52 } else { 0.60 }))
                        .max_w(px(46.))
                        .h(px(height))
                        .overflow_hidden()
                        .bg(rgb(if paired { FADE } else { 0x4e8672 }))
                        .when(paired && f > 0, |e| {
                            e.child(div().w_full().rounded_t(px(4.)).h(px(sub)).bg(rgb(TEAL)))
                        })
                };
                row()
                    .id(("activity-point", i))
                    .h_full()
                    .flex_1()
                    .min_w(px(0.))
                    .justify_center()
                    .items_end()
                    .relative()
                    .hover(|s| s.bg(rgba(0x286b520e)))
                    .tooltip(tooltip(tip))
                    .when_some(drill, |e, d| {
                        e.child(
                            b.button(format!("看 {d} 详情"), stats(A::Drill(d)))
                                .absolute()
                                .inset_0()
                                .size_full(),
                        )
                    })
                    .child(bar)
                    .when(highlighted && !nav.line, |e| {
                        e.child(dot(MOUSE, 6.).absolute().bottom(px(height + 3.)))
                    })
            }),
        ));
    }
    let xaxis = row()
        .w_full()
        .mt(px(8.))
        .children(r.columns.iter().enumerate().map(|(i, c)| {
            center()
                .relative()
                .flex_1()
                .min_w(px(0.))
                .h(px(16.))
                .when(i % spacing == 0, |e| {
                    e.child(
                        txt(c.label.clone(), 11., if c.live { TEAL } else { MUTED })
                            .font_family(LATIN)
                            .whitespace_nowrap()
                            .absolute()
                            .w(px(56.))
                            .text_center(),
                    )
                })
        }));
    tile()
        .w_full()
        .px(px(if tight { 15. } else { 21. }))
        .py(px(if tight { 9. } else { 11. }))
        .child(
            row()
                .gap(px(12.))
                .w_full()
                .child(bold(title, 14., INK))
                .when_some(diff, |e, text| e.child(txt(text, 12., MUTED)))
                .child(div().flex_1())
                .when_some(top, |e, c| {
                    e.child(row().gap(px(5.)).child(icon("sun", 14., OCHRE)).child(txt(
                        format!("峰值时段  {}", c.detail),
                        12.,
                        OCHRE,
                    )))
                })
                .when(paired, |e| {
                    e.child(legend("全天", 0xa4c4b6))
                        .child(legend("其中专注", TEAL))
                }),
        )
        .child(
            row()
                .items_start()
                .mt(px(8.))
                .child(labels)
                .child(col().flex_1().min_w(px(0.)).child(plot).child(xaxis)),
        )
}

fn live_strip(h: &Home, tight: bool) -> Div {
    let current = now();
    let active = h.book.prefs.input.enabled && !h.meter.failed;
    let focused = h.stats.scope == Scope::Live;
    let (speed, recent) = if focused {
        (h.meter.focus_speed, &h.meter.recent_focus)
    } else {
        (h.meter.speed, &h.meter.recent)
    };
    let max = recent
        .iter()
        .map(|(_, s)| s.keys.max(s.clicks))
        .max()
        .unwrap_or(1)
        .max(3) as f32;
    let trace_values = |keys: bool| {
        let mut points = vec![0.; 60];
        for (second, n) in recent {
            let index = current - second;
            if (0..60).contains(&index) {
                points[59 - index as usize] = (if keys { n.keys } else { n.clicks }) as f32 / max;
            }
        }
        points
    };
    let readout = |v: u32, c: u32, unit: &'static str| {
        row()
            .gap(px(5.))
            .items_baseline()
            .child(dot(c, 6.))
            .child(bold(v.to_string(), 19., INK).font_family(LATIN))
            .child(txt(unit, 12., MUTED))
    };
    tile()
        .flex_1()
        .min_w(px(0.))
        .px(px(16.))
        .py(px(if tight { 9. } else { 11. }))
        .child(
            row()
                .justify_between()
                .child(bold("实时速度", 14., INK))
                .child(txt(
                    if active && focused {
                        "最近 60 秒  ·  本段专注"
                    } else if active {
                        "最近 60 秒  ·  全部操作"
                    } else {
                        "已暂停"
                    },
                    11.5,
                    MUTED,
                )),
        )
        .child(
            row()
                .gap(px(20.))
                .mt(px(4.))
                .child(readout(speed.keys, TEAL, "键/秒"))
                .child(readout(speed.clicks, MOUSE, "击/秒")),
        )
        .child(
            div()
                .relative()
                .w_full()
                .h(px(if tight { 30. } else { 40. }))
                .mt(px(5.))
                .mb(px(4.))
                .child(trace(trace_values(true), TEAL, true, 1.7))
                .child(trace(trace_values(false), MOUSE, false, 1.6)),
        )
}

fn mouse_picture(n: &Counts) -> Div {
    let max = n.buttons.into_iter().max().unwrap_or_default().max(1);
    let tint = |v: u64| {
        if v == 0 {
            0xf0f1e8
        } else if v == max {
            0x49806c
        } else {
            0xbdd5c8
        }
    };
    let half = |i: usize| {
        div()
            .flex_1()
            .h_full()
            .bg(rgb(tint(n.buttons[i])))
            .when(i == 0, |e| e.rounded_tl(px(22.)))
            .when(i == 1, |e| e.rounded_tr(px(22.)))
    };
    center()
        .w(px(60.))
        .h(px(84.))
        .relative()
        .child(
            col()
                .w(px(49.))
                .h(px(79.))
                .rounded(px(23.))
                .bg(rgb(0xe9efe7))
                .border_1()
                .border_color(rgb(0x879f92))
                .overflow_hidden()
                .child(
                    row()
                        .w_full()
                        .h(px(32.))
                        .border_b_1()
                        .border_color(rgb(0x96ad9f))
                        .child(half(0))
                        .child(div().w(px(1.)).h_full().bg(rgb(PAPER)))
                        .child(half(1)),
                )
                .child(center().flex_1().child(icon("leaf", 15., LEAF))),
        )
        .child(
            div()
                .absolute()
                .top(px(13.))
                .w(px(8.))
                .h(px(17.))
                .border_1()
                .border_color(rgb(0x527963))
                .bg(rgb(if n.buttons[2] > 0 { 0xe09a62 } else { PAPER }))
                .rounded_full(),
        )
        .children([3usize, 4].into_iter().map(|i| {
            div()
                .absolute()
                .left(px(3.))
                .top(px(if i == 3 { 33. } else { 20. }))
                .w(px(3.))
                .h(px(10.))
                .bg(rgb(if n.buttons[i] > 0 { TEAL } else { 0xb8cabc }))
                .rounded_full()
        }))
}
fn mouse_tile(n: &Counts, tight: bool) -> Div {
    let part = |label: &str, x: u64| {
        col()
            .flex_1()
            .min_w(px(0.))
            .gap(px(1.))
            .child(txt(label.to_owned(), 11.5, MUTED))
            .child(
                bold(
                    if label == "左键占比" {
                        format!("{x}%")
                    } else {
                        split_number(x)
                    },
                    15.,
                    INK,
                )
                .font_family(LATIN),
            )
    };
    tile()
        .flex_1()
        .min_w(px(0.))
        .px(px(16.))
        .py(px(if tight { 9. } else { 11. }))
        .gap(px(3.))
        .child(
            row()
                .justify_between()
                .child(bold("鼠标五键", 14., INK))
                .child(txt(format!("合计 {} 击", number(n.clicks())), 12., MUTED)),
        )
        .child(
            row()
                .w_full()
                .gap(px(if tight { 9. } else { 20. }))
                .child(mouse_picture(n))
                .child(
                    col()
                        .flex_1()
                        .gap(px(6.))
                        .child(
                            row()
                                .child(part("左键", n.buttons[0]))
                                .child(part("右键", n.buttons[1]))
                                .child(part("中键", n.buttons[2])),
                        )
                        .child(
                            row()
                                .child(part("后退", n.buttons[3]))
                                .child(part("前进", n.buttons[4]))
                                .child(part(
                                    "左键占比",
                                    if n.clicks() == 0 {
                                        0
                                    } else {
                                        (n.buttons[0] as f64 * 100. / n.clicks() as f64).round()
                                            as u64
                                    },
                                )),
                        ),
                ),
        )
}

impl Home {
    fn trend_body(&self, b: &Bus, r: &Report, height: f32, tight: bool) -> Div {
        let n = r.summary.n;
        let live_focus = self.stats.scope == Scope::Live && self.is_working();
        let live_day = self.stats.scope == Scope::All
            && self.stats.period == Period::Day
            && self.stats.current_day() == date(now());
        let prior = !(live_focus || live_day);
        let small = height < 635.;
        let high = if small {
            (height - 450.).clamp(70., 142.)
        } else {
            (height - 577.).clamp(80., 195.)
        };
        let mut body = col()
            .w_full()
            .gap(px(if tight { 8. } else { 11. }))
            .child(clock_chart(r, b, self, tight, high));
        if small {
            let rate = if prior {
                format!("峰值  {} 键/秒 · {} 击/秒", n.peak_keys, n.peak_clicks)
            } else {
                let speed = if live_focus {
                    self.meter.focus_speed
                } else {
                    self.meter.speed
                };
                format!("实时  {} 键/秒 · {} 击/秒", speed.keys, speed.clicks)
            };
            body = body.child(
                tile().child(
                    row()
                        .w_full()
                        .gap(px(14.))
                        .px(px(13.))
                        .h(px(59.))
                        .child(
                            row()
                                .flex_1()
                                .gap(px(6.))
                                .child(icon("keyboard", 16., TEAL))
                                .child(bold(rate, 13., TEAL)),
                        )
                        .child(div().w(px(1.)).h(px(25.)).bg(rgb(LINE)))
                        .child(icon("mouse", 16., MOUSE))
                        .children(
                            ["左键", "右键", "中键", "后退", "前进"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, key)| {
                                    col()
                                        .w(px(49.))
                                        .items_center()
                                        .child(txt(key, 11., MUTED))
                                        .child(bold(split_number(n.buttons[i]), 13., INK))
                                }),
                        ),
                ),
            );
        } else if prior {
            let note = if self.stats.scope.session() {
                "只统计这一轮真正专注的时段"
            } else {
                "按所选日期统计"
            };
            body = body.child(
                row()
                    .w_full()
                    .items_stretch()
                    .gap(px(14.))
                    .child(
                        tile()
                            .flex_1()
                            .p(px(16.))
                            .gap(px(7.))
                            .child(bold("最高速度", 14., INK))
                            .child(
                                row()
                                    .gap(px(20.))
                                    .child(bold(format!("{} 键/秒", n.peak_keys), 20., TEAL))
                                    .child(bold(format!("{} 击/秒", n.peak_clicks), 20., MOUSE)),
                            )
                            .child(txt(note, 12., MUTED)),
                    )
                    .child(mouse_tile(&n, tight)),
            );
        } else {
            body = body.child(
                row()
                    .w_full()
                    .items_stretch()
                    .gap(px(14.))
                    .child(live_strip(self, tight))
                    .child(mouse_tile(&n, tight)),
            );
        }
        let mut note = if self.stats.scope.session() {
            "横轴按有效专注分钟排列，茶歇和离席已排除。".to_string()
        } else if self.stats.scope == Scope::Focus {
            "仅汇总有效专注时段，不含茶歇、离席和已确认的走神。".into()
        } else if r.imported {
            "含从 KeyStats 导入的按日汇总，无法分配到具体小时或专注。".into()
        } else if self.stats.period == Period::Day {
            "全天包含专注时段。把鼠标放在图上可查看每小时数据。".to_string()
        } else {
            "点击单日数据查看小时分布，全天包含专注时段。".into()
        };
        if self.stats.metric == Metric::Travel && self.book.prefs.input.meters {
            note = "移动距离按指针像素估算，换算比例可在键鼠偏好中调整。".into();
        }
        body.child(txt(note, 12., MUTED))
    }
}

fn privacy_hint(b: &Bus, keys: bool) -> Div {
    let (ic, title, tip, cmd) = if keys {
        (
            "keyboard",
            "看看常用的键位",
            "按物理键位和常用组合键累计次数，不保存输入文字、按键顺序或单个按键的时间。",
            A::Map,
        )
    } else {
        (
            "apps",
            "看看常用的应用",
            "按前台程序的名称单独汇总四项数据。不会保存窗口标题、文件路径或各应用的具体键位。",
            A::Apps,
        )
    };
    center().w_full().py(px(25.)).child(
        col()
            .items_center()
            .max_w(px(427.))
            .gap(px(12.))
            .child(
                center()
                    .size(px(54.))
                    .bg(rgb(MIST))
                    .rounded_full()
                    .child(icon(ic, 26., TEAL)),
            )
            .child(heading(title, 22.))
            .child(txt(tip, 14., MUTED).text_center())
            .child(
                b.solid(
                    if keys {
                        "开启键位统计"
                    } else {
                        "开启应用统计"
                    },
                    stats(cmd),
                    "right",
                )
                .h(px(42.))
                .mt(px(5.)),
            ),
    )
}

fn app_name(name: &str) -> &str {
    match name.to_ascii_lowercase().as_str() {
        "chrome" => "Google Chrome",
        "msedge" => "Microsoft Edge",
        "code" => "Visual Studio Code",
        "winword" => "Word",
        "powerpnt" => "PowerPoint",
        "explorer" => "文件资源管理器",
        "windowsterminal" => "Windows Terminal",
        "stillboat" => "归舟",
        "wechat" | "weixin" => "微信",
        _ => name,
    }
}

impl Home {
    fn keyboard_body(&self, b: &Bus, r: &Report, width: f32) -> Div {
        let p = self.book.prefs.input;
        if !p.keymap && r.summary.keys.is_empty() {
            return privacy_hint(b, true);
        }
        let info = if !p.enabled {
            "全部统计已暂停，热图保留已有数据"
        } else if !p.keymap {
            "键位统计已关闭，热图保留之前的计数"
        } else if r.summary.keys.is_empty() {
            "所选时段暂无键位记录。开启后，键帽会随按键次数逐渐变深。"
        } else {
            "按键帽位置统计，悬停查看次数。颜色越深，使用越多。"
        };
        col()
            .w_full()
            .gap(px(10.))
            .child(crate::keymap::keyboard(
                &r.summary.keys,
                &r.summary.combos,
                width,
            ))
            .child(txt(info, 12., MUTED))
    }

    fn app_body(&self, b: &Bus, r: &Report) -> Div {
        let p = self.book.prefs.input;
        let m = self.stats.metric;
        let mut rows = r
            .summary
            .apps
            .iter()
            .filter(|(_, c)| c.value(m) > 0)
            .collect::<Vec<_>>();
        if rows.is_empty() {
            if !p.apps {
                return privacy_hint(b, false);
            }
            return center()
                .h(px(170.))
                .gap(px(10.))
                .child(icon("apps", 19., TEAL))
                .child(txt(
                    if p.enabled {
                        "这个时段暂无应用明细。点击上方指标可切换排序。"
                    } else {
                        "已暂停键鼠统计"
                    },
                    14.,
                    MUTED,
                ));
        }
        rows.sort_unstable_by(|(name, n), (other, x)| {
            x.value(m).cmp(&n.value(m)).then_with(|| name.cmp(other))
        });
        let sum = r.summary.n.value(m).max(1);
        let palette = [0x24665a, 0xb36744, 0x69836f, 0x637787, 0x957452];
        let mut table = col().w_full().flex_shrink_0().gap(px(2.)).child(
            row()
                .w_full()
                .justify_between()
                .mb(px(7.))
                .child(txt(
                    format!("{} 个应用  ·  按{}排序", rows.len(), m.label()),
                    13.,
                    MUTED,
                ))
                .child(txt(
                    if !p.apps {
                        "应用统计已关闭，保留已有记录"
                    } else {
                        "占比按所选范围合计计算"
                    },
                    12.,
                    MUTED,
                )),
        );
        for (i, (raw, n)) in rows.iter().enumerate() {
            let label = app_name(raw);
            let uppercase = label
                .chars()
                .next()
                .unwrap_or('·')
                .to_uppercase()
                .to_string();
            let accent = palette[i % palette.len()];
            let amount = n.value(m);
            let pct = amount as f64 / sum as f64;
            let tip = METRICS
                .into_iter()
                .map(|kind| format!("{} {}", kind.label(), readable(n, kind, &p)))
                .collect::<Vec<_>>()
                .join("    ");
            table = table.child(
                row()
                    .w_full()
                    .px(px(7.))
                    .h(px(54.))
                    .gap(px(14.))
                    .id(("app-usage", i))
                    .hover(|s| s.bg(rgb(PALE)))
                    .rounded(px(9.))
                    .tooltip(tooltip(tip))
                    .child(
                        txt(format!("{:02}", i + 1), 12., FAINT)
                            .font_family(LATIN)
                            .w(px(20.)),
                    )
                    .child(
                        center()
                            .size(px(31.))
                            .bg(rgb(accent))
                            .rounded(px(9.))
                            .child(bold(uppercase, 15., PAPER)),
                    )
                    .child(txt(label.to_owned(), 14., INK).truncate().w(relative(0.24)))
                    .child(
                        div()
                            .h(px(7.))
                            .flex_1()
                            .rounded_full()
                            .bg(rgb(0xe9ece3))
                            .child(
                                div()
                                    .rounded_full()
                                    .h_full()
                                    .w(relative((pct as f32).clamp(0.003, 1.)))
                                    .bg(rgb(accent)),
                            ),
                    )
                    .child(bold(readable(n, m, &p), 14., TEXT).w(px(122.)).text_right())
                    .child(
                        txt(format!("{:.1}%", 100. * pct), 12., MUTED)
                            .w(px(57.))
                            .text_right()
                            .font_family(LATIN),
                    ),
            );
        }
        table
    }

    fn stats_options(&self, b: &Bus, width: f32, tight: bool) -> Div {
        if let Some(question) = self.stats.confirm {
            return self.stats_confirmation(b, question);
        }
        let p = self.book.prefs.input;
        let pref = |label: &str, hint: &str, on: bool, cmd: A| {
            b.button(label.to_owned(), stats(cmd))
                .w_full()
                .py(px(8.))
                .justify_between()
                .gap(px(18.))
                .hover(|s| s.bg(rgb(PALE)))
                .child(two_line(label, hint))
                .child(stepper(on))
        };
        let tip = if self.meter.failed {
            "未能注册本机输入。点击重试，计时不受影响。"
        } else {
            "从启动到退出持续累计。暂停后停止接收，不影响专注计时。"
        };
        let head = |ic: &str, name: &'static str| {
            row()
                .gap(px(9.))
                .child(icon(ic, 18., TEAL))
                .child(bold(name, 16., TEAL))
                .mb(px(6.))
        };
        let distance = if p.meters {
            format!(
                "每移动 1 万像素，折合约 {:.2} 米",
                p.um_per_px as f64 / 100.
            )
        } else {
            "按屏幕像素统计，不估算实物距离".into()
        };
        let step = |value, cmd, label: &str| {
            b.button(label.to_string(), stats(cmd))
                .size(px(26.))
                .bg(rgb(PALE))
                .rounded_full()
                .hover(|s| s.bg(rgb(MIST)))
                .child(icon(value, 15., TEAL))
        };
        let size = if tight { 15. } else { 19. };
        let mut controls = col()
            .flex_1()
            .min_w(px(0.))
            .gap(px(16.))
            .child(
                tile()
                    .p(px(size))
                    .gap(px(4.))
                    .child(head("keyboard", "采集范围"))
                    .child(pref(
                        "键鼠统计",
                        tip,
                        p.enabled && !self.meter.failed,
                        A::Toggle,
                    ))
                    .child(line())
                    .child(pref(
                        "键位热图与快捷键",
                        "按位置汇总，忽略自动重复。不存文字和键序。",
                        p.keymap,
                        A::Map,
                    ))
                    .child(line())
                    .child(pref(
                        "按应用汇总",
                        "只保留程序名和次数，不保存窗口标题或路径。",
                        p.apps,
                        A::Apps,
                    )),
            )
            .child(
                tile()
                    .p(px(size))
                    .gap(px(9.))
                    .child(head("route", "移动距离"))
                    .child(
                        strip()
                            .child(b.option("估算距离", stats(A::Unit(true)), p.meters))
                            .child(b.option("屏幕像素", stats(A::Unit(false)), !p.meters)),
                    )
                    .child(txt(distance, 12.5, TEXT))
                    .when(p.meters, |e| {
                        e.child(
                            row()
                                .gap(px(7.))
                                .child(step("min", A::Calibration(-5), "减少换算比例"))
                                .child(
                                    bold(format!("{} µm / px", p.um_per_px), 14., INK)
                                        .font_family(LATIN),
                                )
                                .child(step("plus", A::Calibration(5), "增大换算比例"))
                                .child(div().flex_1())
                                .child(b.link("恢复默认", stats(A::ResetCalibration), "history")),
                        )
                    })
                    .child(txt(
                        "换算随鼠标速度和显示设置变化。调整只改变显示，不改像素原值。",
                        12.,
                        MUTED,
                    )),
            );
        if width > 780. {
            controls = controls.child(txt(
                "全天包含专注期间的活动，合计不会重复相加。",
                12.,
                MUTED,
            ));
        }
        let secondary=col().flex_1().min_w(px(0.)).gap(px(16.))
            .child(tile().p(px(size)).gap(px(10.)).child(head("mini","今日浮窗"))
                .child(txt("点击下方两项轮换指标，归舟会记住你的选择。",12.,MUTED))
                .child(row().gap(px(9.)).w_full().children(p.float.into_iter().enumerate().map(|(i,m)|b.light(m.label(),stats(A::PickFloat(i)),m.icon()).flex_1().h(px(38.)).px(px(5.)).child(icon("cycle",14.,TEAL)))))
                .child(b.solid("打开统计浮窗",stats(A::Mini),"mini").h(px(41.)))
                .child(line())
                .child(bold("累计按键提醒",14.,TEXT))
                .child(strip().children([(0,"关闭"),(1000,"1 千"),(5000,"5 千"),(10000,"1 万")].into_iter().map(|(v,text)|b.option(text,stats(A::Threshold(v)),p.milestones==v))))
                .child(txt("当天每达到一次设定间隔时提醒，不强制休息。",12.,MUTED)))
            .child(tile().p(px(size)).gap(px(8.)).child(head("folder","本机数据"))
                .child(txt("可手动导入 KeyStats Windows 的 JSON。导出只含每日总量，不含键位、应用名或任务。",12.,MUTED))
                .child(row().gap(px(7.)).child(b.light(if self.stats.importing{"读取中…"}else{"导入"},stats(A::Import),"import").h(px(36.)).flex_1())
                    .child(b.light("导出",stats(A::Export),"export").h(px(36.)).flex_1()))
                .when_some(self.stats.import_error.as_ref(),|e,s|e.child(txt(s.clone(),12.,RUST)))
                .child(row().justify_between().child(b.link("清除键位",stats(A::Ask(Confirm::EraseMaps)),""))
                    .child(b.link("清除应用",stats(A::Ask(Confirm::EraseApps)),""))
                    .child(b.button("清除全部统计",stats(A::Ask(Confirm::Erase))).h(px(30.)).px(px(5.)).hover(|s|s.bg(rgb(0xfbece3))).child(txt("清除全部",13.,RUST)))) );
        col()
            .gap(px(16.))
            .w_full()
            .child(
                row()
                    .justify_between()
                    .child(heading("键鼠偏好", 24.))
                    .child(b.link("返回统计", stats(A::View(Panel::Trend)), "back")),
            )
            .child(
                row()
                    .w_full()
                    .items_start()
                    .gap(px(17.))
                    .child(controls)
                    .child(secondary),
            )
    }
    fn stats_confirmation(&self, b: &Bus, question: Confirm) -> Div {
        let (title,details,action)=match question{
            Confirm::Erase=>("清除全部键鼠统计？","全天、当前轮次和历史专注里的键鼠数据都会清除。专注时长、茶歇、任务与念头会保留。此操作无法撤回。".into(),"确认清除"),
            Confirm::EraseMaps=>("清除键位明细？","将删除所有日期、所有轮次里的热图及组合键计数，并关闭这项明细。按键总数、应用和鼠标数据保留。".into(),"确认清除"),
            Confirm::EraseApps=>("清除应用排行？","所有应用名及其明细都会清除，并关闭应用统计。总量和键位统计保留。".into(),"确认清除"),
            Confirm::Import=>{
                let rows=&self.stats.import;
                let valid=rows.keys().filter(|d|!self.book.inputs.contains_key(d)).count();
                let first=rows.keys().next().map(|d|d.to_string()).unwrap_or_default();
                let last=rows.keys().next_back().map(|d|d.to_string()).unwrap_or_default();
                ("导入 KeyStats 汇总？",format!("日期范围 {first} 至 {last}。可新增 {valid} 天，已有数据的 {} 天会跳过。只导入每日总量，不补造小时、专注、键位或应用明细。",rows.len()-valid),"确认导入")
            }
        };
        center().w_full().pt(px(75.)).child(
            tile()
                .max_w(px(480.))
                .p(px(28.))
                .gap(px(16.))
                .child(heading(title, 24.))
                .child(txt(details, 14., TEXT))
                .child(
                    row()
                        .gap(px(12.))
                        .child(b.light("取消", stats(A::Cancel), "back").flex_1())
                        .child(b.solid(action, stats(A::Approve), "check").flex_1()),
                ),
        )
    }
}

impl Home {
    fn calendar_body(&self, b: &Bus, r: &Report, width: f32, tight: bool) -> Div {
        const PALETTE: [u32; 6] = [0xe9ede5, 0xd5e7d7, 0xaacdb3, 0x76ad8f, 0x47816a, 0x19584b];
        let nav = &self.stats;
        let year = nav.current_day().year();
        let today = date(now());
        let peak = r
            .columns
            .iter()
            .map(|c| c.value(nav.scope, nav.metric))
            .max()
            .unwrap_or(0)
            .max(1);
        let level = |v: u64| {
            if v == 0 {
                0
            } else {
                1 + ((v as f64 / peak as f64).sqrt() * 4.).round() as usize
            }
        };
        let gap = if tight { 2. } else { 3. };
        let pad = if tight { 13. } else { 19. };
        let cell = (((width - 2. * pad - 2.) / 6. - 18. - gap * 6.) / 7.)
            .floor()
            .clamp(9., 16.);
        let month_grid = |month: u32| {
            let start = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
            let offset = start.weekday().num_days_from_monday() as i64;
            let mut data = col().gap(px(gap));
            for week in 0..6 {
                let mut line = row().gap(px(gap));
                for day in 0..7 {
                    let date = start + chrono::Duration::days(week * 7 + day - offset);
                    if date.month() != month {
                        line = line.child(div().size(px(cell)));
                        continue;
                    }
                    if date > today {
                        line = line.child(
                            div()
                                .size(px(cell))
                                .rounded(px(3.))
                                .border_1()
                                .border_color(rgb(0xf0f0e9)),
                        );
                        continue;
                    }
                    let column = &r.columns[date.ordinal0() as usize];
                    let value = column.value(nav.scope, nav.metric);
                    let n = if nav.scope == Scope::All {
                        column.all
                    } else {
                        column.focus
                    };
                    let detail = if n.empty() {
                        "暂无记录".to_string()
                    } else {
                        readable(&n, nav.metric, &self.book.prefs.input)
                    };
                    let title = format!("{} 月 {} 日   {detail}", month, date.day());
                    let color = PALETTE[level(value).min(5)];
                    line = line.child(
                        b.button(title.clone(), stats(A::Drill(date)))
                            .tab_stop(false)
                            .size(px(cell))
                            .rounded(px(3.))
                            .bg(rgb(color))
                            .tooltip(tooltip(title))
                            .when(date == today, |e| e.border_2().border_color(rgb(MOUSE)))
                            .hover(|s| s.border_1().border_color(rgb(INK))),
                    );
                }
                data = data.child(line);
            }
            let this_month = today.year() == year && today.month() == month;
            col()
                .flex_1()
                .items_center()
                .gap(px(5.))
                .child(bold(
                    format!("{month} 月"),
                    12.,
                    if this_month { MOUSE } else { MUTED },
                ))
                .child(data)
        };
        let total = r.summary.n.value(nav.metric);
        let avg = if r.days == 0 {
            0
        } else {
            total / r.days as u64
        };
        let tip = if r.days > 0 {
            format!(
                "{} 个活动日   ·   日均 {}",
                r.days,
                chart_label(avg, nav.metric, &self.book.prefs.input)
            )
        } else {
            "选一天查看小时分布".into()
        };
        tile()
            .w_full()
            .p(px(pad))
            .gap(px(if tight { 11. } else { 15. }))
            .child(
                row()
                    .justify_between()
                    .child(
                        row()
                            .gap(px(11.))
                            .child(bold(nav.metric.label(), 15., INK))
                            .child(txt(tip, 12.5, MUTED)),
                    )
                    .child(
                        row()
                            .gap(px(4.))
                            .child(txt("少", 11., MUTED))
                            .children(
                                PALETTE
                                    .into_iter()
                                    .map(|c| div().size(px(11.)).bg(rgb(c)).rounded(px(3.))),
                            )
                            .child(txt("多", 11., MUTED)),
                    ),
            )
            .child(row().w_full().children((1..=6).map(month_grid)))
            .child(row().w_full().children((7..=12).map(month_grid)))
            .child(
                row()
                    .justify_between()
                    .child(txt(
                        "每行从周一到周日，点击方格可查看当天明细。",
                        12.,
                        MUTED,
                    ))
                    .child(legend("今日", MOUSE)),
            )
    }
}
