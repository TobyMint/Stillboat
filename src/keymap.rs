//! A US tenkeyless board rendered exclusively from aggregate Set 1 counters.
//! Keycap legends identify physical positions, independent of the active IME.
use crate::design::{
    DARK, INK, LATIN, LINE, MUTED, PALE, PAPER, TEAL, TEXT, bold, center, col, row, tooltip, txt,
};
use gpui::{Div, FontWeight, Role, div, prelude::*, px, relative, rgb};
use std::collections::BTreeMap;

type Counts = BTreeMap<u16, u64>;

// Widths are in quarter-key units. Zero scan codes reserve physical gaps.
type Cap = (u16, &'static str, u8);
const MAIN: [&[Cap]; 6] = [
    &[
        (0x01, "Esc", 4),
        (0, "", 4),
        (0x3b, "F1", 4),
        (0x3c, "F2", 4),
        (0x3d, "F3", 4),
        (0x3e, "F4", 4),
        (0, "", 2),
        (0x3f, "F5", 4),
        (0x40, "F6", 4),
        (0x41, "F7", 4),
        (0x42, "F8", 4),
        (0, "", 2),
        (0x43, "F9", 4),
        (0x44, "F10", 4),
        (0x57, "F11", 4),
        (0x58, "F12", 4),
    ],
    &[
        (0x29, "\u{60}", 4),
        (0x02, "1", 4),
        (0x03, "2", 4),
        (0x04, "3", 4),
        (0x05, "4", 4),
        (0x06, "5", 4),
        (0x07, "6", 4),
        (0x08, "7", 4),
        (0x09, "8", 4),
        (0x0a, "9", 4),
        (0x0b, "0", 4),
        (0x0c, "-", 4),
        (0x0d, "=", 4),
        (0x0e, "Backspace", 8),
    ],
    &[
        (0x0f, "Tab", 6),
        (0x10, "Q", 4),
        (0x11, "W", 4),
        (0x12, "E", 4),
        (0x13, "R", 4),
        (0x14, "T", 4),
        (0x15, "Y", 4),
        (0x16, "U", 4),
        (0x17, "I", 4),
        (0x18, "O", 4),
        (0x19, "P", 4),
        (0x1a, "[", 4),
        (0x1b, "]", 4),
        (0x2b, "\\", 6),
    ],
    &[
        (0x3a, "Caps", 7),
        (0x1e, "A", 4),
        (0x1f, "S", 4),
        (0x20, "D", 4),
        (0x21, "F", 4),
        (0x22, "G", 4),
        (0x23, "H", 4),
        (0x24, "J", 4),
        (0x25, "K", 4),
        (0x26, "L", 4),
        (0x27, ";", 4),
        (0x28, "'", 4),
        (0x1c, "Enter", 9),
    ],
    &[
        (0x2a, "Shift", 9),
        (0x2c, "Z", 4),
        (0x2d, "X", 4),
        (0x2e, "C", 4),
        (0x2f, "V", 4),
        (0x30, "B", 4),
        (0x31, "N", 4),
        (0x32, "M", 4),
        (0x33, ",", 4),
        (0x34, ".", 4),
        (0x35, "/", 4),
        (0x36, "Shift", 11),
    ],
    &[
        (0x1d, "Ctrl", 5),
        (0x15b, "Win", 5),
        (0x38, "Alt", 5),
        (0x39, "Space", 25),
        (0x138, "Alt", 5),
        (0x15c, "Win", 5),
        (0x15d, "Menu", 5),
        (0x11d, "Ctrl", 5),
    ],
];
const NAV: [&[Cap]; 6] = [
    &[(0x137, "PrtSc", 4), (0x46, "ScrLk", 4), (0x145, "Pause", 4)],
    &[(0x152, "Ins", 4), (0x147, "Home", 4), (0x149, "PgUp", 4)],
    &[(0x153, "Del", 4), (0x14f, "End", 4), (0x151, "PgDn", 4)],
    &[(0, "", 12)],
    &[(0, "", 4), (0x148, "↑", 4), (0, "", 4)],
    &[(0x14b, "←", 4), (0x150, "↓", 4), (0x14d, "→", 4)],
];

const SCAN: u16 = 0x01ff;
const MODIFIERS: [(u16, &str); 4] = [
    (0x1000, "Win"),
    (0x0200, "Ctrl"),
    (0x0400, "Alt"),
    (0x0800, "Shift"),
];
const TOP: usize = 5;

// (face, bevel, legend). Never use pale ink over mid-tones.
const TONES: [(u32, u32, u32); 6] = [
    (0xfffef9, 0xcbd0c5, 0x536259),
    (0xe0eddf, 0xb8caba, 0x294d3b),
    (0xbcdac5, 0x98b9a5, 0x1c4233),
    (0x8ab89b, 0x739e83, 0x112f25),
    (0x477961, 0x345e49, 0xfffef9),
    (TEAL, DARK, 0xfffef9),
];

fn heat(count: u64, peak: u64) -> usize {
    if count == 0 || peak == 0 {
        return 0;
    }
    if count >= peak {
        return TONES.len() - 1;
    }
    // Log spacing keeps uncommon keys legible even when Space dominates.
    let ratio = (count as f64).ln_1p() / (peak as f64).ln_1p();
    (1 + (ratio * 4.) as usize).min(TONES.len() - 2)
}

fn name(code: u16) -> String {
    let special = match code {
        0x1d => "左 Ctrl",
        0x11d => "右 Ctrl",
        0x2a => "左 Shift",
        0x36 => "右 Shift",
        0x38 => "左 Alt",
        0x138 => "右 Alt",
        0x15b => "左 Win",
        0x15c => "右 Win",
        0x3a => "Caps Lock",
        0x137 => "Print Screen",
        0x46 => "Scroll Lock",
        0x152 => "Insert",
        0x153 => "Delete",
        0x149 => "Page Up",
        0x151 => "Page Down",
        0x45 => "Num Lock",
        0x37 => "Num *",
        0x135 => "Num /",
        0x4a => "Num −",
        0x4e => "Num +",
        0x11c => "Num Enter",
        0x53 => "Num .",
        0x47 => "Num 7",
        0x48 => "Num 8",
        0x49 => "Num 9",
        0x4b => "Num 4",
        0x4c => "Num 5",
        0x4d => "Num 6",
        0x4f => "Num 1",
        0x50 => "Num 2",
        0x51 => "Num 3",
        0x52 => "Num 0",
        0x56 => "ISO \\",
        0x120 => "静音",
        0x12e => "音量减",
        0x130 => "音量加",
        0x122 => "播放 / 暂停",
        0x110 => "上一首",
        0x119 => "下一首",
        0x64..=0x6e => return format!("F{}", code - 0x64 + 13),
        0x76 => "F24",
        _ => {
            return MAIN
                .iter()
                .chain(NAV.iter())
                .flat_map(|r| r.iter())
                .find(|k| k.0 != 0 && k.0 == code)
                .map(|k| k.1.to_string())
                .unwrap_or_else(|| format!("SC {code:03X}"));
        }
    };
    special.to_string()
}

fn shortcut(code: u16, compact: bool) -> String {
    let mut parts = Vec::with_capacity(5);
    for (flag, label) in MODIFIERS {
        if code & flag != 0 {
            parts.push(label);
        }
    }
    let key = name(code & SCAN);
    parts.push(&key);
    parts.join(if compact { "+" } else { " + " })
}

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::with_capacity(digits.len() + 6);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(c);
    }
    text
}

