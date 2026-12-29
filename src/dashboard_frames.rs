//! Native Direct3D read-back of known test data, never of the user's desktop.
use super::*;
use crate::activity::{Panel, Period, Report};
use crate::metrics::{Counts, Metric, Sheet, Speed};
use gpui::{AsyncApp, WindowHandle};

fn totals(n: u64) -> Counts {
    Counts {
        keys: n,
        buttons: [n * 12 / 100, n * 2 / 100, n / 124, n / 39, n / 141],
        travel: n * 382_470,
        wheel: [n * 42, n * 3],
        peak_keys: 13,
        peak_clicks: 7,
    }
}
fn seed(h: &mut Home) {
    let today = date(now());
    h.compact = false;
    h.preview = false;
    h.popup_until = 0;
    h.goal_prompt = false;
    h.book.active = None;
    h.book.history.clear();
    h.book.inputs.clear();
    h.book.prefs.input.keymap = true;
    h.book.prefs.input.apps = true;
    h.book.prefs.minutes = 0;
    h.book.draft = "把实验结果写进报告".into();
    let t = now() - 2362;
    h.book.start(t);
    let s = h.book.active.as_mut().unwrap();
    s.spans = vec![session::Span {
        kind: Kind::Work,
        start: t,
        end: t + 2362,
    }];
    s.cursor = t + 2362;
    let log = s.input.as_mut().unwrap();
    for offset in 0..30 {
        let d = today - chrono::Duration::days(offset);
        let mut sheet = Sheet::default();
        let mut focus = Sheet::default();
        let slots = [
            75_u64, 16, 0, 0, 0, 0, 0, 35, 153, 845, 1332, 721, 173, 210, 510, 1116, 834, 569, 371,
            0, 0, 0, 0, 0,
        ];
        for (i, c) in slots.into_iter().enumerate() {
            let sum = if offset == 0 {
                c
            } else {
                c * (14 + (offset * 17 + i as i64 * 9 + offset * offset) % 85) as u64 / 78
            };
            let part = if (8..=16).contains(&i) {
                sum * (18 + (i as u64 * 7) % 50) / 80
            } else {
                0
            };
            sheet.hours.insert(i as u8, totals(sum));
            sheet.total.n.add(&totals(sum));
            focus.hours.insert(i as u8, totals(part));
            focus.total.n.add(&totals(part));
        }
        for map in [&mut sheet, &mut focus] {
            for i in 0x02u16..0x39 {
                map.total.keys.insert(i, ((i * i * 7 % 317) as u64 + 3) / 2);
            }
            for (key, n) in [
                (0x39, 603),
                (0x0e, 340),
                (0x1c, 259),
                (0x1e, 352),
                (0x1f, 241),
                (0x12, 312),
                (0x2a, 231),
                (0x1d, 191),
                (0x148, 15),
                (0x150, 18),
            ] {
                map.total.keys.insert(key, n);
            }
            for (c, n) in [
                (0x22e, 94),
                (0x22f, 79),
                (0x21f, 55),
                (0x22c, 23),
                (0x219, 11),
            ] {
                map.total.combos.insert(c, n);
            }
            for (name, pc) in [
                ("Code", 37),
                ("chrome", 23),
                ("Nomo", 18),
                ("WindowsTerminal", 11),
                ("Explorer", 7),
                ("Stillboat", 4),
            ] {
                map.total
                    .apps
                    .insert(name.into(), totals(map.total.n.keys * pc / 100));
            }
        }
        if offset == 0 {
            log.days.insert(d, focus);
        } else {
            let mut other = session::Session::new("另一件事", &h.book.prefs, t - 86400 * offset, 0);
            other.input.as_mut().unwrap().days.insert(d, focus);
            h.book.history.push(other);
        }
        h.book.inputs.insert(d, sheet);
    }
    let total = log.counts().keys;
    for n in 30..365i64 {
        let day = today - chrono::Duration::days(n);
        if n % 11 == 0 || n % 7 == 0 || (125..=134).contains(&n) {
            continue;
        }
        let keys = ((n * n * 361 + n * 239) % 9200 + 200) as u64;
        h.book.inputs.entry(day).or_default().total.n = totals(keys);
    }
    let weights: Vec<u64> = (0..40).map(|m| 15 + (m * 47) % 120).collect();
    let sum = weights.iter().sum::<u64>();
    let mut spent = 0;
    for (i, w) in weights.into_iter().enumerate() {
        let keys = if i == 39 {
            total - spent
        } else {
            total * w / sum
        };
        spent += keys;
        log.minutes.insert(i as u32, totals(keys));
    }
    for i in 0..60 {
        h.meter.live(
            now() - 59 + i,
            Speed {
                keys: if i % 7 < 3 {
                    0
                } else {
                    2 + ((i * i * 7) % 10) as u32
                },
                clicks: (i * 13 % 4) as u32,
            },
            Speed {
                keys: ((i * 5 + 3) % 8) as u32,
                clicks: (i * 13 % 3) as u32,
            },
        );
    }
    h.page = Page::Stats;
}

