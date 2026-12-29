//! Read-only import of KeyStats for Windows v1.58 daily totals.
//!
//! The Windows models and export envelope are documented in the upstream
//! KeyStats.Windows/KeyStats/{Models/DailyStats,Services/StatsManager}.cs.
//! InputMonitorService.cs already divides absolute wheel deltas by 120.
//! Ignore unknown fields directly in Serde; a generic JSON tree would retain
//! the per-key, per-app and device details that we deliberately do not import.

use anyhow::{Result, anyhow, ensure};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImportDay {
    pub keys: u64,
    /// Left, right, middle, back, forward.
    pub buttons: [u64; 5],
    /// Uncalibrated cursor path length in pixels.
    pub pixels: f64,
    /// Wheel detents, including fractional detents from precision scrolling.
    pub ticks: f64,
    pub peak_keys: u32,
    pub peak_clicks: u32,
}

type History = BTreeMap<String, WindowsDay>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    version: Option<u32>,
    scope: Option<String>,
    history: Option<History>,
    current_stats: Option<WindowsDay>,
    // These are shape markers, never data to retain.
    date: Option<IgnoredAny>,
    hourly_stats: Option<IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WindowsDay {
    date: Option<String>,
    key_presses: u64,
    left_clicks: u64,
    right_clicks: u64,
    middle_clicks: u64,
    side_back_clicks: u64,
    side_forward_clicks: u64,
    mouse_distance: f64,
    scroll_distance: f64,
    #[serde(rename = "peakKPS")]
    peak_keys: f64,
    #[serde(rename = "peakCPS")]
    peak_clicks: f64,
}

fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|error| {
        // Do not echo arbitrary values from a selected file into diagnostics.
        anyhow!(
            "KeyStats Windows 文件格式或数值无效（第 {} 行，第 {} 列）。",
            error.line(),
            error.column()
        )
    })
}

fn calendar_day(text: &str) -> Result<NaiveDate> {
    // Keep the source calendar day: converting local midnight to UTC can
    // silently move the entire record to the previous day.
    let bad_date = || anyhow!("KeyStats 记录的日期无效。");
    let prefix = text.get(..10).ok_or_else(bad_date)?;
    let date = NaiveDate::parse_from_str(prefix, "%Y-%m-%d").map_err(|_| bad_date())?;
    if text.len() != 10 {
        ensure!(
            DateTime::parse_from_rfc3339(text).is_ok()
                || NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").is_ok(),
            "KeyStats 记录的日期时间无效。"
        );
    }
    ensure!(
        date.to_string() == prefix && !prefix.starts_with("0000"),
        "KeyStats 记录的日期无效。"
    );
    Ok(date)
}

impl WindowsDay {
    fn normalize(self, key: Option<&str>) -> Result<(NaiveDate, ImportDay)> {
        let fallback = key.map(calendar_day).transpose()?;
        let embedded = self.date.as_deref().map(calendar_day).transpose()?;
        let date = match (fallback, embedded) {
            (Some(a), Some(b)) => {
                ensure!(a == b, "KeyStats 的历史日期与记录日期不一致。");
                a
            }
            (Some(date), None) | (None, Some(date)) => date,
            (None, None) => return Err(anyhow!("KeyStats 单日记录缺少日期。")),
        };
        let buttons = [
            self.left_clicks,
            self.right_clicks,
            self.middle_clicks,
            self.side_back_clicks,
            self.side_forward_clicks,
        ];
        // Upstream stores the six counts as nonnegative System.Int32 values.
        ensure!(
            self.key_presses <= i32::MAX as u64 && buttons.iter().all(|&n| n <= i32::MAX as u64),
            "{date} 的按键或点击次数超出 KeyStats Windows 支持的范围。"
        );
        ensure!(
            [self.mouse_distance, self.scroll_distance]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0),
            "{date} 的鼠标移动或滚动数据无效。"
        );
        // Peaks are doubles in Windows exports. Match KeyStats' positive
        // midpoints-away-from-zero display policy, without saturating casts.
        let peak = |v: f64| -> Result<u32> {
            ensure!(
                (0.0..=f64::from(u32::MAX)).contains(&v),
                "{date} 的键鼠速度峰值无效。"
            );
            Ok(v.round() as u32)
        };
        Ok((
            date,
            ImportDay {
                keys: self.key_presses,
                buttons,
                pixels: self.mouse_distance,
                ticks: self.scroll_distance,
                peak_keys: peak(self.peak_keys)?,
                peak_clicks: peak(self.peak_clicks)?,
            },
        ))
    }
}

