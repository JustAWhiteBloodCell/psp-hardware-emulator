//! The list of the consoles, and the question before a deletion.

use crate::{
    app::Launcher,
    parts::{self, Weight, button},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*};
use launcher_core::consoles::{Console, Loss, State};
use std::ops::ControlFlow;

pub fn render(launcher: &Launcher, cx: &Context<'_, Launcher>) -> Div {
    let page = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(parts::title("Consoles"));
    if launcher.consoles.is_empty() {
        return page.child(parts::empty("There is no console yet."));
    }
    page.children(launcher.consoles.iter().map(|console| {
        if launcher.deletion.as_ref() == Some(&console.name) {
            question(launcher, &console.name, cx)
        } else {
            row(console, cx)
        }
    }))
}

fn row(console: &Console, cx: &Context<'_, Launcher>) -> Div {
    let (text, color) = match console.state {
        State::Idle => ("Ready", parts::quiet_text()),
        State::Running => ("Runs now", parts::good()),
        State::Incomplete => ("The setup is not complete", parts::danger()),
    };
    let mut actions = Vec::new();
    // A console that runs does not change.
    if console.state != State::Running {
        actions.push(action("Delete", Weight::Second, console, cx, ask_deletion));
    }
    if console.state == State::Idle {
        actions.push(action("Duplicate", Weight::Second, console, cx, duplicate));
        actions.push(action("Start", Weight::First, console, cx, start));
    }
    parts::row(
        console.name.clone(),
        div().text_color(color).child(text),
        actions,
    )
}

fn action(
    label: &'static str,
    weight: Weight,
    console: &Console,
    cx: &Context<'_, Launcher>,
    act: fn(&mut Launcher, &str),
) -> AnyElement {
    let name = console.name.clone();
    let id = SharedString::from(format!("{label} {name}"));
    let click = cx.listener(move |launcher, _, _, cx| {
        act(launcher, &name);
        cx.notify();
    });
    button(id, label, weight, click).into_any_element()
}

fn start(launcher: &mut Launcher, name: &str) {
    match launcher.place.emulator(name, None).spawn() {
        Ok(mut emulator) => {
            // This thread only lets the system remove the program after its end.
            std::thread::spawn(move || emulator.wait());
        }
        Err(error) => launcher.tell(format!(
            "The emulator cannot start: {error}. Do the setup of this console again."
        )),
    }
}

fn duplicate(launcher: &mut Launcher, name: &str) {
    let is_free = |new: &String| launcher.consoles.iter().all(|console| console.name != *new);
    let new = (2_u32..)
        .map(|number| format!("{name} {number}"))
        .find(is_free);
    let result = new.map(|new| {
        launcher
            .store
            .duplicate(name, &new, |_, _| ControlFlow::Continue(()))
    });
    if let Some(Err(error)) = result {
        launcher.tell(error.to_string());
    }
    launcher.load();
}

fn ask_deletion(launcher: &mut Launcher, name: &str) {
    launcher.deletion = Some(name.to_owned());
}

fn question(launcher: &Launcher, name: &str, cx: &Context<'_, Launcher>) -> Div {
    let loss = match launcher.store.loss(name) {
        Ok(loss) => loss_text(loss),
        Err(error) => error.to_string(),
    };
    let keep = cx.listener(|launcher, _, _, cx| {
        launcher.deletion = None;
        cx.notify();
    });
    let delete = cx.listener(|launcher, _, _, cx| {
        if let Some(name) = launcher.deletion.take()
            && let Err(error) = launcher.store.delete(&name)
        {
            launcher.tell(error.to_string());
        }
        launcher.load();
        cx.notify();
    });
    parts::row(
        format!("Delete \"{name}\"?"),
        div().child(loss),
        vec![
            button("keep", "Keep it", Weight::Second, keep).into_any_element(),
            button("delete", "Delete it", Weight::Danger, delete).into_any_element(),
        ],
    )
    .border_color(parts::danger())
}

/// The person must know what goes away for all time.
pub fn loss_text(loss: Loss) -> String {
    let lost: Vec<_> = [
        (loss.settings, "the settings"),
        (loss.saved_games, "all saved games on its Memory Stick"),
        (loss.saved_state, "the state of the button \"Save\""),
    ]
    .into_iter()
    .filter_map(|(is_lost, name)| is_lost.then_some(name))
    .collect();
    if lost.is_empty() {
        "It has no settings and no saved games.".to_owned()
    } else {
        format!("You lose {}. You cannot get this back.", lost.join(", "))
    }
}