fn short_count(n: u64) -> String {
    match n {
        0..=999_999 => grouped(n),
        1_000_000..=99_999_999 => format!("{:.1}万", n as f64 / 1e4),
        100_000_000..=999_999_999_999 => format!("{:.1}亿", n as f64 / 1e8),
        _ => format!("{:.1e}", n as f64),
    }
}

#[derive(Clone, Copy)]
struct Layout {
    pitch: f32,
    gap: f32,
    inset: f32,
    key_height: f32,
}

impl Layout {
    fn new(width: f32) -> Self {
        let compact = width < 745.;
        let inset = if compact { 8. } else { 10. };
        let gap = if compact { 3. } else { 4. };
        let pitch = (width - 2. * (inset + 1.) + gap) / 18.35;
        Self {
            pitch,
            gap,
            inset,
            key_height: if compact { 26. } else { 27. },
        }
    }
    fn key_width(self, quarters: u8) -> f32 {
        self.pitch * quarters as f32 / 4. - self.gap
    }
    fn row_height(self, idx: usize) -> f32 {
        if idx == 0 { 22. } else { self.key_height }
    }
}

fn legend(width: f32) -> Div {
    let size = ((width - 46.) / 6.).clamp(6., 11.);
    center()
        .w(px(width))
        .gap(px(3.))
        .child(txt("少", 10., MUTED))
        .children(
            TONES
                .iter()
                .map(|&(face, _, _)| div().size(px(size)).rounded(px(2.5)).bg(rgb(face))),
        )
        .child(txt("多", 10., MUTED))
}

