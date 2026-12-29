//! Persistent input statistics. No input event, window title, pointer position,
//! or order of keys is part of the journal. Sessions are a subset of the day.
use crate::session::{Book, Phase, Sec, Session};
use chrono::{Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Metric {
    #[default]
    Keys,
    Clicks,
    Travel,
    Wheel,
}
pub const METRICS: [Metric; 4] = [Metric::Keys, Metric::Clicks, Metric::Travel, Metric::Wheel];

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keys => "键盘按键",
            Self::Clicks => "鼠标点击",
            Self::Travel => "指针移动",
            Self::Wheel => "滚轮滚动",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Keys => "keyboard",
            Self::Clicks => "mouse",
            Self::Travel => "route",
            Self::Wheel => "wheel",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Keys => Self::Clicks,
            Self::Clicks => Self::Travel,
            Self::Travel => Self::Wheel,
            Self::Wheel => Self::Keys,
        }
    }
}

#[derive(Clone, Debug, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct InputPrefs {
    pub enabled: bool,
    pub keymap: bool,
    pub apps: bool,
    pub meters: bool,
    /// Micrometres of estimated physical movement per pixel of pointer travel.
    pub um_per_px: u32,
    pub float: [Metric; 2],
    pub milestones: u64,
}
impl Default for InputPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            keymap: false,
            apps: false,
            meters: true,
            um_per_px: 50,
            float: [Metric::Keys, Metric::Clicks],
            milestones: 0,
        }
    }
}
impl InputPrefs {
    pub fn sanitize(&mut self) {
        self.um_per_px = self.um_per_px.clamp(1, 10_000);
        if self.float[0] == self.float[1] {
            self.float[1] = self.float[0].next();
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Default, Copy, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct Counts {
    pub keys: u64,
    pub buttons: [u64; 5],
    /// Thousandths of screen pixels. Round only on display.
    pub travel: u64,
    /// Absolute wheel deltas in units of 1/120 detent. Vertical, horizontal.
    pub wheel: [u64; 2],
    pub peak_keys: u32,
    pub peak_clicks: u32,
}
impl Counts {
    pub fn clicks(&self) -> u64 {
        self.buttons.iter().copied().fold(0, u64::saturating_add)
    }
    pub fn value(&self, m: Metric) -> u64 {
        match m {
            Metric::Keys => self.keys,
            Metric::Clicks => self.clicks(),
            Metric::Travel => self.travel,
            Metric::Wheel => self.wheel[0].saturating_add(self.wheel[1]),
        }
    }
    pub fn empty(&self) -> bool {
        self.keys == 0 && self.clicks() == 0 && self.travel == 0 && self.wheel == [0, 0]
    }
    pub fn add(&mut self, other: &Self) {
        self.keys = self.keys.saturating_add(other.keys);
        for (a, b) in self.buttons.iter_mut().zip(other.buttons) {
            *a = a.saturating_add(b);
        }
        self.travel = self.travel.saturating_add(other.travel);
        for (a, b) in self.wheel.iter_mut().zip(other.wheel) {
            *a = a.saturating_add(b);
        }
        self.peak_keys = self.peak_keys.max(other.peak_keys);
        self.peak_clicks = self.peak_clicks.max(other.peak_clicks);
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Summary {
    pub n: Counts,
    /// Optional US-layout physical key positions. Never a character string.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<u16, u64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub combos: BTreeMap<u16, u64>,
    /// Only executable base names, never titles, paths, or per-app key maps.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub apps: BTreeMap<String, Counts>,
}

fn add_histogram(dst: &mut BTreeMap<u16, u64>, src: &BTreeMap<u16, u64>) {
    for (&k, &n) in src {
        let v = dst.entry(k).or_default();
        *v = v.saturating_add(n);
    }
}
impl Summary {
    pub fn merge(&mut self, other: &Self) {
        self.n.add(&other.n);
        add_histogram(&mut self.keys, &other.keys);
        add_histogram(&mut self.combos, &other.combos);
        for (app, counts) in &other.apps {
            self.apps.entry(app.clone()).or_default().add(counts);
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub total: Summary,
    /// Only numeric intensities at hour resolution. No hourly key identities.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hours: BTreeMap<u8, Counts>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
}
pub type Days = BTreeMap<NaiveDate, Sheet>;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FocusLog {
    pub days: Days,
    /// Minute along the session's effective work clock, not a wall-clock trace.
    pub minutes: BTreeMap<u32, Counts>,
}

pub fn date_hour(t: Sec) -> (NaiveDate, u8) {
    let at = Local
        .timestamp_opt(t, 0)
        .single()
        .unwrap_or_else(Local::now);
    (at.date_naive(), at.hour() as u8)
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speed {
    pub keys: u32,
    pub clicks: u32,
}

/// One commutative set of increments. The input source drains at the earlier
/// of a clock tick or a UI transition. No individual event queue is retained.
#[derive(Default, Debug)]
pub struct Batch {
    pub at: Sec,
    pub summary: Summary,
    pub focus_peak: Speed,
}

impl Sheet {
    fn add(&mut self, hour: u8, s: &Summary) {
        self.total.merge(s);
        self.hours.entry(hour).or_default().add(&s.n);
    }
}
impl FocusLog {
    pub fn counts(&self) -> Counts {
        let mut out = Counts::default();
        for d in self.days.values() {
            out.add(&d.total.n);
        }
        out
    }
    fn commit(&mut self, frame: &WorkBucket) {
        self.days
            .entry(frame.day)
            .or_default()
            .add(frame.hour, &frame.data);
        self.minutes
            .entry(frame.minute)
            .or_default()
            .add(&frame.data.n);
    }
}

struct WorkBucket {
    at: Sec,
    day: NaiveDate,
    hour: u8,
    minute: u32,
    data: Summary,
}

/// A short-lived prefix plus aggregate buckets covers the coach's maximum
/// look-back (150s evidence + 180s pending). Neither is serializable. Replaying
/// the suffix, rather than subtracting totals, also restores corrected peaks.
#[derive(Default)]
struct Correction {
    prefix: Option<FocusLog>,
    tail: VecDeque<WorkBucket>,
}

impl Correction {
    fn add(&mut self, log: &mut FocusLog, frame: WorkBucket, lookback: Sec) {
        let prefix = self.prefix.get_or_insert_with(|| log.clone());
        while self
            .tail
            .front()
            .is_some_and(|b| b.at < frame.at - lookback)
        {
            if let Some(old) = self.tail.pop_front() {
                prefix.commit(&old);
            }
        }
        log.commit(&frame);
        if let Some(last) = self.tail.back_mut()
            && last.at == frame.at
            && last.day == frame.day
            && last.hour == frame.hour
            && last.minute == frame.minute
        {
            last.data.merge(&frame.data);
        } else {
            self.tail.push_back(frame);
        }
    }
    fn rewind(&mut self, log: &mut FocusLog, from: Sec) {
        if let Some(mut prefix) = self.prefix.take() {
            for delta in self.tail.drain(..).filter(|b| b.at < from) {
                prefix.commit(&delta);
            }
            *log = prefix;
        }
    }
}

#[derive(Default)]
pub struct Meter {
    correction: Correction,
    pub speed: Speed,
    pub focus_speed: Speed,
    pub dirty: bool,
    pub failed: bool,
    /// Tiny strip chart, just total rates, never persisted.
    pub recent: VecDeque<(Sec, Speed)>,
    pub recent_focus: VecDeque<(Sec, Speed)>,
    pub last_milestone: Option<u64>,
}
impl Meter {
    pub fn reset_phase(&mut self) {
        self.correction = Correction::default();
        self.focus_speed = Speed::default();
        self.recent_focus.clear();
    }
    pub fn rewind(&mut self, session: &mut Session, from: Sec) {
        if let Some(log) = session.input.as_mut() {
            self.correction.rewind(log, from);
        }
        self.reset_phase();
    }
    pub fn push(&mut self, book: &mut Book, mut batch: Batch) {
        if batch.summary.n.empty() || !book.prefs.input.enabled {
            return;
        }
        let (day, hour) = date_hour(batch.at);
        let sheet = book.inputs.entry(day).or_default();
        let before = sheet.total.n.keys;
        sheet.add(hour, &batch.summary);
        self.dirty = true;
        let mark = book.prefs.input.milestones;
        let after = sheet.total.n.keys;
        if mark > 0 && before / mark != after / mark {
            self.last_milestone = Some(after / mark * mark);
        }
        if let Some(s) = &mut book.active
            && s.phase == Phase::Work
            && batch.at >= s.started
        {
            batch.summary.n.peak_keys = batch.focus_peak.keys;
            batch.summary.n.peak_clicks = batch.focus_peak.clicks;
            let dt = (batch.at - s.cursor).clamp(0, 30);
            let minute = ((s.work() + dt).max(0) / 60).min(u32::MAX as i64) as u32;
            let frame = WorkBucket {
                at: batch.at,
                day,
                hour,
                minute,
                data: batch.summary,
            };
            self.correction.add(
                s.input.get_or_insert_with(FocusLog::default),
                frame,
                (book.prefs.idle_after + 4).max(360),
            );
        }
    }
    fn plot(series: &mut VecDeque<(Sec, Speed)>, at: Sec, speed: Speed) {
        if series.back().is_some_and(|(t, _)| *t > at) {
            series.clear();
        }
        while series.front().is_some_and(|(t, _)| *t <= at - 60) {
            series.pop_front();
        }
        if speed != Speed::default() {
            if let Some((t, last)) = series.back_mut()
                && at == *t
            {
                last.keys = last.keys.max(speed.keys);
                last.clicks = last.clicks.max(speed.clicks);
            } else {
                series.push_back((at, speed));
            }
        }
    }
    pub fn live(&mut self, at: Sec, global: Speed, focus: Speed) -> bool {
        let changed = self.speed != global || self.focus_speed != focus;
        let was_live = !self.recent.is_empty();
        self.speed = global;
        self.focus_speed = focus;
        Self::plot(&mut self.recent, at, global);
        Self::plot(&mut self.recent_focus, at, focus);
        changed || (was_live && self.recent.is_empty())
    }
    pub fn stop(&mut self) {
        self.speed = Speed::default();
        self.focus_speed = Speed::default();
        self.recent.clear();
        self.recent_focus.clear();
        self.last_milestone = None;
    }
}

impl Book {
    pub fn input_day(&self, day: NaiveDate) -> Counts {
        self.inputs.get(&day).map(|s| s.total.n).unwrap_or_default()
    }
    pub fn input_focus(&self, day: NaiveDate) -> Counts {
        let mut out = Counts::default();
        for s in self.history.iter().chain(self.active.iter()) {
            if let Some(sheet) = s.input.as_ref().and_then(|f| f.days.get(&day)) {
                out.add(&sheet.total.n);
            }
        }
        out
    }
    pub fn clear_inputs(&mut self) {
        self.inputs.clear();
        for s in self.history.iter_mut().chain(self.active.iter_mut()) {
            s.input = None;
        }
        if self.prefs.input.enabled
            && let Some(s) = &mut self.active
            && s.phase == Phase::Work
        {
            s.input = Some(FocusLog::default());
        }
    }
}

pub fn number(n: u64) -> String {
    let raw = n.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (i, ch) in raw.chars().enumerate() {
        if i != 0 && (raw.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
pub fn decimal(n: f64) -> String {
    if n > 0. && n < 0.01 {
        return "<0.01".into();
    }
    if n >= 1000. {
        return number(n.round() as u64);
    }
    let s = if n < 10. {
        format!("{n:.2}")
    } else {
        format!("{n:.1}")
    };
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
pub fn units(raw: u64, metric: Metric, p: &InputPrefs) -> (String, &'static str) {
    match metric {
        Metric::Keys | Metric::Clicks => (number(raw), "次"),
        Metric::Wheel => (decimal(raw as f64 / 120.), "格"),
        Metric::Travel if p.meters => {
            let m = raw as f64 * p.um_per_px as f64 / 1_000_000_000.;
            if m >= 1000. {
                (decimal(m / 1000.), "km")
            } else if m > 0. && m < 1. {
                (decimal(m * 100.), "cm")
            } else {
                (decimal(m), "m")
            }
        }
        Metric::Travel => (number((raw.saturating_add(500)) / 1000), "px"),
    }
}
pub fn short(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.)
    } else if n >= 10_000 {
        format!("{:.1}k", n as f64 / 1000.)
    } else {
        n.to_string()
    }
}
pub fn compact_metric(m: Metric, n: &Counts, p: &InputPrefs) -> String {
    match m {
        Metric::Keys => format!("{} 键", short(n.keys)),
        Metric::Clicks => format!("{} 击", short(n.clicks())),
        Metric::Travel if !p.meters => format!("{} px", short(n.travel / 1000)),
        _ => {
            let (v, u) = units(n.value(m), m, p);
            format!("{v} {u}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Nav, Period, Report, Scope, export_json, merge_import};
    use crate::session::{Tea, date, now};
    #[test]
    fn live_focus_trace_never_carries_over_breaks_or_previous_rounds() {
        let mut meter = Meter::default();
        let all = Speed { keys: 9, clicks: 3 };
        let focus = Speed { keys: 1, clicks: 2 };
        meter.live(10, all, focus);
        meter.live(10, all, Speed { keys: 2, clicks: 1 });
        assert_eq!(meter.recent_focus.len(), 1);
        assert_eq!(meter.recent_focus[0].1, Speed { keys: 2, clicks: 2 });
        meter.reset_phase();
        meter.live(11, all, Speed::default());
        assert!(meter.recent_focus.is_empty());
        assert_eq!(meter.recent.len(), 2);
        meter.live(12, all, focus);
        assert_eq!(meter.recent_focus[0], (12, focus));
        meter.live(72, Speed::default(), Speed::default());
        assert!(meter.recent_focus.is_empty() && meter.recent.is_empty());
    }
    fn batch(t: Sec, keys: u64) -> Batch {
        let n = Counts {
            keys,
            buttons: [keys / 2, 1, 1, 0, 0],
            travel: keys * 1000,
            wheel: [keys * 120, 0],
            peak_keys: keys as u32,
            peak_clicks: 2,
        };
        Batch {
            at: t,
            summary: Summary {
                n,
                ..Default::default()
            },
            focus_peak: Speed {
                keys: keys as u32,
                clicks: 2,
            },
        }
    }
    fn step(b: &mut Book, t: Sec) {
        if let Some(s) = &mut b.active {
            s.tick(t, 0, 0);
        }
    }
    fn noon() -> Sec {
        Local
            .from_local_datetime(&date(now()).and_hms_opt(12, 0, 0).unwrap())
            .earliest()
            .unwrap()
            .timestamp()
    }
    #[test]
    fn global_and_focus_are_disjoint_from_breaks_and_survive_reopen() {
        let mut b = Book::default();
        let mut m = Meter::default();
        let t = noon();
        let d = date(t);
        m.push(&mut b, batch(t, 10));
        b.start(t + 1);
        m.push(&mut b, batch(t + 1, 20));
        m.push(&mut b, batch(t + 2, 5));
        step(&mut b, t + 3);
        b.active.as_mut().unwrap().begin_tea(&b.prefs);
        m.push(&mut b, batch(t + 4, 7));
        step(&mut b, t + 5);
        let s = b.active.as_mut().unwrap();
        s.pour();
        s.leave();
        m.push(&mut b, batch(t + 6, 3));
        step(&mut b, t + 7);
        let s = b.active.as_mut().unwrap();
        s.resume(false);
        s.add_note("临时要事", true);
        m.push(&mut b, batch(t + 8, 4));
        step(&mut b, t + 9);
        b.active.as_mut().unwrap().resume(false);
        m.push(&mut b, batch(t + 10, 6));
        step(&mut b, t + 11);
        b.finish(String::new());
        m.push(&mut b, batch(t + 12, 8));
        assert_eq!(b.input_day(d).keys, 63);
        assert_eq!(b.input_focus(d).keys, 31);
        assert_eq!(b.history[0].input.as_ref().unwrap().counts().keys, 31);
        let bytes = serde_json::to_vec(&b).unwrap();
        let mut reload: Book = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(reload.input_day(d).keys, 63);
        assert_eq!(reload.input_focus(d).keys, 31);
        reload.history.clear();
        assert_eq!(reload.input_focus(d).keys, 0);
        assert_eq!(reload.input_day(d).keys, 63);
    }
    #[test]
    fn backwards_correction_recomputes_detail_and_peaks_without_touching_global() {
        let t = noon();
        let mut b = Book::default();
        b.start(t);
        let mut m = Meter::default();
        for (i, n) in [3, 8, 55, 7].into_iter().enumerate() {
            let mut v = batch(t + i as i64, n);
            v.summary.keys.insert(0x1e, n);
            v.summary.apps.insert("App".into(), v.summary.n);
            m.push(&mut b, v);
            step(&mut b, t + i as i64 + 1);
        }
        let s = b.active.as_mut().unwrap();
        let secs = s.drift(t + 2);
        m.rewind(s, s.cursor - secs);
        let log = s.input.as_ref().unwrap();
        let focus = &log.days[&date(t)].total;
        assert_eq!(focus.n.keys, 11);
        assert_eq!(focus.n.peak_keys, 8);
        assert_eq!(focus.keys[&0x1e], 11);
        assert_eq!(focus.apps["App"].keys, 11);
        assert_eq!(log.minutes[&0].keys, 11);
        assert_eq!(b.input_day(date(t)).keys, 73);
        assert_eq!(b.input_day(date(t)).peak_keys, 55);
    }
    #[test]
    fn aggregation_at_midnight_preserves_one_continuous_session() {
        let today = date(now());
        let midnight = Local
            .from_local_datetime(&today.and_hms_opt(0, 0, 0).unwrap())
            .earliest()
            .unwrap()
            .timestamp();
        let mut b = Book::default();
        let mut m = Meter::default();
        b.start(midnight - 9);
        for (at, n) in [(midnight - 1, 7), (midnight, 6), (midnight + 1, 8)] {
            step(&mut b, at);
            m.push(&mut b, batch(at, n));
        }
        let yesterday = today.pred_opt().unwrap();
        assert_eq!(b.inputs[&yesterday].hours[&23].keys, 7);
        assert_eq!(b.inputs[&today].hours[&0].keys, 14);
        assert_eq!(b.input_focus(yesterday).keys, 7);
        assert_eq!(b.input_focus(today).keys, 14);
        assert_eq!(
            b.active
                .as_ref()
                .unwrap()
                .input
                .as_ref()
                .unwrap()
                .counts()
                .keys,
            21
        );
        let daily = Report::build(&b, &Nav::default());
        assert_eq!(daily.summary.n.keys, 14);
        assert_eq!(daily.prior.unwrap().keys, 7);
        let weekly = Report::build(
            &b,
            &Nav {
                period: Period::Week,
                ..Default::default()
            },
        );
        assert_eq!(weekly.summary.n.keys, 21);
        assert_eq!(weekly.columns.len(), 7);
        let current = Report::build(
            &b,
            &Nav {
                scope: Scope::Live,
                ..Default::default()
            },
        );
        assert_eq!(current.summary.n.keys, 21);
        assert_eq!(
            current.columns.iter().map(|c| c.focus.keys).sum::<u64>(),
            21
        );
    }
    #[test]
    fn journal_migrates_and_erase_does_not_delete_user_work() {
        let mut b = Book::default();
        b.start(10);
        let mut old = serde_json::to_value(&b).unwrap();
        old["prefs"].as_object_mut().unwrap().remove("input");
        old.as_object_mut().unwrap().remove("inputs");
        old["active"].as_object_mut().unwrap().remove("input");
        let mut loaded: Book = serde_json::from_value(old).unwrap();
        assert!(loaded.prefs.input.enabled);
        assert!(!loaded.prefs.input.apps && !loaded.prefs.input.keymap);
        assert!(loaded.active.as_ref().unwrap().input.is_none());
        let mut m = Meter::default();
        m.push(&mut loaded, batch(10, 45));
        loaded.finish("还有一段".into());
        loaded.clear_inputs();
        assert!(loaded.history[0].input.is_none() && loaded.inputs.is_empty());
        assert_eq!(loaded.history[0].next, "还有一段");
        assert_eq!(loaded.prefs.tea, Tea::Green);
    }
    #[test]
    fn paused_and_reopen_states_and_option_independence() {
        let t = noon();
        let d = date(t);
        let mut b = Book::default();
        let mut m = Meter::default();
        b.prefs.watch = false;
        b.start(t);
        b.active.as_mut().unwrap().reopen(t);
        m.push(&mut b, batch(t, 10));
        assert_eq!(b.input_focus(d).keys, 0);
        assert_eq!(b.input_day(d).keys, 10);
        b.prefs.input.enabled = false;
        b.active.as_mut().unwrap().resume(false);
        m.push(&mut b, batch(t + 1, 50));
        assert_eq!(b.input_day(d).keys, 10);
        b.prefs.input.enabled = true;
        m.push(&mut b, batch(t + 2, 9));
        assert_eq!(b.input_day(d).keys, 19);
        assert_eq!(b.input_focus(d).keys, 9);
    }
    #[test]
    fn handoff_between_periods_and_unrelated_keys_is_not_reconstructed() {
        let mut b = Book::default();
        let mut m = Meter::default();
        let t = noon();
        let mut first = batch(t, 81);
        first.summary.keys.insert(0x3a, 60);
        first
            .summary
            .apps
            .insert("ExampleApp".into(), first.summary.n);
        m.push(&mut b, first);
        let bytes = export_json(&b.inputs).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for marker in [
            "ExampleApp",
            "input",
            "historyTitle",
            "combos",
            "hourly",
            "positions",
        ] {
            assert!(!text.contains(marker));
        }
        let records = crate::keystats_import::parse(&bytes).unwrap();
        let mut other = Book::default();
        assert_eq!(merge_import(&mut other.inputs, records.clone()), 1);
        assert_eq!(merge_import(&mut other.inputs, records), 0);
        let n = other.input_day(date(t));
        assert_eq!(n, b.input_day(date(t)));
        assert!(other.inputs[&date(t)].hours.is_empty());
        assert_eq!(other.input_focus(date(t)).keys, 0);
    }
    #[test]
    fn millipixels_and_precision_wheels_keep_the_original_unit() {
        let p = InputPrefs::default();
        assert_eq!(
            units(20_000_000, Metric::Travel, &p),
            ("1".to_string(), "m")
        );
        assert_eq!(units(30, Metric::Wheel, &p), ("0.25".to_string(), "格"));
        assert_eq!(
            units(1000, Metric::Travel, &InputPrefs { meters: false, ..p }),
            ("1".to_string(), "px")
        );
        assert_eq!(number(2_034_167), "2,034,167");
    }
}
