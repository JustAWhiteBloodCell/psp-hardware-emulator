//! The parts that all pages use.

use crate::app::Launcher;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Rgba, SharedString, Stateful, Window,
    div, prelude::*, px, rgb,
};

pub fn background() -> Rgba {
    rgb(0x0016_181d)
}

pub fn panel() -> Rgba {
    rgb(0x001f_2229)
}

pub fn line() -> Rgba {
    rgb(0x0034_3945)
}

pub fn text() -> Rgba {
    rgb(0x00e8_eaf0)
}

pub fn quiet_text() -> Rgba {
    rgb(0x009a_a2b1)
}

pub fn accent() -> Rgba {
    rgb(0x003d_7eff)
}

pub fn danger() -> Rgba {
    rgb(0x00d6_4550)
}

pub fn good() -> Rgba {
    rgb(0x0045_c07a)
}

/// The most important action of a page has the accent color.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    First,
    Second,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    weight: Weight,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let color = match weight {
        Weight::First => accent(),
        Weight::Second => line(),
        Weight::Danger => danger(),
    };
    let label = label.into();
    let name = label.clone();
    div()
        .id(id)
        // A test finds the button with its text.
        .debug_selector(move || name.into())
        .px_4()
        .py_1p5()
        .rounded_md()
        .bg(color)
        .text_color(text())
        .hover(|style| style.opacity(0.85))
        .active(|style| style.opacity(0.7))
        .cursor_pointer()
        .flex_none()
        .child(label)
        .on_click(click)
}

/// The title of a page, with its most important button at the right.
pub fn header(text: impl Into<SharedString>, action: Option<Stateful<Div>>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_xl().child(text.into()))
        .children(action)
}

/// One item of a list, with its name, a second line and the buttons.
pub fn row(
    name: impl Into<SharedString>,
    detail: impl IntoElement,
    actions: Vec<AnyElement>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(line())
        .bg(panel())
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(div().truncate().child(name.into()))
                .child(div().text_sm().text_color(quiet_text()).child(detail)),
        )
        .children(actions)
}

/// A text in the place of an empty list. It tells the next step.
pub fn empty(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .p_8()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(line())
        .text_color(quiet_text())
        .child(text.into())
}

/// The same steps are in tools/start.py. Without them, the blue page looks like an error.
/// 6.61 with ARK-4 has no blue page.
pub fn first_start(has_ark: bool) -> Div {
    let blue =
        "A blue page tells that the settings are corrupted. This is correct. Press the key C.";
    let steps = [
        "Select your settings. The right arrow key goes to the next page.",
        "On the last page, press the key X.",
        "When you see the menu, click \"End\" above the picture.",
    ];
    let steps = (!has_ark).then_some(blue).into_iter().chain(steps);
    div()
        .debug_selector(move || if has_ark { "first start" } else { "blue page" }.to_owned())
        .flex()
        .flex_col()
        .gap_1()
        .child("At the first start, do these steps in the window of the console:")
        .children(
            (1..)
                .zip(steps)
                .map(|(number, step)| format!("{number}. {step}")),
        )
}

/// Does `act` after a click, and draws the page again.
pub fn act(
    cx: &Context<'_, Launcher>,
    act: impl Fn(&mut Launcher, &mut Context<'_, Launcher>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |launcher, _, _, cx| {
        act(launcher, cx);
        cx.notify();
    })
}

pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(line())
        .bg(panel())
}

pub fn in_line() -> Div {
    div().flex().items_center().gap_2()
}

#[expect(clippy::cast_precision_loss, reason = "the text has only one decimal")]
pub fn size_text(bytes: u64) -> String {
    let units = [("GB", 1 << 30), ("MB", 1 << 20), ("KB", 1 << 10)];
    let unit = units.into_iter().find(|&(_, size)| bytes >= size);
    unit.map_or_else(
        || format!("{bytes} bytes"),
        |(name, size)| {
            let text = format!("{:.1}", bytes as f64 / size as f64);
            format!("{} {name}", text.trim_end_matches(".0"))
        },
    )
}