fn cap(key: Cap, layout: Layout, line: usize, keys: &Counts, peak: u64) -> Div {
    let (scan, printed, quarters) = key;
    let width = layout.key_width(quarters);
    let height = layout.row_height(line);
    let tile = div().flex_shrink_0().w(px(width)).h(px(height));
    if scan == 0 {
        return tile;
    }
    let hits = keys.get(&scan).copied().unwrap_or_default();
    let (face, lip, ink) = TONES[heat(hits, peak)];
    let hint = format!("{}  ·  {} 次", name(scan), grouped(hits));
    let narrow = width < 36.;
    let text = match (printed, narrow) {
        ("PrtSc", true) => "Prt",
        ("ScrLk", true) => "Scr",
        ("Pause", true) => "Brk",
        _ => printed,
    };
    let font = if matches!(text.as_bytes(), [b'A'..=b'Z']) {
        13.
    } else if matches!(scan, 0x148 | 0x14b | 0x150 | 0x14d) {
        14.
    } else if narrow && text.len() >= 4 {
        9.4
    } else if line == 0 || text.len() > 3 {
        10.5
    } else {
        12.
    };
    let radius = if line == 0 { 4.5 } else { 6. };
    let keycap = center()
        .relative()
        .size_full()
        .id(("physical-key", scan as usize))
        .role(Role::Label)
        .aria_label(hint.clone())
        .tooltip(tooltip(hint))
        .border_1()
        .border_color(rgb(lip))
        .rounded(px(radius))
        .bg(rgb(face))
        .hover(|s| s.border_color(rgb(0xb26a42)))
        .child(
            txt(text, font, ink)
                .font_family(if matches!(scan, 0x148 | 0x14b | 0x150 | 0x14d) {
                    "Segoe UI Symbol"
                } else {
                    LATIN
                })
                .line_height(px(height - 5.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap(),
        )
        .when(matches!(scan, 0x21 | 0x24), |e| {
            e.child(
                div()
                    .absolute()
                    .w(px(8.))
                    .h(px(1.25))
                    .bottom(px(2.5))
                    .left(px((width - 10.) / 2.))
                    .rounded_full()
                    .bg(rgb(ink))
                    .opacity(0.48),
            )
        });
    tile.bg(rgb(lip))
        .rounded(px(radius))
        .pb(px(1.5))
        .child(keycap)
}

fn board(keys: &Counts, layout: Layout) -> Div {
    let peak = MAIN
        .iter()
        .chain(NAV.iter())
        .flat_map(|r| r.iter())
        .filter(|k| k.0 != 0)
        .filter_map(|k| keys.get(&k.0))
        .copied()
        .max()
        .unwrap_or_default();
    let cluster = |caps: &[Cap], idx: usize| {
        row()
            .gap(px(layout.gap))
            .flex_shrink_0()
            .children(caps.iter().map(|&key| cap(key, layout, idx, keys, peak)))
    };
    col()
        .w_full()
        .flex_shrink_0()
        .gap(px(4.))
        .p(px(layout.inset))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(0xdadfd4))
        .bg(rgb(0xeeefe7))
        .children((0..MAIN.len()).map(|i| {
            row()
                .w_full()
                .flex_shrink_0()
                .gap(px(layout.pitch * 0.35 + layout.gap))
                .when(i == 0, |e| e.mb(px(3.)))
                .child(cluster(MAIN[i], i))
                .child(if i == 3 {
                    legend(layout.key_width(12))
                } else {
                    cluster(NAV[i], i)
                })
        }))
}

fn ordered(counts: &Counts, chord: bool) -> Vec<(u16, u64)> {
    let mut entries = counts
        .iter()
        .filter_map(|(&code, &n)| {
            let valid = if chord {
                code <= 0x1fff && code & 0x1e00 != 0
            } else {
                code <= SCAN
            };
            (valid && n > 0 && code & SCAN != 0).then_some((code, n))
        })
        .collect::<Vec<_>>();
    entries.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries
}

fn ranking(counts: &Counts, chord: bool, width: f32) -> Div {
    let all = ordered(counts, chord);
    let peak = all.first().map_or(1, |item| item.1);
    let title = if chord {
        "常用快捷键"
    } else {
        "常用键"
    };
    let suffix = if chord { "种组合" } else { "个键位" };
    let tint = if chord { 0xb17a4d } else { TEAL };
    // Keep bar lengths comparable within each list, regardless of label length.
    let label_fraction = if chord { 0.48 } else { 0.30 };
    let mut content = col().flex_1().min_w(px(0.)).gap(px(1.)).child(
        row()
            .w_full()
            .justify_between()
            .mb(px(4.))
            .child(bold(title, 14., INK))
            .child(txt(
                format!("共 {} {suffix}", grouped(all.len() as u64)),
                11.5,
                MUTED,
            )),
    );
    if all.is_empty() {
        let hint = if chord {
            "暂无快捷键记录"
        } else {
            "暂无按键记录"
        };
        return content.child(row().h(px(38.)).child(txt(hint, 12., MUTED)));
    }
    for (index, (code, n)) in all.into_iter().take(TOP).enumerate() {
        let full = if chord {
            shortcut(code, false)
        } else {
            name(code)
        };
        let label = if chord && (width < 760. || full.chars().count() > 18) {
            shortcut(code, true)
        } else {
            full.clone()
        };
        let hint = format!("{}  ·  {} 次", full, grouped(n));
        let fraction = n as f32 / peak as f32;
        let id = if chord { "rank-combo" } else { "rank-key" };
        let metric = row()
            .id((id, code as usize))
            .role(Role::Label)
            .aria_label(hint.clone())
            .tooltip(tooltip(hint))
            .h(px(21.))
            .gap(px(7.))
            .w_full()
            .rounded(px(4.))
            .hover(|h| h.bg(rgb(PALE)))
            .child(
                txt(
                    format!("{:02}", index + 1),
                    11.,
                    if index == 0 { tint } else { MUTED },
                )
                .w(px(16.))
                .flex_shrink_0()
                .font_family(LATIN),
            )
            .child(
                txt(label, 12., TEXT)
                    .truncate()
                    .w(relative(label_fraction))
                    .min_w(px(0.))
                    .font_weight(FontWeight::MEDIUM),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(18.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(0xe7e9e0))
                    .child(
                        div()
                            .w(relative(fraction))
                            .min_w(px(2.))
                            .h_full()
                            .rounded_full()
                            .bg(rgb(tint))
                            .opacity(if index == 0 { 0.95 } else { 0.68 }),
                    ),
            )
            .child(
                txt(short_count(n), 12., INK)
                    .text_right()
                    .w(px(58.))
                    .flex_shrink_0()
                    .font_family(LATIN)
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap(),
            );
        content = content.child(metric);
    }
    content
}

/// Width is the available inner width of the containing page in logical pixels.
pub fn keyboard(keys: &BTreeMap<u16, u64>, combos: &BTreeMap<u16, u64>, width: f32) -> Div {
    let gap = if width < 745. { 13. } else { 20. };
    col()
        .w_full()
        .flex_shrink_0()
        .gap(px(12.))
        .bg(rgb(PAPER))
        .child(board(keys, Layout::new(width)))
        .child(
            row()
                .w_full()
                .items_stretch()
                .gap(px(gap))
                .child(ranking(keys, false, width))
                .child(div().w(px(1.)).bg(rgb(LINE)))
                .child(ranking(combos, true, width)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_rows_and_physical_sides_are_preserved() {
        let mut codes = std::collections::BTreeSet::new();
        for (rows, total) in [(MAIN, 60u8), (NAV, 12u8)] {
            for r in rows {
                assert_eq!(r.iter().map(|cap| cap.2).sum::<u8>(), total);
                for &(c, _, _) in r {
                    if c != 0 {
                        assert!(codes.insert(c), "duplicate scan code {c:03x}");
                    }
                }
            }
        }
        assert_eq!(codes.len(), 87);
        assert_ne!(name(0x1d), name(0x11d));
        assert_ne!(name(0x1c), name(0x11c));
        assert_ne!(name(0x48), name(0x148));
        assert_eq!(name(0x10), "Q");
        assert_eq!(name(0x39), "Space");
        assert_eq!(name(0x1ff), "SC 1FF");
    }

    #[test]
    fn keyboard_fits_narrow_and_wide_stats_pages() {
        for width in [630., 680., 744., 745., 800., 920., 960.] {
            let l = Layout::new(width);
            for line in 0..6 {
                let sum = |keys: &[Cap]| {
                    keys.iter().map(|k| l.key_width(k.2) + l.gap).sum::<f32>() - l.gap
                };
                let w =
                    2. * (l.inset + 1.) + sum(MAIN[line]) + l.gap + l.pitch * 0.35 + sum(NAV[line]);
                assert!((width - w).abs() < 0.01);
            }
            assert!(l.key_width(4) >= 30.);
            let board_h = 2. * (l.inset + 1.) + 22. + 5. * l.key_height + 4. * 5. + 3.;
            assert!(board_h + 12. + 22. + 4. + 5. * 22. <= 355.);
        }
    }

    #[test]
    fn scale_and_rank_are_stable_for_sparse_and_large_maps() {
        assert_eq!(heat(0, 0), 0);
        assert_eq!(heat(0, 42), 0);
        assert_eq!(heat(u64::MAX, u64::MAX), 5);
        assert!(heat(1, u64::MAX) > 0);
        let levels = (0..2000).map(|v| heat(v, 1999)).collect::<Vec<_>>();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]));
        let data = Counts::from([(0, 9000), (0x10, 9), (0x20, 9), (0x30, 0), (0x40, u64::MAX)]);
        assert_eq!(
            ordered(&data, false),
            [(0x40, u64::MAX), (0x10, 9), (0x20, 9)]
        );
        assert!(ordered(&data, true).is_empty());
        assert_eq!(grouped(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn shortcut_flags_leave_extended_scan_codes_intact() {
        assert_eq!(shortcut(0x200 | 0x2e, false), "Ctrl + C");
        assert_eq!(shortcut(0x200 | 0x400 | 0x153, true), "Ctrl+Alt+Delete");
        assert_eq!(
            shortcut(0x1e00 | 0x11c, false),
            "Win + Ctrl + Alt + Shift + Num Enter"
        );
        assert_eq!(shortcut(0x1000 | 0x800 | 0x1f, true), "Win+Shift+S");
        let chords = Counts::from([(0x200, 15), (0x2e, 25), (0x22e, 3), (0x8200, 12)]);
        assert_eq!(ordered(&chords, true), [(0x22e, 3)]);
    }

    #[test]
    fn every_keycap_keeps_its_legend_readable() {
        fn luminance(rgb: u32) -> f64 {
            let channel = |shift: u32| {
                let value = f64::from((rgb >> shift) & 255) / 255.;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        }
        for (face, _, ink) in TONES {
            let (a, b) = (luminance(face), luminance(ink));
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
        }
    }

    #[cfg(feature = "ui-tests")]
    #[test]
    fn keymap_paints_empty_and_populated_boards_at_both_sizes() {
        use gpui::{Context, IntoElement, Render, TestApp, Window, size};
        struct Board {
            keys: Counts,
            combos: Counts,
        }
        impl Render for Board {
            fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                keyboard(&self.keys, &self.combos, f32::from(w.viewport_size().width))
            }
        }
        let mut app = TestApp::new();
        let mut window = app.open_window(|_, _| Board {
            keys: Counts::new(),
            combos: Counts::new(),
        });
        for (width, scale) in [(630., 1.25), (960., 1.5)] {
            window.simulate_scale_factor_change(scale);
            window.simulate_resize(size(px(width), px(355.)));
            window.update(|board, w, cx| {
                w.bounds_changed(cx);
                board.keys.clear();
                board.combos.clear();
                cx.notify();
            });
            window.draw();
            window.update(|board, _, cx| {
                board.keys = Counts::from([
                    (0x1e, 1),
                    (0x39, 12_000),
                    (0x11d, 55),
                    (0x1c, 800),
                    (0x14b, 21),
                ]);
                board.combos = Counts::from([(0x22e, 4), (0x1e00 | 0x137, u64::MAX)]);
                cx.notify();
            });
            window.draw();
            window.update(|_, w, _| {
                let hot = gpui::Background::from(rgb(TEAL));
                assert!(w.painted_quads().iter().any(|q| q.background == hot
                    && q.bounds.size.width.0 > 130. * scale
                    && q.bounds.origin.y.0 < 200. * scale));
            });
        }
    }
}
