//! Navigation, date ranges and user actions for the native activity view.
use crate::{
    Book, Command, Home, Page, Phase, Sec, counter, date, keystats_import,
    metrics::{Counts, Days, Metric, Sheet, Summary, compact_metric, number, units},
    now, stopwatch,
};
use chrono::{Datelike, Duration, NaiveDate};
use gpui::{Context, PathPromptOptions, Window};
use std::{collections::BTreeMap, io::Read, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Focus,
    Live,
    Record(usize),
}
impl Scope {
    pub fn session(self) -> bool {
        matches!(self, Self::Live | Self::Record(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Panel {
    #[default]
    Trend,
    Keys,
    Apps,
    Calendar,
    Options,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Period {
    #[default]
    Day,
    Week,
    Month,
    All,
}
impl Period {
    pub fn length(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
            Self::All => 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    Erase,
    Import,
    EraseMaps,
    EraseApps,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsAction {
    Open(Scope),
    FromDate(NaiveDate),
    Drill(NaiveDate),
    View(Panel),
    Scope(Scope),
    Period(Period),
    Shift(i64),
    Today,
    Metric(Metric),
    Bars(bool),
    Toggle,
    Map,
    Apps,
    Unit(bool),
    Calibration(i32),
    ResetCalibration,
    Preferences,
    PickFloat(usize),
    Mini,
    Threshold(u64),
    Ask(Confirm),
    Cancel,
    Approve,
    Import,
    Export,
    Copy,
}

pub type Imported = BTreeMap<NaiveDate, keystats_import::ImportDay>;

#[derive(Default)]
pub struct Nav {
    pub scope: Scope,
    pub panel: Panel,
    pub period: Period,
    pub anchor: Option<NaiveDate>,
    pub metric: Metric,
    pub line: bool,
    pub back: Page,
    pub saved_dialog: Option<crate::Dialog>,
    pub saved_compact: bool,
    pub mini: bool,
    pub confirm: Option<Confirm>,
    pub import: Imported,
    pub importing: bool,
    pub import_error: Option<String>,
}
impl Nav {
    pub fn go_back_one(&mut self) -> bool {
        if self.confirm.take().is_some() {
            self.import.clear();
            return true;
        }
        if self.panel == Panel::Options {
            self.panel = Panel::Trend;
            return true;
        }
        false
    }
    pub fn current_day(&self) -> NaiveDate {
        self.anchor.unwrap_or_else(|| date(now()))
    }
}
#[derive(Debug, Default)]
pub struct Column {
    pub label: String,
    pub detail: String,
    pub all: Counts,
    pub focus: Counts,
    pub day: Option<NaiveDate>,
    pub live: bool,
}
impl Column {
    pub fn value(&self, scope: Scope, metric: Metric) -> u64 {
        if scope == Scope::All {
            self.all.value(metric)
        } else {
            self.focus.value(metric)
        }
    }
}
#[derive(Debug, Default)]
pub struct Report {
    pub summary: Summary,
    pub focus: Counts,
    pub all: Counts,
    pub columns: Vec<Column>,
    pub caption: String,
    pub has_data: bool,
    pub imported: bool,
    pub prior: Option<Counts>,
    pub days: usize,
    pub step_minutes: u64,
}
fn shift(day: NaiveDate, delta: i64) -> NaiveDate {
    day.checked_add_signed(Duration::days(delta.clamp(-1_000_000, 1_000_000)))
        .unwrap_or(day)
}
fn scan_focus(
    book: &Book,
    from: NaiveDate,
    to: NaiveDate,
    mut visit: impl FnMut(NaiveDate, &Sheet),
) {
    for session in book.history.iter().chain(book.active.iter()) {
        if let Some(s) = session.input.as_ref() {
            for (&d, sheet) in s.days.range(from..=to) {
                visit(d, sheet);
            }
        }
    }
}
fn day_columns(d: NaiveDate) -> Vec<Column> {
    let hour = crate::metrics::date_hour(now()).1;
    (0..24u8)
        .map(|h| Column {
            label: format!("{h:02}"),
            detail: format!("{h:02}:00 – {:02}:00", h + 1),
            live: d == date(now()) && h == hour,
            ..Default::default()
        })
        .collect()
}
impl Report {
    fn year(book: &Book, nav: &Nav) -> Self {
        let today = date(now());
        let year = nav.current_day().year();
        let Some(from) = NaiveDate::from_ymd_opt(year, 1, 1) else {
            return Self::default();
        };
        let Some(to) = NaiveDate::from_ymd_opt(year, 12, 31) else {
            return Self::default();
        };
        let mut out = Self {
            caption: format!("{year} 年"),
            columns: (0..to.ordinal())
                .map(|i| {
                    let d = shift(from, i64::from(i));
                    Column {
                        day: Some(d),
                        all: book.input_day(d),
                        live: d == today,
                        ..Default::default()
                    }
                })
                .collect(),
            ..Default::default()
        };
        scan_focus(book, from, to, |day, s| {
            out.columns[day.ordinal0() as usize].focus.add(&s.total.n)
        });
        for c in &out.columns {
            out.all.add(&c.all);
            out.focus.add(&c.focus);
            if c.value(nav.scope, nav.metric) > 0 {
                out.days += 1;
            }
        }
        out.summary.n = if nav.scope == Scope::All {
            out.all
        } else {
            out.focus
        };
        out.has_data = !out.summary.n.empty();
        out
    }
    pub fn build(book: &Book, nav: &Nav) -> Self {
        if nav.panel == Panel::Calendar && !nav.scope.session() {
            return Self::year(book, nav);
        }
        let merge = |dst: &mut Summary, src: &Summary| {
            if matches!(nav.panel, Panel::Keys | Panel::Apps) {
                dst.merge(src)
            } else {
                dst.n.add(&src.n)
            }
        };
        if nav.scope.session() {
            let s = match nav.scope {
                Scope::Live => book.active.as_ref(),
                Scope::Record(i) => book.history.get(i),
                _ => None,
            };
            let mut report = Self::default();
            let Some(s) = s else { return report };
            report.caption = s.title.clone();
            let Some(log) = &s.input else { return report };
            report.has_data = true;
            for d in log.days.values() {
                merge(&mut report.summary, &d.total);
            }
            report.focus = report.summary.n;
            report.all = report.focus;
            let minutes = (s.work().max(0) as u64 / 60 + 1).max(5).max(
                log.minutes
                    .last_key_value()
                    .map_or(0, |(&m, _)| u64::from(m) + 1),
            );
            let step = minutes.div_ceil(24);
            report.step_minutes = step;
            let slots = minutes.div_ceil(step);
            report.columns = (0..slots)
                .map(|n| {
                    let a = n * step + 1;
                    let b = ((n + 1) * step).min(minutes);
                    Column {
                        label: format!("{a}"),
                        detail: if a == b {
                            format!("第 {a} 分钟")
                        } else {
                            format!("第 {a}–{b} 分钟")
                        },
                        live: nav.scope == Scope::Live && n + 1 == slots,
                        ..Default::default()
                    }
                })
                .collect();
            for (&minute, counts) in &log.minutes {
                if let Some(c) = report.columns.get_mut((u64::from(minute) / step) as usize) {
                    c.focus.add(counts);
                    c.all.add(counts);
                }
            }
            return report;
        }
        let today = date(now());
        let until = if nav.period == Period::All {
            today
        } else {
            nav.current_day().min(today)
        };
        let len = nav.period.length();
        let from = if len > 0 {
            shift(until, 1 - len)
        } else {
            book.inputs
                .keys()
                .next()
                .copied()
                .unwrap_or(until)
                .min(until)
        };
        let count = until.signed_duration_since(from).num_days().max(0) + 1;
        let step = if len > 0 {
            1
        } else {
            (count as u64).div_ceil(30) as i64
        };
        let slots = (count as u64).div_ceil(step as u64) as i64;
        let mut result = Self {
            caption: if len == 1 {
                format!(
                    "{} 月 {} 日   {}",
                    until.month(),
                    until.day(),
                    crate::view::weekday(until)
                )
            } else if from.year() != until.year() {
                format!("{} – {}", from.format("%y/%m/%d"), until.format("%y/%m/%d"))
            } else {
                format!("{} – {}", from.format("%m/%d"), until.format("%m/%d"))
            },
            columns: if len == 1 {
                day_columns(until)
            } else {
                (0..slots)
                    .map(|i| {
                        let d = shift(from, i * step);
                        let end = shift(d, step - 1).min(until);
                        Column {
                            label: format!("{}/{}", d.month(), d.day()),
                            day: (d == end).then_some(d),
                            detail: if d == end {
                                format!("{} 月 {} 日", d.month(), d.day())
                            } else {
                                format!("{} – {}", d.format("%m/%d"), end.format("%m/%d"))
                            },
                            live: end == today,
                            ..Default::default()
                        }
                    })
                    .collect()
            },
            ..Default::default()
        };
        let fill = |columns: &mut Vec<Column>, d: NaiveDate, sheet: &Sheet, focus: bool| {
            let mut add = |i: usize, n: &Counts| {
                if let Some(c) = columns.get_mut(i) {
                    if focus {
                        c.focus.add(n);
                    } else {
                        c.all.add(n);
                    }
                }
            };
            if len == 1 {
                for (&hour, n) in &sheet.hours {
                    add(hour as usize, n);
                }
            } else {
                add(
                    (d.signed_duration_since(from).num_days() / step) as usize,
                    &sheet.total.n,
                );
            }
        };
        for (&d, sheet) in book.inputs.range(from..=until) {
            result.all.add(&sheet.total.n);
            if nav.scope == Scope::All {
                result.days += 1;
                result.imported |= sheet.imported;
                merge(&mut result.summary, &sheet.total);
            }
            fill(&mut result.columns, d, sheet, false);
        }
        let mut focus_days = std::collections::BTreeSet::new();
        scan_focus(book, from, until, |d, sheet| {
            result.focus.add(&sheet.total.n);
            if nav.scope == Scope::Focus {
                focus_days.insert(d);
                merge(&mut result.summary, &sheet.total);
            }
            fill(&mut result.columns, d, sheet, true);
        });
        if nav.scope == Scope::Focus {
            result.days = focus_days.len();
        }
        result.has_data = result.days > 0;
        if len > 0 {
            let prior_from = shift(from, -len);
            let prior_end = shift(from, -1);
            if prior_from <= prior_end {
                if nav.scope == Scope::All {
                    for s in book.inputs.range(prior_from..=prior_end).map(|(_, s)| s) {
                        result.prior.get_or_insert_default().add(&s.total.n);
                    }
                } else {
                    scan_focus(book, prior_from, prior_end, |_, s| {
                        result.prior.get_or_insert_default().add(&s.total.n)
                    });
                }
            }
        }
        result
    }
}

fn load_import(path: &Path) -> anyhow::Result<Imported> {
    const LIMIT: u64 = 64 * 1024 * 1024;
    anyhow::ensure!(
        path.extension()
            .and_then(|v| v.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json")),
        "请选择 KeyStats 的 JSON 文件。"
    );
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= LIMIT, "文件超过 64 MB，请分批导入。");
    let incoming = keystats_import::parse(&bytes)?;
    anyhow::ensure!(
        incoming.len() <= 20000
            && incoming
                .iter()
                .all(|(d, v)| *d <= date(now()) && v.pixels <= 1e13 && v.ticks <= 1e13),
        "文件含有未来日期或异常数值，请核对后再导入。"
    );
    Ok(incoming)
}

pub fn merge_import(days: &mut Days, data: Imported) -> usize {
    let mut count = 0;
    for (d, row) in data {
        if days.contains_key(&d) {
            continue;
        }
        let n = Counts {
            keys: row.keys,
            buttons: row.buttons,
            travel: (row.pixels * 1000.).round() as u64,
            wheel: [(row.ticks * 120.).round() as u64, 0],
            peak_keys: row.peak_keys,
            peak_clicks: row.peak_clicks,
        };
        if !n.empty() {
            days.insert(
                d,
                Sheet {
                    total: Summary {
                        n,
                        ..Default::default()
                    },
                    imported: true,
                    ..Default::default()
                },
            );
            count += 1;
        }
    }
    count
}

pub fn export_json(days: &Days) -> anyhow::Result<Vec<u8>> {
    use serde_json::json;
    let mut history = BTreeMap::new();
    for (day, s) in days {
        let n = s.total.n;
        history.insert(day.to_string(),json!({"date":day.to_string(),"keyPresses":n.keys,
            "leftClicks":n.buttons[0],"rightClicks":n.buttons[1],"middleClicks":n.buttons[2],
            "sideBackClicks":n.buttons[3],"sideForwardClicks":n.buttons[4],
            "mouseDistance":n.travel as f64/1000.,"scrollDistance":n.value(Metric::Wheel) as f64/120.,
            "peakKPS":n.peak_keys,"peakCPS":n.peak_clicks}));
    }
    Ok(serde_json::to_vec_pretty(
        &json!({"version":1,"scope":"currentDevice","history":history}),
    )?)
}

impl Home {
    pub fn is_working(&self) -> bool {
        self.book
            .active
            .as_ref()
            .is_some_and(|s| s.phase == Phase::Work)
    }
    pub fn stats_tip(&self) -> String {
        let p = &self.book.prefs.input;
        let n = self.book.input_day(date(now()));
        let status = if self.meter.failed {
            "统计不可用".to_string()
        } else if p.enabled {
            format!("今日 {} 键 · {} 次点击", number(n.keys), number(n.clicks()))
        } else {
            "键鼠统计已暂停".to_owned()
        };
        let mut tip = format!("归舟  ·  {status}");
        if let Some(s) = &self.book.active {
            tip.push_str(&format!("\n{}  {}", s.phase_label(), stopwatch(s.work())));
            if let Some(log) = &s.input {
                let c = log.counts();
                tip.push_str(&format!(
                    "    本轮 {} 键 · {} 击",
                    number(c.keys),
                    number(c.clicks())
                ));
            }
        }
        tip.push_str("\n单击展开，右键查看键鼠与退出");
        tip
    }
    pub fn collect_inputs(&mut self, t: Sec) -> bool {
        let (queue, live, focus) = counter::drain();
        let changed = !queue.is_empty();
        for sample in queue {
            self.meter.push(&mut self.book, sample);
        }
        if let Some(milestone) = self.meter.last_milestone.take() {
            self.bridge.milestone(milestone);
        }
        self.meter.live(t, live, focus) || changed
    }

    fn choose_import(&mut self, cx: &mut Context<Self>) {
        if self.stats.importing {
            return;
        }
        self.stats.importing = true;
        self.stats.import_error = None;
        let task = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择 KeyStats Windows 导出的 JSON".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = match task.await {
                Ok(Ok(Some(paths))) if !paths.is_empty() => {
                    let path = paths[0].clone();
                    cx.background_executor()
                        .spawn(async move { load_import(&path).map(Some) })
                        .await
                }
                Ok(Ok(_)) => Ok(None),
                _ => Err(anyhow::anyhow!("无法打开文件选择窗口。")),
            };
            let _ = this.update(cx, |h, cx| {
                h.stats.importing = false;
                if h.page == Page::Stats && h.stats.panel == Panel::Options {
                    match result {
                        Ok(Some(data)) => {
                            h.stats.import = data;
                            h.stats.confirm = Some(Confirm::Import);
                            h.reset_scroll();
                        }
                        Err(e) => h.stats.import_error = Some(e.to_string()),
                        _ => {}
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn export_counts(&mut self, cx: &mut Context<Self>) {
        if self.book.inputs.is_empty() {
            self.say("还没有可以导出的统计");
            return;
        }
        let Ok(bytes) = export_json(&self.book.inputs) else {
            self.say("生成导出文件失败");
            return;
        };
        let path = self.store.dir.join(format!(
            "Stillboat-{}.json",
            chrono::Local::now().format("%Y%m%d-%H%M%S")
        ));
        let result = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(&bytes)?;
                f.sync_all()
            });
        match result {
            Ok(()) => {
                self.say("已导出每日汇总");
                cx.reveal_path(&path);
            }
            Err(_) => self.say("导出失败，请稍后重试"),
        }
    }
    pub fn stats_action(
        &mut self,
        action: StatsAction,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> (bool, bool) {
        use StatsAction::*;
        let mut save = false;
        let mut wipe = false;
        let mut configure = false;
        let mut reset = true;
        match action {
            Preferences => {
                self.stats_action(Open(crate::activity::Scope::All), w, cx);
                self.stats.panel = Panel::Options;
            }
            Open(scope) | Scope(scope) => {
                if matches!(action, Open(_)) {
                    if self.page != Page::Stats {
                        self.stats.back = self.page;
                        self.stats.saved_dialog = self.dialog.take();
                        self.stats.saved_compact = self.return_compact;
                    }
                    self.return_compact = false;
                    self.stats.panel = Panel::Trend;
                    self.stats.anchor = match scope {
                        crate::activity::Scope::Record(i) => {
                            self.book.history.get(i).map(|s| date(s.started))
                        }
                        _ => None,
                    };
                    self.stats.period = crate::activity::Period::Day;
                    self.stats.confirm = None;
                    self.stats.import.clear();
                    self.stats.import_error = None;
                    self.page = Page::Stats;
                    if !self.bridge.main.foreground() || self.compact {
                        self.expand();
                    }
                    self.focus.focus(w, cx);
                }
                self.stats.scope = scope;
                if scope.session() && self.stats.panel == Panel::Calendar {
                    self.stats.panel = Panel::Trend;
                }
            }
            FromDate(day) => {
                self.stats_action(Open(crate::activity::Scope::All), w, cx);
                self.stats.anchor = Some(day);
            }
            Drill(day) => {
                self.stats.panel = Panel::Trend;
                self.stats.period = crate::activity::Period::Day;
                self.stats.anchor = Some(day);
            }
            View(panel) => {
                if panel == Panel::Calendar && self.stats.scope.session() {
                    self.stats.scope = crate::activity::Scope::Focus;
                }
                self.stats.panel = panel;
                if panel == Panel::Keys {
                    self.stats.metric = crate::metrics::Metric::Keys;
                }
                self.stats.confirm = None;
                self.stats.import.clear();
                self.stats.import_error = None;
            }
            Period(span) => {
                self.stats.period = span;
                self.stats.anchor = None;
            }
            Shift(direction) => {
                let len = self.stats.period.length().max(1);
                let today = date(now());
                let day = if self.stats.panel == Panel::Calendar {
                    let year = (self.stats.current_day().year() + direction.signum() as i32).max(1);
                    NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(today)
                } else {
                    shift(self.stats.current_day(), direction * len)
                };
                self.stats.anchor = (day < today).then_some(day);
            }
            Today => self.stats.anchor = None,
            Metric(metric) => {
                self.stats.metric = metric;
                if self.stats.panel == Panel::Keys && metric != crate::metrics::Metric::Keys {
                    self.stats.panel = Panel::Trend;
                }
                reset = false;
            }
            Bars(line) => {
                self.stats.line = line;
                reset = false;
            }
            Toggle => {
                let p = &mut self.book.prefs.input;
                p.enabled = self.meter.failed || !p.enabled;
                self.meter.stop();
                configure = true;
                reset = false;
            }
            Map => {
                let p = &mut self.book.prefs.input;
                p.keymap = !p.keymap;
                configure = true;
                reset = false;
            }
            Apps => {
                let p = &mut self.book.prefs.input;
                p.apps = !p.apps;
                configure = true;
                reset = false;
            }
            Unit(meters) => {
                self.book.prefs.input.meters = meters;
                save = true;
                reset = false;
            }
            Calibration(step) => {
                let p = &mut self.book.prefs.input;
                p.um_per_px = (p.um_per_px as i32 + step).clamp(1, 10000) as u32;
                save = true;
                reset = false;
            }
            ResetCalibration => {
                self.book.prefs.input.um_per_px = 50;
                save = true;
                reset = false;
            }
            PickFloat(index) => {
                let p = &mut self.book.prefs.input;
                let i = index.min(1);
                p.float[i] = p.float[i].next();
                if p.float[i] == p.float[1 - i] {
                    p.float[i] = p.float[i].next();
                }
                save = true;
                reset = false;
            }
            Mini => {
                if !self.bubble.exists() {
                    self.say("浮窗暂时不可用");
                } else {
                    self.stats.mini = true;
                    self.compact = true;
                    self.bridge.main.minimize();
                }
            }
            Threshold(n) => {
                self.book.prefs.input.milestones = n;
                save = true;
                reset = false;
            }
            Ask(q) => self.stats.confirm = Some(q),
            Cancel => {
                self.stats.confirm = None;
                self.stats.import.clear();
            }
            Approve => {
                if let Some(confirm) = self.stats.confirm.take() {
                    match confirm {
                        Confirm::Erase => {
                            self.book.clear_inputs();
                            self.meter.reset_phase();
                            self.meter.stop();
                            self.bridge.set_input(crate::metrics::InputPrefs {
                                enabled: false,
                                ..Default::default()
                            });
                            configure = true;
                            wipe = true;
                            self.say("键鼠统计已清除，专注记录已保留");
                        }
                        Confirm::Import => {
                            let count = merge_import(
                                &mut self.book.inputs,
                                std::mem::take(&mut self.stats.import),
                            );
                            self.say(format!("已导入 {count} 天，重复日期已跳过"));
                            self.stats.period = crate::activity::Period::All;
                            self.stats.scope = crate::activity::Scope::All;
                            self.stats.panel = Panel::Trend;
                        }
                        Confirm::EraseApps | Confirm::EraseMaps => {
                            let apps = confirm == Confirm::EraseApps;
                            let erase = |day: &mut Sheet| {
                                if apps {
                                    day.total.apps.clear()
                                } else {
                                    day.total.keys.clear();
                                    day.total.combos.clear()
                                }
                            };
                            self.book.inputs.values_mut().for_each(erase);
                            for s in self
                                .book
                                .history
                                .iter_mut()
                                .chain(self.book.active.iter_mut())
                            {
                                if let Some(log) = &mut s.input {
                                    log.days.values_mut().for_each(erase);
                                }
                            }
                            if apps {
                                self.book.prefs.input.apps = false;
                            } else {
                                self.book.prefs.input.keymap = false;
                            }
                            self.meter.reset_phase();
                            configure = true;
                            wipe = true;
                            self.say("明细已清除并关闭，合计已保留");
                        }
                    }
                    save = true;
                }
            }
            Import => {
                self.choose_import(cx);
                reset = false;
            }
            Export => {
                self.export_counts(cx);
                reset = false;
            }
            Copy => {
                let report = Report::build(&self.book, &self.stats);
                let subject = match self.stats.scope {
                    crate::activity::Scope::All => "全天",
                    crate::activity::Scope::Focus => "仅专注",
                    crate::activity::Scope::Live => "本轮",
                    crate::activity::Scope::Record(_) => "该次专注",
                };
                let mut lines = vec![format!("{} · {subject}键鼠统计", report.caption)];
                for metric in crate::metrics::METRICS {
                    let (val, u) = units(
                        report.summary.n.value(metric),
                        metric,
                        &self.book.prefs.input,
                    );
                    lines.push(format!("{}  {val} {u}", metric.label()));
                }
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(lines.join("\n")));
                self.say("已复制当前汇总");
                reset = false;
            }
        }
        if configure {
            self.meter.failed = !self.bridge.set_input(self.book.prefs.input);
            counter::working(self.is_working());
            if self.is_working()
                && self.book.prefs.input.enabled
                && !self.meter.failed
                && let Some(s) = &mut self.book.active
            {
                s.input.get_or_insert_default();
            }
            save = true;
        }
        if reset {
            self.reset_scroll();
        }
        (save, wipe)
    }
    pub fn float_numbers(&self) -> [String; 2] {
        let p = &self.book.prefs.input;
        let day = self.book.input_day(date(now()));
        p.float.map(|m| compact_metric(m, &day, p))
    }
}

pub fn run_label(n: &Counts) -> String {
    format!("{} 键 · {} 击", number(n.keys), number(n.clicks()))
}

pub fn stats(action: StatsAction) -> Command {
    Command::Stats(action)
}
