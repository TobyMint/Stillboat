use crate::{Command, Home};
use gpui::{Context, prelude::*, *};
use std::borrow::Cow;

pub const PAPER: u32 = 0xfcfaf5;
pub const INK: u32 = 0x203a34;
pub const TEAL: u32 = 0x215e50;
pub const DARK: u32 = 0x194d42;
pub const TEXT: u32 = 0x344940;
pub const MUTED: u32 = 0x64726a;
pub const FAINT: u32 = 0x7e887e;
pub const LINE: u32 = 0xe3e3d9;
pub const PALE: u32 = 0xf1f1e9;
pub const MIST: u32 = 0xe8f0e8;
pub const LEAF: u32 = 0x52846a;
pub const RUST: u32 = 0xb55635;
pub const OCHRE: u32 = 0x9f6237;
pub const SANS: &str = "Noto Sans SC";
pub const SERIF: &str = "Noto Serif SC";
pub const LATIN: &str = "Segoe UI";

pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let bytes: &'static [u8] = match path {
            "river.png" => include_bytes!("../assets/river.png"),
            "mark.svg" => include_bytes!("../assets/mark.svg"),
            "green.svg" => include_bytes!("../assets/green.svg"),
            "black.svg" => include_bytes!("../assets/black.svg"),
            "water.svg" => include_bytes!("../assets/water.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(bytes)))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

pub fn icon(name: &str, sz: f32, color: u32) -> Svg {
    let path = match name {
        "mouse" => "M5 10a7 7 0 0 1 14 0v4a7 7 0 0 1-14 0Z M12 6v4",
        "cycle" => "M4 12a8 8 0 0 1 14-5l2 2M20 4v5h-5 M20 12a8 8 0 0 1-14 5l-2-2M4 20v-5h5",
        "route" => "M3 3l17 7-7 3-3 7Z M13 13l7 7",
        "wheel" => "M7 6l5-4 5 4M7 18l5 4 5-4M12 6v12M3 10v4M21 10v4",
        "bars" => "M4 20V12h3v8ZM11 20V4h3v16ZM18 20V8h3v12Z",
        "calendar" => {
            "M5 5h14q2 0 2 2v11q0 2-2 2H5q-2 0-2-2V7q0-2 2-2M8 3v4M16 3v4M3 10h18M8 14h2m3 0h2M8 17h2"
        }
        "plot" => "M3 19h18M3 4v15M6 14l5-6 4 4 6-8",
        "copy" => "M8 8h12v13H8z M5 16H3V3h12v2",
        "export" => "M12 3v12M7 10l5 5 5-5 M4 15v5h16v-5",
        "import" => "M12 16V3 M7 8l5-5 5 5M4 15v5h16v-5",
        "apps" => "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
        "settings" => {
            "M10 2.8h4l.65 2.4 1.9 1.1 2.42-.64 2 3.47-1.73 1.8v2.14l1.73 1.8-2 3.47-2.42-.64-1.9 1.1-.65 2.4h-4l-.65-2.4-1.9-1.1-2.42.64-2-3.47 1.73-1.8v-2.14l-1.73-1.8 2-3.47 2.42.64 1.9-1.1Z M15.4 12a3.4 3.4 0 1 1-6.8 0a3.4 3.4 0 1 1 6.8 0Z"
        }
        "history" => "M3 5v5h5 M3.7 9.3A9 9 0 1 1 3.5 15 M12 7v5l3.4 2",
        "mini" => "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2 M12 11h6v5h-6z",
        "maximize" => "M5 5h14v14H5z",
        "restore" => "M5 8h11v11H5z M8 5h11v11",
        "min" => "M5 12h14",
        "close" => "M5 5l14 14 M19 5 5 19",
        "right" => "M4 12h16 M14 6l6 6-6 6",
        "down" => "M6 9l6 6 6-6",
        "next" => "M9 5l7 7-7 7",
        "prev" => "M15 5l-7 7 7 7",
        "back" => "M20 12H4 M10 6l-6 6 6 6",
        "leaf" => "M19 3C16 7 6 2 4 12c-1.6 8 8 10 13 4Q21 12 19 3Z M3 21q5-7 11-10",
        "check" => "M4.5 12.3l4.7 4.5L19.5 6.7",
        "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z M12 6v6l3.6 2.4",
        "cup" => {
            "M3 10h14v3q0 7-7 7t-7-7Z M17 11h2q4 0 2.3 3.3T17 16 M7 3Q5.5 4 7 6 M11 2q-1.5 2 0 4 M15 3q-1.5 1 0 3"
        }
        "pause" => "M8 5v14 M16 5v14",
        "play" => "M7 4.8v14.4L19 12Z",
        "flag" => "M5 21V4q3-2 7 0t7 0v10q-3 2-7 0t-7 0",
        "eye" => "M2 12C7 3 17 3 22 12C17 21 7 21 2 12Z M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
        "eyeoff" => "M3 3l18 18M8 6.6Q17 3 22 12q-1 2-3 3.7 M5 8.5 2 12Q8 21 16 17",
        "edit" => "M18 3l3 3L9 18l-5 1 1-5Z M14 7l3 3 M12 20h9",
        "enter" => "M20 5v8H4m5-5-5 5 5 5",
        "note" => "M13 4H6Q4 4 4 6v12q0 2 2 2h12q2 0 2-2v-7 M9 15l1-4 9-9 3 3-9 9Z",
        "info" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0 M12 11v5 M12 7.5v.4",
        "compass" => "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0 M16 8l-2 6-6 2 2-6Z",
        "plus" => "M5 12h14 M12 5v14",
        "infinity" => "M12 12C2 -4 -1 23 8 16 Q10 15 12 12 C22 -4 25 23 16 16 Q14 15 12 12",
        "sun" => {
            "M8 12a4 4 0 1 0 8 0 4 4 0 0 0-8 0M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.2 2.2M17 17l2.2 2.2M4.9 19.1 7.1 17M17 7l2.2-2.2"
        }
        "trash" => "M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
        "folder" => "M3 5h7l2 3h9v11H3Z",
        "bell" => "M4 17h16l-2-4V9a6 6 0 0 0-12 0v4Z M10 20q2 2 4 0",
        "extend" => "M6 18 18 6M10 6h8v8M6 10v8h8",
        "keyboard" => {
            "M3 5h18v14H3Z M6 9h.4M10 9h.4M14 9h.4M18 9h.4M6 12h.4M10 12h.4M14 12h.4M18 12h.4M9 15.5h6"
        }
        "hide" => "M5 8l7 7 7-7",
        _ => "M5 12h.5M12 12h.5M18.5 12h.5",
    };
    let stroke = if matches!(name, "check" | "pause") {
        "2.2"
    } else {
        "1.6"
    };
    let body = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="black" fill="none" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg()
        .data(body.as_bytes())
        .size(px(sz))
        .flex_shrink_0()
        .text_color(rgb(color))
}

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn center() -> Div {
    row().justify_center()
}
pub fn txt(label: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .line_height(px((size * 1.55).round()))
        .child(label.into())
}
pub fn bold(label: impl Into<SharedString>, size: f32, color: u32) -> Div {
    txt(label, size, color).font_weight(FontWeight::SEMIBOLD)
}
pub fn heading(label: impl Into<SharedString>, size: f32) -> Div {
    txt(label, size, INK)
        .font_family(SERIF)
        .font_weight(FontWeight::BOLD)
}
pub fn line() -> Div {
    div().w_full().h(px(1.)).flex_shrink_0().bg(rgb(LINE))
}
pub fn dot(color: u32, sz: f32) -> Div {
    div()
        .size(px(sz))
        .rounded_full()
        .flex_shrink_0()
        .bg(rgb(color))
}
pub fn stepper(on: bool) -> Div {
    row()
        .rounded_full()
        .flex_shrink_0()
        .w(px(34.))
        .h(px(20.))
        .px(px(3.))
        .bg(rgb(if on { TEAL } else { 0xc3c9bf }))
        .when(on, |e| e.justify_end())
        .child(dot(0xffffff, 14.))
}
pub fn badge(label: impl Into<SharedString>, color: u32, bg: u32) -> Div {
    txt(label, 12., color)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .px(px(9.))
        .py(px(3.))
        .bg(rgb(bg))
        .rounded(px(6.))
}
pub fn label(ic: &str, name: &'static str) -> Div {
    row()
        .gap(px(7.))
        .child(icon(ic, 16., MUTED))
        .child(bold(name, 14., TEXT))
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        txt(self.0.clone(), 12., PAPER)
            .font_family(SANS)
            .bg(rgb(INK))
            .rounded(px(6.))
            .px(px(10.))
            .py(px(5.))
            .shadow_md()
    }
}
pub fn tooltip(
    label: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = label.into();
    move |_, cx| cx.new(|_| Tip(label.clone())).into()
}

