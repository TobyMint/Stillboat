//! An opt-in event-loop regression test. The normal Win32 popup code positions
//! these surfaces outside the desktop. Only the app's own D3D scene is read back.
//! There is no screen capture, activation, mouse movement or synthetic input.
use super::*;
use gpui::{AsyncApp, WindowHandle};
use std::cell::RefCell;

pub(crate) async fn check_frame(
    cx: &mut AsyncApp,
    popup: WindowHandle<Bubble>,
    label: &str,
    expect_actions: bool,
) -> anyhow::Result<()> {
    // Let Windows dispatch its own messages. Do not draw, resize, refresh or
    // invalidate manually here; that would hide the no-input failure.
    cx.background_executor()
        .timer(Duration::from_millis(250))
        .await;
    cx.update_window(popup.into(), |_, window, _| {
        check_scene(window, label, expect_actions)
    })?
}

fn check_scene(w: &Window, label: &str, expect_actions: bool) -> anyhow::Result<()> {
    let native = Handle::from(w);
    anyhow::ensure!(
        native.visible() && !native.foreground(),
        "{label}: unexpected activation or visibility"
    );
    let viewport = w.viewport_size();
    let bounds = w.bounds().size;
    let rgba = w.render_to_image()?;
    let (width, height) = rgba.dimensions();
    let (mut top_ink, mut bottom_ink) = (0, 0);
    for (_, y, pixel) in rgba.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        if a > 180 && r < 130 && g < 165 && b < 160 {
            if y < height / 2 {
                top_ink += 1;
            } else {
                bottom_ink += 1;
            }
        }
    }
    eprintln!(
        "{label}: {width}x{height}, scale {}, viewport {viewport:?}, native {bounds:?}, ink {top_ink}/{bottom_ink}",
        w.scale_factor()
    );
    if let Some(dir) = std::env::var_os("STILLBOAT_TEST_FRAMES") {
        rgba.save(std::path::Path::new(&dir).join(format!("{label}.png")))?;
    }
    anyhow::ensure!(
        viewport == bounds,
        "{label}: stale viewport {viewport:?} after resize to {bounds:?}"
    );
    anyhow::ensure!(
        top_ink > 50 && bottom_ink > 50,
        "{label}: empty popup or clipped content"
    );
    let primary = gpui::Background::from(gpui::rgb(design::TEAL));
    let has_actions = w.painted_quads().iter().any(|q| q.background == primary);
    anyhow::ensure!(has_actions == expect_actions, "{label}: incorrect actions");
    Ok(())
}

async fn scenario(cx: &mut AsyncApp) -> anyhow::Result<()> {
    let mut book = Book::default();
    book.prefs.hotkey = false;
    book.prefs.watch = false;
    book.prefs.idle_after = 0;
    let dir = std::env::temp_dir().join(format!("stillboat-d3d-test-{}", std::process::id()));
    std::fs::create_dir(&dir)?;
    let store = Store { dir: dir.clone() };
    let mut opts = cx.update(|app| popup_options(app));
    opts.titlebar = None;
    let main = cx
        .open_window(opts, move |w, app| {
            app.new(|cx| Home::new(book, store, None, w, cx))
        })
        .await?;
    let state = cx.update(|app| main.read(app).map(|h| h.bubble_state.clone()))?;
    let popup = cx
        .open_window(cx.update(|app| popup_options(app)), move |w, app| {
            app.new(|cx| Bubble::new(main, state, w, cx))
        })
        .await?;
    let handle = popup.update(cx, |_, w, _| Handle::from(w))?;
    cx.background_executor()
        .timer(Duration::from_millis(160))
        .await;
    main.update(cx, |home, w, cx| {
        home.bubble = handle;
        home.act(Command::Preview, w, cx);
    })?;
    check_frame(cx, popup, "first-alert", true).await?;
    main.update(cx, |h, w, cx| h.act(Command::Dismiss, w, cx))?;
    anyhow::ensure!(!handle.visible(), "dismiss failed");
    cx.background_executor()
        .timer(Duration::from_millis(90))
        .await;
    main.update(cx, |h, w, cx| h.act(Command::Preview, w, cx))?;
    check_frame(cx, popup, "repeat-alert", true).await?;
    main.update(cx, |h, _, cx| {
        h.preview = false;
        h.popup_until = 0;
        h.book.draft = "把手头的一件事做完".into();
        h.book.start(now());
        h.compact = true;
        h.update_bubble(now(), cx);
    })?;
    check_frame(cx, popup, "compact", false).await?;
    main.update(cx, |h, _, cx| {
        let s = h.book.active.as_mut().unwrap();
        s.phase = Phase::Brew { seconds: 60 };
        s.phase_since = s.cursor - 61;
        h.update_bubble(now(), cx);
    })?;
    check_frame(cx, popup, "tea-ready", true).await?;
    handle.hide();
    crate::dashboard_frames::exercise(cx, main, popup).await?;
    std::fs::remove_dir(dir)?;
    Ok(())
}

#[test]
#[ignore = "requires an interactive Windows session with Direct3D 11"]
fn first_popup_renders_without_input() -> anyhow::Result<()> {
    let outcome = Rc::new(RefCell::new(None));
    let result = outcome.clone();
    let platform = WindowsPlatform::new(false)?;
    Application::with_platform(Rc::new(platform))
        .with_assets(design::Assets)
        .run(move |app| {
            app.spawn(async move |cx| {
                let r = scenario(cx).await;
                *outcome.borrow_mut() = Some(r);
                cx.update(|app| app.quit());
            })
            .detach();
        });
    result
        .take()
        .expect("native event loop exited before rendering")
}
