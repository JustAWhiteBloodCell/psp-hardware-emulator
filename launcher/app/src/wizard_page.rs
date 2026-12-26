//! The pages of the setup: the file, the steps, a question, an error and the end.

use crate::{
    app::Launcher,
    parts::{self, Weight, button},
    wizard::{WizardStep, Work},
};
use gpui::{
    ClickEvent, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*,
    px, relative,
};
use launcher_core::setup::{Failure, Question, Status, Step};

pub fn render(launcher: &Launcher, cx: &Context<'_, Launcher>) -> Div {
    let page = div().flex().flex_col().gap_4();
    let Some(wizard) = &launcher.wizard else {
        return page;
    };
    let title = match &wizard.console {
        Some(name) => format!("Setup of \"{name}\""),
        None => "New console".to_owned(),
    };
    let page = page.child(parts::header(title, None));
    match &wizard.step {
        WizardStep::SelectFile(problem) => page.child(select_file(problem.clone(), cx)),
        WizardStep::ReadsFile => page.child(parts::empty("The app examines the file.")),
        WizardStep::Works(work) => work_page(page, work, cx),
    }
}

fn act(
    cx: &Context<'_, Launcher>,
    act: impl Fn(&mut Launcher, &mut Context<'_, Launcher>) + 'static,
) -> impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |launcher, _, _, cx| {
        act(launcher, cx);
        cx.notify();
    })
}

fn select_file(problem: Option<SharedString>, cx: &Context<'_, Launcher>) -> Div {
    let select = act(cx, |_, cx| Launcher::select_file(cx, "Select EBOOT.PBP"));
    let cancel = act(cx, |launcher, _| launcher.close_wizard());
    parts::empty("Select the update file of a PSP. Its usual name is EBOOT.PBP.")
        .child("The app does all other steps. You can also drop the file on this window.")
        .children(problem.map(|text| div().text_color(parts::danger()).child(text)))
        .child(
            line()
                .child(button("cancel", "Cancel", Weight::Second, cancel))
                .child(button("select", "Select the file", Weight::First, select)),
        )
}

fn work_page(page: Div, work: &Work, cx: &Context<'_, Launcher>) -> Div {
    let page = page.child(steps(work.setup.steps()));
    if work.setup.console().is_some() {
        return page.child(ready(cx));
    }
    if let Some(question) = work.setup.question() {
        return page.child(ask(question, cx));
    }
    if work.is_stopped() {
        return page.child(problem(work, cx));
    }
    let stop = act(cx, |launcher, _| launcher.stop_setup());
    page.child(div().text_color(parts::quiet_text()).child(
        "The first setup builds the emulator, which takes some minutes. You can use the other pages.",
    ))
    .child(line().child(button("stop", "Stop", Weight::Second, stop)))
}

fn steps(steps: &[(Step, Status)]) -> Div {
    let rows = steps.iter().map(|(step, status)| {
        let (sign, color) = match status {
            Status::Waits => ("○", parts::quiet_text()),
            Status::Works(_) => ("●", parts::accent()),
            Status::Complete => ("✓", parts::good()),
            Status::Failed => ("✕", parts::danger()),
        };
        let bar = match status {
            Status::Works(Some((done, all))) if *all > 0 => Some(bar(*done, *all)),
            Status::Works(_) | Status::Waits | Status::Complete | Status::Failed => None,
        };
        let is_quiet = *status == Status::Waits;
        line()
            .child(div().w(px(20.0)).flex_none().text_color(color).child(sign))
            .child(
                div()
                    .when(is_quiet, |text| text.text_color(parts::quiet_text()))
                    .child(step.text.clone()),
            )
            .children(bar)
    });
    card().children(rows)
}

fn bar(done: u64, all: u64) -> Div {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the bar has only some hundred pixels"
    )]
    let part = done.min(all) as f32 / all as f32;
    div()
        .flex_1()
        .h(px(6.0))
        .rounded_full()
        .bg(parts::line())
        .child(
            div()
                .h_full()
                .w(relative(part))
                .rounded_full()
                .bg(parts::accent()),
        )
}

fn ask(question: &Question, cx: &Context<'_, Launcher>) -> Div {
    card()
        .border_color(parts::accent())
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child("Can the app use the internet?"),
        )
        .child(question.text.clone())
        .child(
            div()
                .text_color(parts::quiet_text())
                .child(question.address.clone()),
        )
        .child(
            line()
                .child(button(
                    "no",
                    "No",
                    Weight::Second,
                    act(cx, |launcher, cx| launcher.answer(false, cx)),
                ))
                .child(button(
                    "yes",
                    "Yes",
                    Weight::First,
                    act(cx, |launcher, cx| launcher.answer(true, cx)),
                )),
        )
}

fn problem(work: &Work, cx: &Context<'_, Launcher>) -> Div {
    let failure = work.setup.failure();
    let text = failure.map(|failure| failure.text.clone().into());
    let details = work
        .details
        .clone()
        .map(|text| details(text, work.shows_details, cx));
    card()
        .border_color(parts::danger())
        .children(text.or_else(|| work.end.clone()))
        .children(failure.and_then(|failure| commands(failure, cx)))
        .children(details)
        .child(
            line()
                .child(button(
                    "back",
                    "Close",
                    Weight::Second,
                    act(cx, |launcher, _| launcher.close_wizard()),
                ))
                .child(button(
                    "again",
                    "Try again",
                    Weight::First,
                    act(cx, Launcher::run_setup),
                )),
        )
}

/// The app never installs a program itself.
fn commands(failure: &Failure, cx: &Context<'_, Launcher>) -> Option<Div> {
    if failure.commands.is_empty() {
        return None;
    }
    let text = failure.commands.join("\n");
    let copied = text.clone();
    let copy = act(cx, move |_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
    });
    Some(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child("Open a terminal, and start these commands. Then select \"Try again\".")
            .child(code(text.into()))
            .child(line().child(button("copy", "Copy the commands", Weight::Second, copy))),
    )
}

fn details(text: SharedString, is_open: bool, cx: &Context<'_, Launcher>) -> Div {
    let toggle = act(cx, |launcher, _| {
        if let Some(WizardStep::Works(work)) =
            launcher.wizard.as_mut().map(|wizard| &mut wizard.step)
        {
            work.shows_details = !work.shows_details;
        }
    });
    let label = if is_open {
        "Hide details"
    } else {
        "Show details"
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(line().child(button("details", label, Weight::Second, toggle)))
        .when(is_open, |part| part.child(code(text)))
}

fn ready(cx: &Context<'_, Launcher>) -> Div {
    let start = act(cx, |launcher, _| {
        let name = launcher
            .wizard
            .as_ref()
            .and_then(|wizard| wizard.console.clone());
        launcher.close_wizard();
        if let Some(name) = name {
            launcher.start_console(&name, None);
        }
    });
    card()
        .border_color(parts::good())
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child("The console is ready."),
        )
        .child(parts::first_start())
        .child(
            line()
                .child(button(
                    "close",
                    "Close",
                    Weight::Second,
                    act(cx, |launcher, _| launcher.close_wizard()),
                ))
                .child(button("start", "Start", Weight::First, start)),
        )
}

fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(parts::line())
        .bg(parts::panel())
}

fn line() -> Div {
    div().flex().items_center().gap_2()
}

fn code(text: SharedString) -> Stateful<Div> {
    div()
        .id("code")
        .p_3()
        .rounded_md()
        .bg(parts::background())
        .font_family("monospace")
        .text_sm()
        .overflow_x_scroll()
        .child(text)
}