#[derive(Clone)]
pub enum Bus {
    Local(WeakEntity<Home>),
    Popup(WindowHandle<Home>),
}
pub type Btn = Stateful<Div>;
impl Bus {
    pub fn button(&self, label: impl Into<SharedString>, cmd: Command) -> Btn {
        let label: SharedString = label.into();
        let id = SharedString::from(format!("{cmd:?}-{label}"));
        let route = self.clone();
        row()
            .id(id)
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(label)
            .focus_visible(|s| s.bg(rgb(0xdbe9dc)).shadow_sm())
            .cursor_pointer()
            .justify_center()
            .gap(px(7.))
            .rounded(px(9.))
            .active(|s| s.opacity(0.77))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                match &route {
                    Self::Local(h) => {
                        let _ = h.update(cx, |v, cx| v.act(cmd, window, cx));
                    }
                    Self::Popup(h) => {
                        let _ = h.update(cx, |v, w, cx| v.act(cmd, w, cx));
                    }
                }
            })
    }
    pub fn solid(&self, label: &str, cmd: Command, ic: &str) -> Btn {
        self.button(label.to_owned(), cmd)
            .h(px(48.))
            .px(px(18.))
            .bg(rgb(TEAL))
            .hover(|s| s.bg(rgb(DARK)))
            .focus_visible(|s| s.bg(rgb(DARK)))
            .child(bold(label.to_owned(), 15., PAPER).whitespace_nowrap())
            .when(!ic.is_empty(), |e| e.child(icon(ic, 18., PAPER)))
    }
    pub fn light(&self, label: &str, cmd: Command, ic: &str) -> Btn {
        self.button(label.to_owned(), cmd)
            .h(px(46.))
            .px(px(15.))
            .bg(rgb(PAPER))
            .border_1()
            .border_color(rgb(0xd9ded3))
            .hover(|s| s.bg(rgb(MIST)).border_color(rgb(0xb8ccbe)))
            .when(!ic.is_empty(), |e| e.child(icon(ic, 16., TEAL)))
            .child(txt(label.to_owned(), 14., TEXT).whitespace_nowrap())
    }
    pub fn link(&self, label: &str, cmd: Command, ic: &str) -> Btn {
        self.button(label.to_owned(), cmd)
            .px(px(7.))
            .h(px(30.))
            .gap(px(5.))
            .hover(|s| s.bg(rgb(MIST)))
            .when(!ic.is_empty(), |e| e.child(icon(ic, 16., TEAL)))
            .child(txt(label.to_owned(), 13., TEAL).whitespace_nowrap())
    }
    pub fn glyph(&self, label: &str, cmd: Command, ic: &str) -> Btn {
        self.button(label.to_owned(), cmd)
            .size(px(32.))
            .hover(|s| s.bg(rgb(if ic == "close" { 0xf6dcd0 } else { PALE })))
            .tooltip(tooltip(label.to_owned()))
            .child(icon(ic, 18., TEXT))
    }
    pub fn option(&self, label: &str, cmd: Command, selected: bool) -> Btn {
        self.button(label.to_owned(), cmd)
            .h(px(36.))
            .flex_1()
            .min_w(px(0.))
            .rounded(px(8.))
            .when(selected, |s| {
                s.bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(0xd7dfd4))
                    .shadow_sm()
            })
            .when(!selected, |s| s.hover(|h| h.bg(rgb(0xe5e9e0))))
            .child(
                txt(label.to_owned(), 13., if selected { TEAL } else { MUTED })
                    .whitespace_nowrap()
                    .when(selected, |s| s.font_weight(FontWeight::SEMIBOLD)),
            )
    }
}
pub fn strip() -> Div {
    row()
        .w_full()
        .rounded(px(11.))
        .p(px(3.))
        .bg(rgb(PALE))
        .gap(px(2.))
}
pub fn canvas_text() -> Div {
    col()
        .font_family(SANS)
        .text_size(px(14.))
        .line_height(px(22.))
        .text_color(rgb(TEXT))
        .size_full()
        .bg(rgb(PAPER))
}