async fn frame(
    cx: &mut AsyncApp,
    main: WindowHandle<Home>,
    name: &str,
    width: f32,
    height: f32,
) -> anyhow::Result<()> {
    let hwnd = main.update(cx, |_, w, _| Handle::from(w))?;
    hwnd.size_hidden(width, height);
    for _ in 0..2 {
        cx.update_window(main.into(), |_, w, app| {
            w.bounds_changed(app);
            w.refresh();
            w.draw(app).clear(app);
        })?;
        cx.background_executor()
            .timer(Duration::from_millis(60))
            .await;
    }
    cx.update_window(main.into(), |_, w, _| -> anyhow::Result<()> {
        anyhow::ensure!(!hwnd.visible() && !hwnd.foreground());
        let image = w.render_to_image()?;
        let (width, height) = image.dimensions();
        let ink = image
            .pixels()
            .filter(|p| p.0[1] < 155 && p.0[3] > 128)
            .count();
        anyhow::ensure!(ink > 1000, "{name} had a blank dashboard");
        eprintln!("{name} {width}x{height}: {ink} non-paper pixels");
        if let Some(dir) = std::env::var_os("STILLBOAT_TEST_FRAMES") {
            image.save(std::path::Path::new(&dir).join(format!("{name}.png")))?;
        }
        Ok(())
    })?
}

pub async fn exercise(
    cx: &mut AsyncApp,
    main: WindowHandle<Home>,
    popup: WindowHandle<Bubble>,
) -> anyhow::Result<()> {
    main.update(cx, |h, _, app| {
        seed(h);
        h.reset_scroll();
        app.notify();
    })?;
    main.update(cx, |h, _, app| {
        h.stats.mini = true;
        h.compact = true;
        h.update_bubble(now(), app);
    })?;
    crate::native_popup_tests::check_frame(cx, popup, "activity-bubble", false).await?;
    main.update(cx, |h, _, app| {
        h.stats.mini = false;
        h.compact = false;
        h.update_bubble(now(), app);
    })?;
    for (name, panel, period, metric, scope, line, w, h) in [
        (
            "stats-day",
            Panel::Trend,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            1000.,
            690.,
        ),
        (
            "stats-calendar",
            Panel::Calendar,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            1000.,
            690.,
        ),
        (
            "stats-week",
            Panel::Trend,
            Period::Week,
            Metric::Clicks,
            Scope::Focus,
            true,
            1000.,
            690.,
        ),
        (
            "stats-keyboard",
            Panel::Keys,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            1000.,
            690.,
        ),
        (
            "stats-apps",
            Panel::Apps,
            Period::Day,
            Metric::Travel,
            Scope::All,
            false,
            1000.,
            690.,
        ),
        (
            "stats-options",
            Panel::Options,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            1000.,
            690.,
        ),
        (
            "stats-small",
            Panel::Trend,
            Period::Month,
            Metric::Travel,
            Scope::All,
            false,
            735.,
            535.,
        ),
        (
            "keyboard-small",
            Panel::Keys,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            735.,
            535.,
        ),
        (
            "stats-session",
            Panel::Trend,
            Period::Day,
            Metric::Keys,
            Scope::Live,
            false,
            1000.,
            690.,
        ),
        (
            "stats-small-options",
            Panel::Options,
            Period::Day,
            Metric::Keys,
            Scope::All,
            false,
            735.,
            535.,
        ),
        (
            "stats-small-week",
            Panel::Trend,
            Period::Week,
            Metric::Wheel,
            Scope::All,
            true,
            735.,
            535.,
        ),
    ] {
        main.update(cx, |home, _, app| {
            home.stats.panel = panel;
            home.stats.period = period;
            home.stats.metric = metric;
            home.stats.scope = scope;
            home.stats.line = line;
            if name == "stats-day" {
                home.meter.speed = Speed { keys: 6, clicks: 2 };
            }
            let report = Report::build(&home.book, &home.stats);
            assert!(report.has_data);
            home.reset_scroll();
            app.notify();
        })?;
        frame(cx, main, name, w, h).await?;
    }
    main.update(cx, |h, _, app| {
        h.page = Page::Home;
        h.reset_scroll();
        app.notify();
    })?;
    frame(cx, main, "focus-meter", 1000., 690.).await?;
    main.update(cx, |h, _, app| {
        h.book.finish("补上图注".into());
        h.page = Page::Receipt(h.book.history.len() - 1);
        h.reset_scroll();
        app.notify();
    })?;
    frame(cx, main, "receipt-meter", 1000., 690.).await?;
    main.update(cx, |h, _, app| {
        h.page = Page::Home;
        h.reset_scroll();
        app.notify();
    })?;
    frame(cx, main, "start-meter", 1000., 690.).await?;
    main.update(cx, |h, _, app| {
        h.page = Page::Stats;
        h.stats.panel = Panel::Keys;
        h.stats.scope = Scope::All;
        h.stats.metric = Metric::Keys;
        h.stats.period = Period::Day;
        h.book.prefs.input.keymap = false;
        h.book
            .inputs
            .values_mut()
            .for_each(|s| s.total.keys.clear());
        h.reset_scroll();
        app.notify();
    })?;
    frame(cx, main, "stats-disabled-keys", 1000., 690.).await?;
    main.update(cx, |h, _, app| {
        h.book = Book::default();
        h.book.prefs.hotkey = false;
        h.page = Page::Stats;
        h.stats = Nav::default();
        h.meter = Default::default();
        h.reset_scroll();
        app.notify();
    })?;
    frame(cx, main, "stats-empty", 1000., 690.).await
}
