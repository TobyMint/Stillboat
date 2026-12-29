//! Time accounting without a background timer dependency. The ledger is the source
//! of truth, including retroactive idle and distraction corrections.
use crate::attention::Learning;
use crate::metrics::{Days, FocusLog, InputPrefs};
use chrono::{DateTime, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

pub type Sec = i64;
pub const DEFAULT_GOAL: &str = "只做眼前这一件事";
pub fn now() -> Sec {
    Local::now().timestamp()
}
pub fn date(t: Sec) -> NaiveDate {
    DateTime::from_timestamp(t, 0)
        .map(|v| v.with_timezone(&Local).date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
}
pub fn clock(t: Sec) -> String {
    DateTime::from_timestamp(t, 0)
        .map(|v| v.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default()
}
pub fn stopwatch(secs: Sec) -> String {
    let s = secs.max(0);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub fn elapsed(s: Sec) -> String {
    if s >= 3600 {
        format!("{} 小时 {} 分", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{} 分钟", s / 60)
    } else {
        format!("{} 秒", s.max(0))
    }
}
fn midnight(day: NaiveDate) -> Sec {
    // Use the earliest valid local minute even for a timezone with a midnight gap.
    let start = day.and_hms_opt(0, 0, 0).unwrap();
    (0..=1440)
        .find_map(|m| {
            Local
                .from_local_datetime(&(start + chrono::Duration::minutes(m)))
                .earliest()
        })
        .map(|t| t.timestamp())
        .unwrap_or(start.and_utc().timestamp())
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Default)]
pub enum Tea {
    #[default]
    Green,
    Black,
    Water,
}
impl Tea {
    pub fn rounds(self) -> u8 {
        match self {
            Self::Green => 3,
            Self::Black => 4,
            Self::Water => 0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Green => "绿茶",
            Self::Black => "红茶",
            Self::Water => "白水",
        }
    }
    pub fn art(self) -> &'static str {
        match self {
            Self::Green => "green.svg",
            Self::Black => "black.svg",
            Self::Water => "water.svg",
        }
    }
    pub fn caption(self) -> &'static str {
        match self {
            Self::Green => "3 泡",
            Self::Black => "4 泡",
            Self::Water => "不计泡数",
        }
    }
}
pub const TEAS: [Tea; 3] = [Tea::Green, Tea::Black, Tea::Water];

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Prefs {
    pub input: InputPrefs,
    pub tea: Tea,
    pub minutes: Sec,
    pub green: [Sec; 3],
    pub black: [Sec; 4],
    pub watch: bool,
    pub sensitivity: usize,
    pub idle_after: Sec,
    pub sound: bool,
    pub hotkey: bool,
    pub close_to_tray: bool,
    pub auto_float: bool,
    pub show_task: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            input: InputPrefs::default(),
            tea: Tea::Green,
            minutes: 0,
            green: [60, 75, 90],
            black: [45, 60, 75, 90],
            watch: true,
            sensitivity: 1,
            idle_after: 180,
            sound: false,
            hotkey: true,
            close_to_tray: true,
            auto_float: false,
            show_task: true,
        }
    }
}
impl Prefs {
    pub fn steep(&self, tea: Tea, index: u8) -> Sec {
        let i = index as usize;
        let s = match tea {
            Tea::Green => self.green.get(i),
            Tea::Black => self.black.get(i),
            Tea::Water => None,
        };
        s.copied().unwrap_or(60).clamp(5, 600)
    }
    pub fn sanitize(&mut self) {
        self.input.sanitize();
        self.minutes = self.minutes.clamp(0, 480);
        self.sensitivity = self.sensitivity.min(2);
        self.idle_after = self.idle_after.clamp(0, 3600);
        for sec in self.green.iter_mut().chain(&mut self.black) {
            *sec = (*sec).clamp(5, 600);
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
pub enum Kind {
    Work,
    Tea,
    Away,
    Drift,
    Aside,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Span {
    pub kind: Kind,
    pub start: Sec,
    pub end: Sec,
}
impl Span {
    pub fn len(&self) -> Sec {
        (self.end - self.start).max(0)
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy, Debug)]
pub enum Phase {
    Work,
    Brew { seconds: Sec },
    Away,
    Idle,
    Reopen,
    Aside { index: usize, seconds: Sec },
}
impl Phase {
    pub fn kind(self) -> Kind {
        match self {
            Self::Work => Kind::Work,
            Self::Brew { .. } => Kind::Tea,
            Self::Aside { .. } => Kind::Aside,
            _ => Kind::Away,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Cup {
    pub at: Sec,
    pub tea: Tea,
    pub index: u8,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Note {
    pub at: Sec,
    pub text: String,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<FocusLog>,
    pub title: String,
    pub started: Sec,
    pub cursor: Sec,
    pub phase: Phase,
    pub phase_since: Sec,
    pub target: Sec,
    pub target_announced: bool,
    pub tea: Tea,
    pub cycle: u8,
    pub cups: Vec<Cup>,
    pub spans: Vec<Span>,
    pub notes: Vec<Note>,
    pub returns: u32,
    pub next: String,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Infused,
    Goal,
    Idle,
    Gap,
    AsideDue,
}
impl Session {
    pub fn new(title: &str, p: &Prefs, t: Sec, cycle: u8) -> Self {
        let name = title.trim();
        Self {
            input: p.input.enabled.then(FocusLog::default),
            title: if name.is_empty() {
                DEFAULT_GOAL.to_string()
            } else {
                name.to_owned()
            },
            started: t,
            cursor: t,
            phase: Phase::Work,
            phase_since: t,
            target: p.minutes * 60,
            target_announced: false,
            tea: p.tea,
            cycle: cycle.min(p.tea.rounds()),
            cups: vec![],
            spans: vec![],
            notes: vec![],
            returns: 0,
            next: String::new(),
        }
    }
    pub fn spent(&self, k: Kind) -> Sec {
        self.spans
            .iter()
            .filter(|s| s.kind == k)
            .map(Span::len)
            .sum()
    }
    pub fn work(&self) -> Sec {
        self.spent(Kind::Work)
    }
    pub fn current(&self) -> Sec {
        (self.cursor - self.phase_since).max(0)
    }
    pub fn ready(&self) -> bool {
        matches!(self.phase,Phase::Brew{seconds} if self.current()>=seconds)
    }
    pub fn aside_due(&self) -> bool {
        matches!(self.phase,Phase::Aside{seconds,..} if self.current()>=seconds)
    }
    pub fn aside_title(&self) -> Option<&str> {
        if let Phase::Aside { index, .. } = self.phase {
            self.notes.get(index).map(|n| n.text.as_str())
        } else {
            None
        }
    }
    pub fn add_note(&mut self, text: &str, act_now: bool) {
        let index = self.notes.len();
        self.notes.push(Note {
            at: self.cursor,
            text: text.to_owned(),
        });
        if self.phase == Phase::Work && act_now {
            self.change(Phase::Aside {
                index,
                seconds: 300,
            });
        }
    }
    pub fn extend_aside(&mut self) {
        if let Phase::Aside { index, seconds } = self.phase {
            self.phase = Phase::Aside {
                index,
                seconds: seconds.max(self.current()) + 300,
            };
        }
    }
    pub fn done(&self) -> bool {
        self.target > 0 && self.work() >= self.target
    }
    pub fn open_pot(&self) -> bool {
        self.cycle < self.tea.rounds()
    }
    pub fn phase_label(&self) -> &'static str {
        match self.phase {
            Phase::Work if self.done() => "已达目标",
            Phase::Work => "专注中",
            Phase::Brew { .. } if self.ready() => "茶好了",
            Phase::Brew { .. } => "泡茶中",
            Phase::Away => "暂时离席",
            Phase::Idle => "等你回来",
            Phase::Aside { .. } if self.aside_due() => "该回来了吗？",
            Phase::Aside { .. } => "顺手做件事",
            Phase::Reopen => "上次停在这里",
        }
    }
    fn push(&mut self, k: Kind, from: Sec, to: Sec) {
        if to <= from {
            return;
        }
        if let Some(last) = self.spans.last_mut()
            && last.kind == k
            && last.end == from
        {
            last.end = to;
            return;
        }
        self.spans.push(Span {
            kind: k,
            start: from,
            end: to,
        });
    }
    fn change(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_since = self.cursor;
    }
    // Replace only the end of the last *continuous* work period. No prior
    // break can be overwritten by a late nudge or an idle observation.
    fn correct_tail(&mut self, k: Kind, since: Sec) -> Sec {
        let Some(last) = self.spans.last_mut() else {
            return 0;
        };
        if last.kind != Kind::Work || last.end != self.cursor {
            return 0;
        }
        let start = since.max(last.start).max(self.phase_since).min(self.cursor);
        last.end = start;
        if last.end == last.start {
            self.spans.pop();
        }
        self.push(k, start, self.cursor);
        self.cursor - start
    }
    pub fn tick(&mut self, t: Sec, idle: Sec, limit: Sec) -> Option<Event> {
        if t == self.cursor {
            return None;
        }
        if t < self.cursor {
            // A wall-clock adjustment must not subtract time or duplicate old spans.
            self.cursor = t;
            self.change(Phase::Reopen);
            return Some(Event::Gap);
        }
        let before = self.cursor;
        self.cursor = t;
        if self.phase == Phase::Reopen {
            self.phase_since = t;
            return None;
        }
        if t - before > 30 && self.phase == Phase::Work {
            self.change(Phase::Idle);
            self.phase_since = before;
            self.push(Kind::Away, before, t);
            return Some(Event::Gap);
        }
        let was_ready =
            matches!(self.phase,Phase::Brew{seconds} if before-self.phase_since>=seconds);
        self.push(self.phase.kind(), before, t);
        if self.phase == Phase::Work && limit > 0 && idle >= limit {
            let back = self.correct_tail(Kind::Away, t - idle);
            self.change(Phase::Idle);
            self.phase_since = t - back;
            if !self.done() {
                self.target_announced = false;
            }
            return Some(Event::Idle);
        }
        if self.ready() && !was_ready {
            return Some(Event::Infused);
        }
        if let Phase::Aside { seconds, .. } = self.phase
            && self.current() >= seconds
            && before - self.phase_since < seconds
        {
            return Some(Event::AsideDue);
        }
        if self.phase == Phase::Work && self.done() && !self.target_announced {
            self.target_announced = true;
            return Some(Event::Goal);
        }
        None
    }
    pub fn leave(&mut self) {
        if self.phase == Phase::Work {
            self.change(Phase::Away);
        }
    }
    pub fn resume(&mut self, credit_idle: bool) {
        if credit_idle
            && self.phase == Phase::Idle
            && let Some(last) = self.spans.last()
            && last.kind == Kind::Away
            && last.end == self.cursor
        {
            let from = last.start.max(self.phase_since);
            if from == last.start {
                self.spans.pop();
            } else if let Some(a) = self.spans.last_mut() {
                a.end = from;
            }
            self.push(Kind::Work, from, self.cursor);
        }
        self.change(Phase::Work);
    }
    pub fn reopen(&mut self, t: Sec) {
        self.cursor = t;
        self.change(Phase::Reopen);
    }
    pub fn begin_tea(&mut self, prefs: &Prefs) {
        if self.phase == Phase::Work && self.open_pot() {
            self.change(Phase::Brew {
                seconds: prefs.steep(self.tea, self.cycle),
            });
        }
    }
    pub fn add_steep_time(&mut self, more: Sec) {
        if let Phase::Brew { seconds } = self.phase {
            self.phase = Phase::Brew {
                seconds: seconds.max(self.current()) + more,
            };
        }
    }
    pub fn pour(&mut self) {
        if matches!(self.phase, Phase::Brew { .. }) && self.open_pot() {
            self.cycle += 1;
            self.cups.push(Cup {
                at: self.cursor,
                tea: self.tea,
                index: self.cycle,
            });
            self.change(Phase::Work);
        }
    }
    pub fn fresh(&mut self, tea: Tea) {
        if self.phase == Phase::Work {
            self.tea = tea;
            self.cycle = 0;
        }
    }
    pub fn drift(&mut self, since: Sec) -> Sec {
        if self.phase != Phase::Work {
            return 0;
        }
        self.returns = self.returns.saturating_add(1);
        let secs = self.correct_tail(Kind::Drift, since);
        self.phase_since = self.cursor;
        if !self.done() {
            self.target_announced = false;
        }
        secs
    }
    pub fn has_day(&self, day: NaiveDate) -> bool {
        date(self.started) == day
            || self
                .spans
                .iter()
                .any(|s| date(s.start) <= day && date(s.end - 1) >= day)
    }
}

#[derive(Default, Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Book {
    pub revision: u64,
    pub inputs: Days,
    pub prefs: Prefs,
    pub learning: Learning,
    pub active: Option<Session>,
    pub history: Vec<Session>,
    pub draft: String,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Day {
    pub focus: Sec,
    pub cups: usize,
    pub visits: usize,
}
impl Book {
    /// Offer one optional target in the setup screen, never change it on the
    /// user's behalf. Weighted median of long uninterrupted bouts is robust
    /// to a marathon, false starts and long days split up by many tea breaks.
    pub fn suggestion(&self, at: Sec) -> Option<Sec> {
        let hour = |t| {
            Local
                .timestamp_opt(t, 0)
                .single()
                .map(|v| v.hour() as f64)
                .unwrap_or(12.)
        };
        let current = hour(at);
        let mut samples = Vec::new();
        for run in self.history.iter().rev().take(60) {
            let days = at.saturating_sub(run.started).max(0) as f64 / 86400.;
            if days > 42. {
                continue;
            }
            let longest = run
                .spans
                .iter()
                .filter(|s| s.kind == Kind::Work)
                .max_by_key(|s| s.len());
            let Some(span) = longest.filter(|s| s.len() >= 300) else {
                continue;
            };
            let delta = (hour(span.start) - current).abs();
            let diff = delta.min(24. - delta);
            let weight =
                2_f64.powf(-days / 12.) * (0.35 + 0.65 * (-0.5 * (diff / 3.).powi(2)).exp());
            samples.push((span.len(), weight));
        }
        if samples.len() < 4 {
            return None;
        }
        samples.sort_unstable_by_key(|x| x.0);
        let half = samples.iter().map(|x| x.1).sum::<f64>() / 2.;
        let mut sum = 0.;
        for (seconds, weight) in samples {
            sum += weight;
            if sum >= half {
                return Some(((seconds + 150) / 300 * 5).clamp(5, 120));
            }
        }
        None
    }
    pub fn carried(&self, t: Sec) -> u8 {
        self.history
            .last()
            .filter(|s| {
                s.tea == self.prefs.tea && date(s.cursor) == date(t) && s.cycle < s.tea.rounds()
            })
            .map_or(0, |s| s.cycle)
    }
    pub fn start(&mut self, t: Sec) {
        if self.active.is_none() {
            self.active = Some(Session::new(&self.draft, &self.prefs, t, self.carried(t)));
            self.draft.clear();
        }
    }
    pub fn finish(&mut self, next: String) {
        if let Some(mut active) = self.active.take() {
            active.next = next.trim().into();
            self.history.push(active);
        }
    }
    pub fn day(&self, day: NaiveDate) -> Day {
        let mut out = Day::default();
        let a = midnight(day);
        let b = midnight(day.succ_opt().unwrap_or(day));
        for s in self.history.iter().chain(self.active.iter()) {
            if s.cursor < a && s.started < a || s.started >= b && s.cursor >= b {
                continue;
            }
            let mut any = false;
            for span in &s.spans {
                let dt = (span.end.min(b) - span.start.max(a)).max(0);
                if dt > 0 {
                    any = true;
                }
                if span.kind == Kind::Work {
                    out.focus += dt;
                }
            }
            if any || (a..b).contains(&s.started) {
                out.visits += 1;
            }
            out.cups += s.cups.iter().filter(|cup| (a..b).contains(&cup.at)).count();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_profiles_get_the_new_tray_default_without_changing_existing_settings() {
        assert!(Prefs::default().close_to_tray);
        let legacy = r#"{"prefs":{"minutes":45,"tea":"Black","hotkey":false,"watch":false},"draft":"这轮继续做"}"#;
        let book: Book = serde_json::from_str(legacy).unwrap();
        assert!(book.prefs.close_to_tray);
        assert_eq!(book.prefs.minutes, 45);
        assert_eq!(book.prefs.tea, Tea::Black);
        assert!(!book.prefs.hotkey && !book.prefs.watch);
        assert_eq!(book.draft, "这轮继续做");
    }
    fn step(s: &mut Session, seconds: Sec) {
        for _ in 0..seconds {
            s.tick(s.cursor + 1, 0, 0);
        }
    }
    #[test]
    fn exact_tea_count_never_overflows() {
        for tea in TEAS {
            let p = Prefs {
                tea,
                ..Default::default()
            };
            let mut s = Session::new("写作", &p, 1, 0);
            for _ in 0..8 {
                s.begin_tea(&p);
                step(&mut s, 80);
                s.pour();
                s.pour();
            }
            assert_eq!(s.cups.len(), tea.rounds() as usize);
            assert_eq!(s.spent(Kind::Tea), 80 * tea.rounds() as Sec);
            assert_eq!(s.work() + s.spent(Kind::Tea), 640);
        }
    }
    #[test]
    fn meaningful_detours_are_distinct_and_trigger_once() {
        let mut s = Session::new("写作", &Prefs::default(), 1, 0);
        step(&mut s, 70);
        s.add_note("寄一份资料", true);
        step(&mut s, 201);
        s.add_note("稍后收邮件", false);
        assert_eq!(s.aside_title(), Some("寄一份资料"));
        step(&mut s, 98);
        assert_eq!(s.tick(371, 0, 0), Some(Event::AsideDue));
        assert_eq!(s.tick(372, 0, 0), None);
        s.extend_aside();
        step(&mut s, 299);
        assert_eq!(s.tick(672, 0, 0), Some(Event::AsideDue));
        s.resume(false);
        step(&mut s, 6);
        assert_eq!(s.work(), 76);
        assert_eq!(s.spent(Kind::Aside), 601);
        assert_eq!(s.spent(Kind::Drift) + s.spent(Kind::Away), 0);
    }
    #[test]
    fn a_goal_retracted_after_idle_can_fire_again() {
        let mut s = Session::new(
            "看书",
            &Prefs {
                minutes: 1,
                ..Default::default()
            },
            0,
            0,
        );
        step(&mut s, 65);
        assert!(s.target_announced);
        assert_eq!(s.tick(66, 30, 30), Some(Event::Idle));
        assert!(!s.done());
        s.resume(false);
        step(&mut s, 23);
        assert_eq!(s.tick(90, 0, 30), Some(Event::Goal));
    }
    #[test]
    fn tea_is_independent_of_focus_and_can_extend() {
        let mut s = Session::new("", &Prefs::default(), 1, 0);
        step(&mut s, 90);
        s.begin_tea(&Prefs::default());
        step(&mut s, 59);
        assert_eq!(s.tick(151, 0, 0), Some(Event::Infused));
        assert!(s.ready());
        step(&mut s, 21);
        s.add_steep_time(15);
        assert!(!s.ready());
        step(&mut s, 15);
        assert!(s.ready());
        s.resume(false);
        assert_eq!(s.cycle, 0);
        assert_eq!(s.work(), 90);
    }
    #[test]
    fn idle_reading_can_be_recovered() {
        let mut s = Session::new("读文章", &Prefs::default(), 100, 0);
        step(&mut s, 242);
        assert_eq!(s.tick(343, 180, 180), Some(Event::Idle));
        assert_eq!(s.work(), 63);
        step(&mut s, 50);
        s.resume(true);
        assert_eq!(s.work(), 293);
        assert_eq!(s.spans.len(), 1);
        s.leave();
        step(&mut s, 100);
        s.resume(false);
        step(&mut s, 20);
        assert_eq!(s.drift(1), 20);
        assert_eq!(s.work(), 293);
        assert_eq!(s.spent(Kind::Away), 100);
    }
    #[test]
    fn gap_recovery_and_pause() {
        let mut s = Session::new("继续", &Prefs::default(), 30, 0);
        step(&mut s, 5);
        assert_eq!(s.tick(3666, 0, 0), Some(Event::Gap));
        s.resume(false);
        step(&mut s, 12);
        assert_eq!(s.work(), 17);
        s.reopen(5_000_000);
        step(&mut s, 60);
        assert_eq!(s.work(), 17);
        s.resume(false);
        step(&mut s, 10);
        assert_eq!(s.work(), 27);
    }
    #[test]
    fn ledger_across_midnight_and_soft_target() {
        let mut b = Book::default();
        b.prefs.minutes = 1;
        let today = date(now());
        let start = midnight(today) - 18;
        b.start(start);
        let s = b.active.as_mut().unwrap();
        step(s, 59);
        assert_eq!(s.tick(start + 60, 0, 0), Some(Event::Goal));
        assert_eq!(s.tick(start + 61, 0, 0), None);
        s.begin_tea(&b.prefs);
        s.pour();
        b.finish("补图".into());
        assert_eq!(b.day(today).focus, 43);
        assert_eq!(b.day(today.pred_opt().unwrap()).focus, 18);
        assert_eq!(b.day(today).cups, 1);
        assert_eq!(b.carried(start + 98), 1);
    }
    #[test]
    fn ledger_conserves_time_in_mixed_activity() {
        for seed in 1..50_u64 {
            let p = Prefs::default();
            let mut state = seed;
            let mut s = Session::new("task", &p, 0, 0);
            for t in 1..=1500 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                s.tick(t, 0, 0);
                match state % 54 {
                    0 => s.begin_tea(&p),
                    1 => s.pour(),
                    2 => s.leave(),
                    3 => s.resume(false),
                    4 => {
                        s.drift(t - 7);
                    }
                    5 => s.fresh(Tea::Black),
                    _ => (),
                }
            }
            assert_eq!(s.spans.iter().map(Span::len).sum::<Sec>(), 1500);
            assert!(
                s.spans
                    .windows(2)
                    .all(|w| w[0].end == w[1].start && w[0].kind != w[1].kind)
            );
        }
    }
    #[test]
    fn suggestions_use_rhythm_instead_of_wall_time_or_a_single_outlier() {
        let t = now();
        let mut b = Book::default();
        for (idx, work) in [20, 21, 19, 115, 1].into_iter().enumerate() {
            let at = t - 86400 * (idx as i64 + 1);
            let mut s = Session::new("复习", &b.prefs, at, 0);
            s.spans = vec![
                Span {
                    kind: Kind::Work,
                    start: at,
                    end: at + work * 60,
                },
                Span {
                    kind: Kind::Away,
                    start: at + work * 60,
                    end: at + work * 60 + 2700,
                },
            ];
            b.history.push(s);
            if idx < 3 {
                assert_eq!(b.suggestion(t), None);
            }
        }
        assert_eq!(b.suggestion(t), Some(20));
        assert_eq!(b.prefs.minutes, 0);
        assert_eq!(b.suggestion(t + 50 * 86400), None);
    }
}
