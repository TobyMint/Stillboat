//! In-memory GPUI component tests. No desktop window, tray, global hotkey,
//! foreground inspection, external input or system notifications are involved.
use super::*;
use gpui::{NoopTextSystem, TestApp, TestAppWindow};
use std::{fs, sync::Arc};

fn rig(suffix: &str) -> (TestApp, TestAppWindow<Home>, std::path::PathBuf) {
    let dir =
        std::env::temp_dir().join(format!("stillboat-render-{}-{suffix}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let store = Store { dir: dir.clone() };
    let mut app = TestApp::with_text_system_and_assets(
        Arc::new(NoopTextSystem::new()),
        Arc::new(design::Assets),
    );
    app.update(input::bind);
    let window = app.open_window(|w, cx| Home::new(Book::default(), store, None, w, cx));
    (app, window, dir)
}
fn action(win: &mut TestAppWindow<Home>, cmd: Command) {
    win.update(|home, w, cx| home.act(cmd, w, cx));
    win.draw();
}
fn update_field(win: &mut TestAppWindow<Home>, title: &str) {
    win.update(|home, w, cx| home.input(title, "内容", w, cx));
    win.draw();
}

#[test]
fn close_defaults_to_tray_and_preserves_the_live_session_and_note() {
    let (_app, mut win, dir) = rig("tray");
    let close = |win: &mut TestAppWindow<Home>| {
        let cmd = win.read(|home, _| home.close_command());
        assert_eq!(cmd, Command::Tray);
        action(win, cmd);
    };
    win.update(|h, w, cx| h.draft("核对结果", w, cx));
    close(&mut win);
    win.read(|h, _| {
        assert_eq!(h.dialog, None);
        assert_eq!(h.store.load().unwrap().0.draft, "核对结果");
    });
    action(&mut win, Command::Expand);
    action(&mut win, Command::Start);
    close(&mut win);
    win.update(|h, _, _| {
        assert_eq!(h.dialog, None);
        let state = h.book.active.as_mut().unwrap();
        assert_eq!(state.phase, Phase::Work);
        // Model five elapsed seconds with no interaction in the hidden window.
        state.cursor -= 5;
        state.started -= 5;
        state.phase_since -= 5;
        let before = state.work();
        h.update_session(now(), false);
        assert!(h.book.active.as_ref().unwrap().work() >= before + 5);
    });
    action(&mut win, Command::Expand);
    action(&mut win, Command::Brew);
    close(&mut win);
    win.read(|h, _| {
        assert!(matches!(
            h.book.active.as_ref().unwrap().phase,
            Phase::Brew { .. }
        ))
    });
    action(&mut win, Command::Expand);
    action(&mut win, Command::Pour);
    action(&mut win, Command::Open(Dialog::Idea));
    update_field(&mut win, "还没写完的念头");
    close(&mut win);
    action(&mut win, Command::Expand);
    win.read(|home, cx| {
        assert_eq!(home.dialog, Some(Dialog::Idea));
        assert_eq!(home.edit.read(cx).input(), "还没写完的念头");
        assert_eq!(home.book.active.as_ref().unwrap().cycle, 1);
        assert!(!home.save_error);
    });
    action(&mut win, Command::Back);
    action(&mut win, Command::Leave);
    close(&mut win);
    win.read(|h, _| assert_eq!(h.book.active.as_ref().unwrap().phase, Phase::Away));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn changing_the_close_preference_persists_and_restores_the_old_behavior() {
    let (_app, mut win, dir) = rig("close_setting");
    action(&mut win, Command::Page(Page::Settings(2)));
    action(&mut win, Command::ToggleCloseToTray);
    win.read(|h, _| {
        assert!(!h.store.load().unwrap().0.prefs.close_to_tray);
        assert_eq!(h.close_command(), Command::Quit);
    });
    action(&mut win, Command::Back);
    action(&mut win, Command::Start);
    let close = win.read(|h, _| h.close_command());
    assert_eq!(close, Command::Open(Dialog::Exit));
    action(&mut win, close);
    assert_eq!(win.read(|h, _| h.dialog), Some(Dialog::Exit));
    action(&mut win, Command::Tray);
    assert_eq!(win.read(|h, _| h.dialog), None);
    action(&mut win, Command::Expand);
    action(&mut win, Command::ToggleCloseToTray);
    assert!(win.read(|h, _| h.store.load().unwrap().0.prefs.close_to_tray));
    assert_eq!(win.read(|h, _| h.close_command()), Command::Tray);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn all_panes_and_session_lifecycle() {
    let (_app, mut win, dir) = rig("panes");
    win.simulate_resize(size(px(1000.), px(690.)));
    win.draw();
    for tab in 0..=2 {
        action(&mut win, Command::Page(Page::Settings(tab)));
    }
    for dialog in [Dialog::Guide, Dialog::Forget, Dialog::Clear] {
        action(&mut win, Command::Open(dialog));
        action(&mut win, Command::Back);
    }
    action(&mut win, Command::Page(Page::Journal));
    action(&mut win, Command::Page(Page::Home));
    action(&mut win, Command::Open(Dialog::Minutes));
    update_field(&mut win, "999");
    action(&mut win, Command::Accept);
    assert_eq!(win.read(|home, _| home.dialog), Some(Dialog::Minutes));
    update_field(&mut win, "37");
    action(&mut win, Command::Accept);
    action(&mut win, Command::Select(Tea::Black));
    win.update(|home, w, cx| home.draft("写出第一段 🍵", w, cx));
    action(&mut win, Command::Start);
    win.read(|h, _| {
        let s = h.book.active.as_ref().unwrap();
        assert_eq!(s.title, "写出第一段 🍵");
        assert_eq!(s.target, 2220);
        assert_eq!(s.tea, Tea::Black);
    });
    for _ in 0..4 {
        action(&mut win, Command::Brew);
        action(&mut win, Command::ExtendBrew);
        action(&mut win, Command::Pour);
    }
    action(&mut win, Command::Open(Dialog::Pot));
    action(&mut win, Command::Select(Tea::Green));
    action(&mut win, Command::Leave);
    action(&mut win, Command::Resume(false));
    action(&mut win, Command::Open(Dialog::Rename));
    update_field(&mut win, "整理细节");
    action(&mut win, Command::Accept);
    action(&mut win, Command::Open(Dialog::Idea));
    update_field(&mut win, "想试试冷泡茶");
    action(&mut win, Command::Accept);
    action(&mut win, Command::Open(Dialog::Idea));
    update_field(&mut win, "回一条重要消息");
    action(&mut win, Command::DoNow);
    assert_eq!(
        win.read(|h, _| h
            .book
            .active
            .as_ref()
            .unwrap()
            .aside_title()
            .map(str::to_string)),
        Some("回一条重要消息".to_string())
    );
    action(&mut win, Command::ExtendAside);
    action(&mut win, Command::Resume(false));
    action(&mut win, Command::Open(Dialog::Exit));
    action(&mut win, Command::Back);
    action(&mut win, Command::Open(Dialog::Finish));
    update_field(&mut win, "补一张图");
    action(&mut win, Command::Accept);
    assert_eq!(win.read(|h, _| h.page), Page::Receipt(0));
    action(&mut win, Command::Page(Page::Journal));
    action(&mut win, Command::Page(Page::Entry(0)));
    action(&mut win, Command::FromNext(0));
    win.read(|h, cx| {
        assert_eq!(h.intent.read(cx).input(), "补一张图");
        let s = &h.book.history[0];
        assert_eq!(s.title, "整理细节");
        assert_eq!(s.cups.len(), 4);
        assert_eq!(s.notes[0].text, "想试试冷泡茶");
        assert_eq!(h.store.load().unwrap().0.history.len(), 1);
    });
    action(&mut win, Command::FromNote(0, 0));
    assert_eq!(win.read(|h, cx| h.intent.read(cx).input()), "想试试冷泡茶");
    action(&mut win, Command::Page(Page::Entry(0)));
    action(&mut win, Command::Open(Dialog::Remove(0)));
    action(&mut win, Command::Back);
    assert_eq!(win.read(|h, _| h.book.history.len()), 1);
    action(&mut win, Command::Open(Dialog::Remove(0)));
    action(&mut win, Command::Accept);
    win.read(|h, _| {
        assert!(h.book.history.is_empty());
        assert!(h.store.load().unwrap().0.history.is_empty());
        assert!(h.book.draft.contains("冷泡茶"));
    });
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn first_popup_frame_during_a_main_window_update_contains_the_actions() {
    let (mut app, mut win, dir) = rig("popup-first-frame");
    let main = win.handle();
    let state = win.read(|h, _| h.bubble_state.clone());
    let mut popup = app.open_window(|w, cx| Bubble::new(main, state, w, cx));
    popup.simulate_resize(size(px(354.), px(136.)));
    let scale = popup.update(|_, w, cx| {
        w.bounds_changed(cx);
        assert_eq!(w.viewport_size(), size(px(354.), px(136.)));
        w.scale_factor()
    });
    let handle = popup.handle();
    // SetWindowPos can synchronously ask GPUI to draw before Home::act returns.
    // Recreate that ordering, with no mouse, keyboard or later timer tick.
    let frames = win.update(|home, w, cx| {
        home.act(Command::Preview, w, cx);
        cx.update_window(handle.into(), |_, popup_window, app| {
            popup_window.refresh();
            popup_window.draw(app).clear(app);
            popup_window.painted_quads()
        })
        .unwrap()
    });
    let primary = gpui::Background::from(gpui::rgb(design::TEAL));
    let other = gpui::Background::from(gpui::rgb(design::PALE));
    // GPUI breaks a rounded button into multiple quads. Check the actual
    // painted area at each button's centre, not the number of primitives.
    for (x, color) in [(65., primary), (177., other), (289., other)] {
        let centre = gpui::point(
            gpui::ScaledPixels(x * scale),
            gpui::ScaledPixels(105. * scale),
        );
        assert!(
            frames
                .iter()
                .any(|q| q.background == color && q.bounds.contains(&centre)),
            "first frame missing an action at {centre:?}, got {} quads",
            frames.len()
        );
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn popup_resynchronizes_a_stale_viewport_on_show_and_height_change() {
    let (mut app, mut win, dir) = rig("popup-resize");
    let root = win.handle();
    let state = win.read(|h, _| h.bubble_state.clone());
    let mut popup = app.open_window(|w, cx| Bubble::new(root, state, w, cx));
    for (scale, width, height, cmd) in [
        (1.25, 340., 129., Command::Preview),
        (1.25, 340., 83., Command::Dismiss),
        (1.0, 338., 128., Command::Preview),
        (1.5, 340., 83., Command::Dismiss),
    ] {
        popup.simulate_scale_factor_change(scale);
        // TestApp reproduces the WM_SIZE re-entry: platform bounds are current,
        // while GPUI's cached viewport can still have the previous dimensions.
        popup.simulate_resize(size(px(width), px(height)));
        action(&mut win, cmd);
        popup.draw();
        popup.update(|_, w, _| {
            assert_eq!(w.bounds().size, size(px(width), px(height)));
            assert_eq!(w.viewport_size(), w.bounds().size);
            assert_eq!(w.scale_factor(), scale);
            let primary = gpui::Background::from(gpui::rgb(design::TEAL));
            assert_eq!(
                w.painted_quads().iter().any(|q| q.background == primary),
                cmd == Command::Preview
            );
        });
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn shared_mini_window_and_notices() {
    let (mut app, mut win, dir) = rig("bubble");
    let root = win.handle();
    let state = win.read(|h, _| h.bubble_state.clone());
    let mut bubble = app.open_window(|w, cx| Bubble::new(root, state, w, cx));
    bubble.simulate_resize(size(px(354.), px(90.)));
    action(&mut win, Command::Start);
    bubble.draw();
    for command in [
        Command::Brew,
        Command::Pour,
        Command::Leave,
        Command::Resume(false),
    ] {
        action(&mut win, command);
        bubble.draw();
    }
    bubble.simulate_resize(size(px(354.), px(136.)));
    action(&mut win, Command::Preview);
    bubble.draw();
    action(&mut win, Command::Useful);
    assert_eq!(win.read(|h, _| h.book.learning.feedback), 0);
    win.update(|home, _, cx| {
        let s = home.book.active.as_mut().unwrap();
        s.add_note("交材料", true);
        s.phase_since = s.cursor - 305;
        home.update_bubble(now(), cx);
        cx.notify();
    });
    win.draw();
    bubble.draw();
    action(&mut win, Command::Resume(false));
    win.update(|home, _, cx| {
        home.goal_prompt = true;
        home.update_bubble(now(), cx);
        cx.notify();
    });
    bubble.draw();
    win.update(|home, _, cx| {
        home.goal_prompt = false;
        home.book.active.as_mut().unwrap().phase = Phase::Idle;
        home.update_bubble(now(), cx);
        cx.notify();
    });
    win.draw();
    bubble.draw();
    win.update(|home, _, cx| {
        let s = home.book.active.as_mut().unwrap();
        s.phase = Phase::Brew { seconds: 30 };
        s.phase_since = s.cursor - 40;
        home.update_bubble(now(), cx);
        cx.notify();
    });
    win.draw();
    bubble.draw();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn small_and_large_layout_long_unicode() {
    let (_app, mut win, dir) = rig("long");
    win.update(|home, w, cx| home.draft(&"长标题 👩‍💻 茶 🍃 ".repeat(15), w, cx));
    for (width, height, scale) in [(735., 535., 1.0), (1000., 690., 1.25), (1500., 860., 1.75)] {
        win.simulate_resize(size(px(width), px(height)));
        win.simulate_scale_factor_change(scale);
        win.draw();
        for tab in 0..3 {
            action(&mut win, Command::Page(Page::Settings(tab)));
        }
        action(&mut win, Command::Page(Page::Home));
    }
    action(&mut win, Command::Start);
    action(&mut win, Command::Open(Dialog::Idea));
    update_field(&mut win, &"abcdefg".repeat(30));
    action(&mut win, Command::Accept);
    action(&mut win, Command::Open(Dialog::Finish));
    action(&mut win, Command::Accept);
    win.simulate_resize(size(px(735.), px(535.)));
    win.draw();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn nudge_is_advisory_and_keeps_window_information_out_of_the_book() {
    let (mut app, mut win, dir) = rig("advisory");
    let root = win.handle();
    let state = win.read(|h, _| h.bubble_state.clone());
    let mut popup = app.open_window(|w, cx| Bubble::new(root, state, w, cx));
    popup.simulate_resize(size(px(354.), px(136.)));
    win.update(|h, w, cx| h.draft("写一个测试", w, cx));
    action(&mut win, Command::Start);
    let alert = |home: &mut Home| {
        let end = now();
        let s = home.book.active.as_mut().unwrap();
        s.started = end - 80;
        s.cursor = s.started;
        s.phase_since = s.cursor;
        s.spans.clear();
        home.coach = Coach::default();
        let fg = attention::Foreground {
            target: Default::default(),
            title: "坐着火车旅行 - 哔哩哔哩".into(),
            app: "synthetic.exe".into(),
        };
        for t in s.started + 1..=end {
            s.tick(t, 0, 0);
            home.coach.observe(t, &s.title, &fg, &home.book.learning, 1);
        }
        assert!(home.coach.pending.is_some());
        assert_eq!(s.work(), 80);
        assert_eq!(s.spent(Kind::Drift), 0);
    };
    win.update(|h, _, cx| {
        alert(h);
        h.update_bubble(now(), cx);
        cx.notify();
    });
    win.draw();
    popup.draw();
    action(&mut win, Command::Snooze);
    assert_eq!(win.read(|h, _| h.book.learning.feedback), 0);
    win.update(|h, _, cx| {
        alert(h);
        h.update_bubble(now(), cx);
        cx.notify();
    });
    win.draw();
    action(&mut win, Command::Drift);
    win.read(|h, _| {
        let s = h.book.active.as_ref().unwrap();
        assert_eq!(s.returns, 1);
        assert!(s.spent(Kind::Drift) > 25);
        assert_eq!(s.work() + s.spent(Kind::Drift), s.cursor - s.started);
        assert_eq!(h.book.learning.feedback, 1);
        let json = fs::read_to_string(dir.join("journal.json")).unwrap();
        assert!(!json.contains("火车旅行") && !json.contains("synthetic.exe"));
    });
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hotkey_goes_to_activity_without_destroying_input() {
    let (_app, mut window, dir) = rig("activity-key");
    let example = "回到桌面，写完今天的小结";
    window.update(|h, w, cx| h.draft(example, w, cx));
    window.draw();
    window.simulate_keystroke("ctrl-a");
    window.simulate_keystroke("ctrl-shift-k");
    window.draw();
    window.read(|h, cx| {
        assert_eq!(h.page, Page::Stats);
        assert_eq!(h.intent.read(cx).input(), example);
    });
    action(&mut window, Command::Back);
    assert_eq!(window.read(|h, cx| h.intent.read(cx).input()), example);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn calendar_drills_into_leap_day_and_keeps_scope() {
    use crate::activity::{Nav, Panel, Period, Report, Scope, StatsAction as A, stats};
    let (_app, mut win, dir) = rig("calendar");
    let day = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    win.update(|h, _, cx| {
        h.book.inputs.entry(day).or_default().total.n.keys = 380;
        h.stats = Nav {
            panel: Panel::Calendar,
            anchor: Some(day),
            ..Default::default()
        };
        h.page = Page::Stats;
        let report = Report::build(&h.book, &h.stats);
        assert_eq!(report.columns.len(), 366);
        assert_eq!(report.columns[59].day, Some(day));
        assert_eq!(report.columns[59].all.keys, 380);
        assert_eq!(report.days, 1);
        cx.notify();
    });
    win.draw();
    action(&mut win, stats(A::Scope(Scope::Focus)));
    action(&mut win, stats(A::Drill(day)));
    win.read(|h, _| {
        assert_eq!(h.stats.scope, Scope::Focus);
        assert_eq!(h.stats.panel, Panel::Trend);
        assert_eq!(h.stats.period, Period::Day);
        assert_eq!(h.stats.anchor, Some(day));
        assert_eq!(Report::build(&h.book, &h.stats).summary.n.keys, 0);
    });
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn foreground_tray_and_focus_collect_exactly_once_then_pause_and_clear() {
    use crate::activity::{Confirm, Panel, Scope, StatsAction as A, stats};
    let (_app, mut win, dir) = rig("stats-tray");
    let today = date(now());
    action(&mut win, Command::Tray);
    let tick = |win: &mut TestAppWindow<Home>, n| {
        counter::fixture_batch(now(), n);
        win.update(|h, w, cx| {
            h.last_tick = now() - 2;
            h.saved_at = now() - 16;
            h.poll(w, cx);
        });
        counter::clear_fixture();
    };
    tick(&mut win, 10);
    tick(&mut win, 20);
    win.read(|h, _| {
        assert_eq!(h.book.input_day(today).keys, 30);
        assert_eq!(h.store.load().unwrap().0.input_day(today).keys, 30);
        assert!(h.store.dir.join("live.json").is_file());
        assert!(!h.meter.dirty);
    });
    counter::fixture_batch(now(), 1);
    action(&mut win, Command::Start);
    counter::clear_fixture();
    tick(&mut win, 100);
    action(&mut win, Command::Tray);
    tick(&mut win, 7);
    counter::fixture_batch(now(), 4);
    action(&mut win, Command::Brew);
    counter::clear_fixture();
    tick(&mut win, 12);
    action(&mut win, Command::Pour);
    action(&mut win, stats(A::Toggle));
    tick(&mut win, 99);
    action(&mut win, stats(A::Toggle));
    tick(&mut win, 3);
    win.read(|h, _| {
        assert_eq!(h.book.input_focus(today).keys, 114);
        assert_eq!(h.book.input_day(today).keys, 157);
        assert_eq!(h.store.load().unwrap().0.input_focus(today).keys, 114);
    });
    action(&mut win, stats(A::Open(Scope::Live)));
    action(&mut win, stats(A::View(Panel::Keys)));
    action(&mut win, stats(A::Map));
    action(&mut win, stats(A::Metric(metrics::Metric::Wheel)));
    assert_eq!(win.read(|h, _| h.stats.panel), Panel::Trend);
    action(&mut win, stats(A::View(Panel::Apps)));
    action(&mut win, stats(A::Apps));
    action(&mut win, stats(A::View(Panel::Options)));
    action(&mut win, stats(A::Ask(Confirm::Erase)));
    action(&mut win, stats(A::Cancel));
    assert_eq!(win.read(|h, _| h.book.input_day(today).keys), 157);
    action(&mut win, stats(A::Ask(Confirm::Erase)));
    action(&mut win, stats(A::Approve));
    win.read(|h, _| {
        let restored = h.store.load().unwrap().0;
        assert!(restored.inputs.is_empty());
        assert!(restored.active.is_some());
        assert!(!h.store.dir.join("live.json").exists());
        assert!(restored.input_focus(today).empty());
        assert!(restored.prefs.input.keymap && restored.prefs.input.apps);
    });
    fs::remove_dir_all(dir).unwrap();
}
