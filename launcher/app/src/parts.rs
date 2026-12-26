//! The parts that all pages use.

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Rgba, SharedString, Stateful, Window, div,
    prelude::*, px, rgb,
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
    div()
        .id(id)
        .px_4()
        .py_1p5()
        .rounded_md()
        .bg(color)
        .hover(|style| style.opacity(0.85))
        .active(|style| style.opacity(0.7))
        .cursor_pointer()
        .child(label.into())
        .on_click(click)
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().text_xl().child(text.into())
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
        .p_8()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(line())
        .text_color(quiet_text())
        .child(text.into())
}
