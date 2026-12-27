//! Local attention estimate. Only a fixed number of numeric observations survive exit.
//! Window text is reduced to features in observe(), and is never part of the journal.
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Context {
    Short,
    Video,
    Study,
    Social,
    Work,
    Other,
}
const N: usize = 6;

#[derive(Default, Clone, Copy, Serialize, Deserialize, Debug)]
struct Votes {
    useful: f32,
    drift: f32,
}

/// Discounted Beta posteriors. Each category has two buckets, with and without
/// evidence that the foreground title and the current intention concern the same topic.
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Learning {
    counts: [[Votes; 2]; N],
    pub feedback: u32,
}
impl Learning {
    fn log_odds(&self, topic: Topic) -> f32 {
        let votes = self.counts[topic.category as usize][topic.related as usize];
        ((1.5 + votes.drift) / (1.5 + votes.useful))
            .ln()
            .clamp(-2.8, 2.8)
    }
    fn record(&mut self, topic: Topic, useful: bool) {
        let votes = &mut self.counts[topic.category as usize][topic.related as usize];
        votes.useful = votes.useful * 0.92 + f32::from(useful);
        votes.drift = votes.drift * 0.92 + f32::from(!useful);
        self.feedback = self.feedback.saturating_add(1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Target {
    pub hwnd: isize,
    pub pid: u32,
}
pub struct Foreground {
    pub target: Target,
    pub title: String,
    pub app: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Topic {
    category: Context,
    related: bool,
}
struct Features {
    key: u64,
    topic: Topic,
    affinity: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Prompt {
    topic: Topic,
    pub reason: &'static str,
    pub since: i64,
    pub at: i64,
    key: u64,
    pub return_to: Option<Target>,
}
#[derive(Clone, Copy)]
struct Anchor {
    target: Target,
    at: i64,
    weight: f32,
}
#[derive(Default)]
pub struct Coach {
    prev: Option<u64>,
    entered: i64,
    sample_at: i64,
    switches: VecDeque<i64>,
    evidence: f32,
    quiet_until: i64,
    trusted: VecDeque<u64>,
    episode_start: Option<i64>,
    anchors: VecDeque<Anchor>,
    pub pending: Option<Prompt>,
}

fn contains_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}
fn classify(text: &str) -> Context {
    use Context::*;
    // Class priors are weak hints. A lesson on a video host is treated separately.
    let study = contains_any(
        text,
        &[
            "讲解",
            "课程",
            "教程",
            "教学",
            "公开课",
            "tutorial",
            "lecture",
            "论文",
            "课堂",
            "documentation",
            "手册",
            "文档",
            "教学视频",
            "arxiv",
            "scholar",
            "mooc",
            "网课",
            "学堂",
            "题解",
            "实验",
            "科普",
        ],
    );
    let feed = contains_any(
        text,
        &[
            "抖音",
            "快手",
            "小红书",
            "tiktok",
            "douyin",
            "kuaishou",
            "youtube shorts",
            "shorts - youtube",
            "视频号",
            "reels",
            "今日头条",
            "西瓜视频",
            "热门推荐",
            "哔哩哔哩直播",
            "斗鱼直播",
            "虎牙直播",
        ],
    );
    let video = contains_any(
        text,
        &[
            "bilibili",
            "哔哩哔哩",
            "b站",
            "youtube",
            "爱奇艺",
            "iqiyi",
            "腾讯视频",
            "优酷",
            "youku",
            "twitch",
            "netflix",
            "芒果tv",
            "番剧",
            "动漫",
            "影音",
            "追剧",
            "短视频",
            "直播间",
        ],
    );
    if study && !feed {
        Study
    } else if feed {
        Short
    } else if video {
        Video
    } else if contains_any(
        text,
        &[
            "知乎",
            "微博",
            "weibo",
            "reddit",
            "twitter",
            "instagram",
            "facebook",
            "百度贴吧",
            "豆瓣",
            "即刻",
            "v2ex",
            "hupu",
            "虎扑",
            " - x.com",
        ],
    ) {
        Social
    } else if contains_any(
        text,
        &[
            "visual studio",
            "code.exe",
            "codex.exe",
            "cursor.exe",
            "zed.exe",
            "nomo.exe",
            "typora.exe",
            "obsidian.exe",
            "winword.exe",
            "powerpnt.exe",
            "excel.exe",
            "wps.exe",
            "windows terminal",
            "windowsterminal.exe",
            "pycharm",
            "intellij",
            "rustrover",
            "github",
            "gitlab",
            "overleaf",
            "zotero",
            "notepad",
            "notion.exe",
            "飞书文档",
            "figma",
            "localhost",
            "docs.rs",
            "stack overflow",
            "matlab",
            "idea64.exe",
        ],
    ) {
        Work
    } else {
        Other
    }
}

/// Latin words and Chinese bigrams avoid requiring a segmentation dictionary.
/// A single match should matter even when a title contains a long site suffix.
fn affinity(goal: &str, title: &str) -> f32 {
    // Placeholder copy is not a user-selected work topic.
    if goal == crate::session::DEFAULT_GOAL {
        return 0.;
    }
    let mut score: f32 = 0.;
    let mut total: f32 = 0.;
    for w in goal
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| s.len() >= 2)
    {
        if ["the", "for", "and", "my", "to", "of", "in"].contains(&w) {
            continue;
        }
        let weight = (w.len() as f32 / 3.).clamp(0.8, 2.);
        total += weight;
        // Short tokens such as "ai" should not match inside the word "train".
        if title
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|word| word == w)
        {
            score += weight;
        }
    }
    let mut previous = None;
    for c in goal.chars() {
        if !('\u{3400}'..='\u{9fff}').contains(&c) {
            previous = None;
            continue;
        }
        if let Some(p) = previous {
            let pair = format!("{p}{c}");
            if ![
                "一下", "一个", "完成", "研究", "视频", "看看", "写完", "今天", "处理", "工作",
                "学习", "开始", "这个", "专注", "眼前",
            ]
            .contains(&pair.as_str())
            {
                total += 1.;
                if title.contains(&pair) {
                    score += 1.;
                }
            }
        }
        previous = Some(c);
    }
    (score / (0.9 + 0.24 * total.sqrt())).clamp(0., 1.)
}

fn extract(goal: &str, window: &Foreground) -> Features {
    let title = window.title.to_lowercase();
    let app = window.app.to_lowercase();
    let kind = classify(&format!("{title} {app}"));
    let relatedness = affinity(&goal.to_lowercase(), &title);
    // Ignore counters and playback timestamps, which would look like tab changes.
    let mut h = DefaultHasher::new();
    window.target.hwnd.hash(&mut h);
    title
        .chars()
        .filter(|c| c.is_alphabetic())
        .take(90)
        .for_each(|c| c.hash(&mut h));
    Features {
        key: h.finish(),
        topic: Topic {
            category: kind,
            related: relatedness >= 0.4,
        },
        affinity: relatedness,
    }
}

impl Coach {
    // Reopening the very same browser window would put the distracting tab
    // back in front. Rank other recent windows using recency and relevance.
    fn best_anchor(&self, now: i64, avoid: Target) -> Option<Target> {
        let score = |a: &Anchor| a.weight * (-((now - a.at).max(0) as f32) / 360.).exp();
        self.anchors
            .iter()
            .filter(|a| a.target != avoid && now - a.at < 1800)
            .max_by(|a, b| score(a).total_cmp(&score(b)))
            .map(|a| a.target)
    }
    pub fn no_window(&mut self, now: i64) {
        if self.pending.is_some_and(|p| now - p.at > 180) {
            self.quiet(now + 90);
        }
        if self.sample_at > 0 && now - self.sample_at >= 5 {
            self.prev = None;
            self.evidence = 0.;
            self.episode_start = None;
            self.sample_at = 0;
            self.switches.clear();
        }
    }
    pub fn quiet(&mut self, until: i64) {
        self.prev = None;
        self.evidence = 0.;
        self.switches.clear();
        self.pending = None;
        self.episode_start = None;
        self.quiet_until = until;
        self.sample_at = 0;
    }

    pub fn feedback(&mut self, learn: &mut Learning, now: i64, useful: bool) -> Option<Prompt> {
        let prompt = self.pending.take()?;
        learn.record(prompt.topic, useful);
        if useful {
            self.trusted.push_back(prompt.key);
            if self.trusted.len() > 32 {
                self.trusted.pop_front();
            }
        }
        self.quiet(now + if useful { 180 } else { 75 });
        Some(prompt)
    }

    /// Sequential evidence with exponential forgetting. Seconds spent in
    /// a different tool can cancel a weak suspicion before the user is nudged.
    pub fn observe(
        &mut self,
        now: i64,
        goal: &str,
        window: &Foreground,
        learning: &Learning,
        sensitivity: usize,
    ) -> bool {
        let f = extract(goal, window);
        let dt = if self.sample_at == 0 {
            1.
        } else {
            (now - self.sample_at).clamp(0, 5) as f32
        };
        self.sample_at = now;
        if self.prev != Some(f.key) {
            if self.prev.is_some() {
                self.switches.push_back(now);
            }
            self.prev = Some(f.key);
            self.entered = now;
        }
        while self.switches.front().is_some_and(|t| now - t > 60) {
            self.switches.pop_front();
        }
        let dwell = (now - self.entered).max(0) as f32;
        let novelty = (self.switches.len() as f32 / 9.).min(1.);
        let trusted = self.trusted.contains(&f.key);
        use Context::*;
        let prior = match f.topic.category {
            Short => 1.95,
            Video => 1.12,
            Study => -1.8,
            Social => 0.25,
            Work => -2.4,
            Other => -1.45,
        };
        let persistence = 1. - (-dwell / 22.).exp();
        let logit = prior + learning.log_odds(f.topic) * 1.55 + 0.92 * persistence + 1.65 * novelty
            - 3.7 * f.affinity
            - if trusted { 6. } else { 0. };
        let probability = 1. / (1. + (-logit).exp());
        if dwell >= 4. && (probability < 0.43 || f.topic.related || trusted) {
            self.anchors.retain(|a| a.target != window.target);
            let weight = 1. - probability
                + f.affinity
                + 0.45 * persistence
                + 0.65 * f32::from(f.topic.category == Work || trusted);
            self.anchors.push_back(Anchor {
                target: window.target,
                at: now,
                weight,
            });
            if self.anchors.len() > 10 {
                self.anchors.pop_front();
            }
        }
        if let Some(prompt) = self.pending {
            // Don't keep asking about an abandoned page after work resumes.
            if (f.key != prompt.key && probability < 0.44 && dwell >= 5.) || now - prompt.at > 180 {
                self.quiet(now + 90);
            }
            return false;
        }
        if now < self.quiet_until {
            return false;
        }
        let decay = (-dt / 75.).exp();
        self.evidence = (self.evidence * decay + 75. * (1. - decay) * (probability - 0.52)).max(0.);
        if self.evidence > 0.1 {
            self.episode_start.get_or_insert(now);
        } else {
            self.episode_start = None;
        }
        let threshold = [18., 12., 6.][sensitivity.min(2)];
        if self.evidence >= threshold && probability > 0.6 && !trusted {
            let reason = match f.topic.category {
                Video | Short => "在看视频，和手头的事有关吗？",
                Social => "逛了一会儿，还在原来的方向吗？",
                _ => "窗口换得有些频繁，要回来吗？",
            };
            self.pending = Some(Prompt {
                topic: f.topic,
                reason,
                key: f.key,
                since: self.episode_start.unwrap_or(now).max(now - 150),
                at: now,
                return_to: self.best_anchor(now, window.target),
            });
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(name: &str) -> Foreground {
        Foreground {
            title: name.to_string(),
            app: "msedge.exe".into(),
            target: Target { pid: 1, hwnd: 42 },
        }
    }
    fn onset(title: &str, goal: &str, level: usize, learn: &Learning) -> Option<i64> {
        let mut coach = Coach::default();
        let v = view(title);
        (1..=300).find(|&n| coach.observe(n, goal, &v, learn, level))
    }
    #[test]
    fn reading_and_research_do_not_trigger() {
        let l = Learning::default();
        for t in [
            "原子物理实验 - 哔哩哔哩",
            "Rust 所有权 - YouTube",
            "论文排版 - 百度搜索",
            "nomo",
            "读诗",
            "Rust 视频 - 抖音",
            "抖音教程 - 矩阵乘法",
        ] {
            assert_eq!(onset(t, "复习 Rust 与矩阵乘法", 1, &l), None, "{t}");
        }
    }
    #[test]
    fn generic_placeholder_and_partial_english_words_have_no_topic_weight() {
        let l = Learning::default();
        assert!(
            onset(
                "这件事你知道吗 - 哔哩哔哩",
                crate::session::DEFAULT_GOAL,
                1,
                &l
            )
            .is_some()
        );
        assert!(onset("train ride - YouTube", "AI", 1, &l).is_some());
        assert_eq!(onset("AI 模型部署 - YouTube", "AI", 1, &l), None);
        assert_eq!(
            onset("怎样写单元测试 - 哔哩哔哩", "写一个测试", 1, &l),
            None
        );
    }
    #[test]
    fn model_uses_duration_and_sensitivity() {
        let l = Learning::default();
        let fast = onset("搞笑集锦 - 哔哩哔哩", "写小结", 2, &l).unwrap();
        let normal = onset("搞笑集锦 - 哔哩哔哩", "写小结", 1, &l).unwrap();
        let slow = onset("搞笑集锦 - 哔哩哔哩", "写小结", 0, &l).unwrap();
        assert!(fast > 8 && fast < normal && normal < slow && slow < 150);
    }
    #[test]
    fn corrective_feedback_generalizes_without_saving_titles() {
        let mut coach = Coach::default();
        let mut l = Learning::default();
        let v = view("天文望远镜 - YouTube");
        let first = (1..300)
            .find(|&t| coach.observe(t, "拍星星", &v, &l, 1))
            .unwrap();
        coach.feedback(&mut l, first, true).unwrap();
        for t in first + 1..1000 {
            assert!(!coach.observe(t, "拍星星", &v, &l, 1));
        }
        let second = onset("星空 - YouTube", "拍星星", 1, &l).unwrap_or(301);
        assert!(second > first);
        assert!(!serde_json::to_string(&l).unwrap().contains("天文"));
        assert_eq!(l.feedback, 1);
    }
    #[test]
    fn brief_visits_decay_and_anchor_survives_them() {
        let l = Learning::default();
        let mut c = Coach::default();
        let mut video = view("舞蹈 - 抖音");
        video.target.hwnd = 24;
        let work = view("Code - Visual Studio Code");
        for t in 1..500 {
            let v = if t % 55 < 12 { &video } else { &work };
            assert!(!c.observe(t, "测评", v, &l, 1));
        }
        assert_eq!(c.best_anchor(500, video.target), Some(work.target));
    }
    #[test]
    fn same_browser_window_is_not_a_return_target() {
        let mut c = Coach::default();
        let l = Learning::default();
        let study = view("Rust 文档");
        let mut editor = view("Visual Studio Code");
        editor.target.hwnd = 72;
        for t in 1..50 {
            c.observe(
                t,
                "实现 Rust 程序",
                if t < 35 { &editor } else { &study },
                &l,
                1,
            );
        }
        let video = view("精彩集锦 - 抖音");
        for t in 50..150 {
            c.observe(t, "实现 Rust 程序", &video, &l, 1);
        }
        assert_eq!(c.pending.unwrap().return_to, Some(editor.target));
        c.no_window(400);
        assert!(c.pending.is_none());
        assert_eq!(c.best_anchor(3000, video.target), None);
    }
    #[test]
    fn feed_with_changing_titles_accumulates() {
        let mut c = Coach::default();
        let l = Learning::default();
        let titles = ["旅行 - 抖音", "做饭 - 抖音", "小狗 - 抖音"];
        assert!((1..75).any(|t| c.observe(
            t,
            "改代码",
            &view(titles[(t as usize / 4) % 3]),
            &l,
            1
        )));
        c.feedback(&mut Learning::default(), 80, false);
        assert!(c.pending.is_none());
    }
}