/// Parse a Windows export, history.json or daily_stats.json. Only the caller
/// handles files, user confirmation, persistence and existing Stillboat data.
pub fn parse(bytes: &[u8]) -> Result<BTreeMap<NaiveDate, ImportDay>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    ensure!(
        bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'),
        "请选择 KeyStats Windows 的 UTF-8 JSON 导出文件、history.json 或 daily_stats.json。"
    );
    let doc: Envelope = read(bytes)?;
    ensure!(
        doc.hourly_stats.is_none(),
        "不支持含 hourlyStats 的 macOS 导出文件，滚动量单位与 Windows 不同。"
    );
    let wrapped = doc.version.is_some()
        || doc.scope.is_some()
        || doc.history.is_some()
        || doc.current_stats.is_some();
    let (history, current) = if wrapped {
        ensure!(
            doc.version == Some(1),
            "仅支持 KeyStats Windows 版本 1 的 JSON 导出格式。"
        );
        ensure!(
            doc.date.is_none()
                && doc
                    .scope
                    .as_deref()
                    .is_none_or(|s| s == "currentDevice" || s.trim().is_empty()),
            "请选择 KeyStats Windows 当前设备的本地导出文件。"
        );
        (doc.history.unwrap_or_default(), doc.current_stats)
    } else if doc.date.is_some() {
        (History::new(), Some(read::<WindowsDay>(bytes)?))
    } else {
        (read::<History>(bytes)?, None)
    };

    let mut days = BTreeMap::new();
    for (key, raw) in history {
        let (date, day) = raw.normalize(Some(&key))?;
        ensure!(
            days.insert(date, day).is_none(),
            "KeyStats 历史中有重复的日期。"
        );
    }
    if let Some(raw) = current {
        let (date, day) = raw.normalize(None)?;
        // KeyStats mirrors its current day in history. It imports the current
        // snapshot last, replacing the mirror even if the snapshot is empty.
        days.insert(date, day);
    }
    days.retain(|_, d| *d != ImportDay::default());
    ensure!(!days.is_empty(), "文件中没有可导入的非空键鼠统计。");
    Ok(days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_export_current_replaces_history_and_omits_empty_days() {
        let input = br#"{
            "version": 1, "scope": "currentDevice", "exportedAt": "2026-12-29T01:02:03Z",
            "currentStats": {"date": "2026-12-29T00:00:00+08:00", "keyPresses": 12},
            "history": {
                "2026-12-27": {"date":"2026-12-27T00:00:00", "keyPresses":0},
                "2026-12-28": {"date":"2026-12-28T00:00:00Z", "keyPresses":3},
                "2026-12-29": {"date":"2026-12-29", "keyPresses":10}
            }
        }"#;
        let days = parse(input).unwrap();
        assert_eq!(days.len(), 2);
        assert_eq!(days[&calendar_day("2026-12-29").unwrap()].keys, 12);
        assert_eq!(days.values().map(|d| d.keys).sum::<u64>(), 15);
    }

    #[test]
    fn daily_file_preserves_raw_units_and_skips_private_tables() {
        let input = br#"{
            "date":"2024-02-29T00:00:00.0000000+08:00", "keyPresses":27,
            "leftClicks":11, "rightClicks":12, "middleClicks":3,
            "sideBackClicks":4, "sideForwardClicks":5,
            "mouseDistance":250.125, "scrollDistance":1.75,
            "peakKPS": 7.0, "peakCPS":4.5,
            "keyPressCounts":{"unused":123}, "appStats":{"unused":{"keyPresses":9999}},
            "deviceId":"unused"
        }"#;
        let days = parse(input).unwrap();
        let key = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(
            days[&key],
            ImportDay {
                keys: 27,
                buttons: [11, 12, 3, 4, 5],
                pixels: 250.125,
                ticks: 1.75,
                peak_keys: 7,
                peak_clicks: 5,
            }
        );
    }

    #[test]
    fn history_file_accepts_utf8_bom_and_uses_day_key_when_date_absent() {
        let input = b"\xef\xbb\xbf {\"2026-01-01\":{\"scrollDistance\":0.25}}";
        let days = parse(input).unwrap();
        assert_eq!(days[&calendar_day("2026-01-01").unwrap()].ticks, 0.25);
    }

    #[test]
    fn invalid_dates_numbers_and_formats_fail_the_entire_import() {
        for json in [
            "",
            "[]",
            "{}",
            r#"{"date":"2026-02-29","keyPresses":1}"#,
            r#"{"date":"2026-02-28broken","keyPresses":1}"#,
            r#"{"2025-01-02":{"date":"2025-01-01","keyPresses":1}}"#,
            r#"{"2025-01-01":{"leftClicks":-3}}"#,
            r#"{"2025-01-01":{"keyPresses":2147483648}}"#,
            r#"{"2025-01-01":{"mouseDistance":-0.01}}"#,
            r#"{"2025-01-01":{"scrollDistance":1e999}}"#,
            r#"{"2025-01-01":{"keyPresses":2},"2025-01-02":{"peakKPS":-1}}"#,
            r#"{"date":"2026-01-01","peakCPS":4294967296}"#,
            r#"{"version":2,"history":{"2025-01-01":{"keyPresses":5}}}"#,
            r#"{"version":1,"scope":"other","history":{"2025-01-01":{"keyPresses":1}}}"#,
            r#"{"version":1,"hourlyStats":{},"currentStats":{"date":"2026-01-01","keyPresses":1}}"#,
            r#"{"date":"2026-01-01","keyPressCounts":{"unused":99}}"#,
        ] {
            assert!(parse(json.as_bytes()).is_err(), "{json}");
        }
    }

    #[test]
    fn invalid_field_contents_are_never_returned_in_an_error() {
        let input = br#"{"date":"wrong","keyPresses":"not_for_logging"}"#;
        let err = parse(input).unwrap_err();
        assert!(!format!("{err:#}").contains("not_for_logging"));
    }
}
