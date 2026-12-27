//! The list of the consoles, and the question before a deletion.

use crate::{
    app::Launcher,
    new_name::{self, Named},
    parts::{self, Weight, button},
};
use gpui::{AnyElement, AppContext, Context, Div, SharedString, Stateful, div, prelude::*};
use launcher_core::consoles::{Console, Consoles, Loss, State};
use std::ops::ControlFlow;

type Act = fn(&mut Launcher, &str, &mut Context<'_, Launcher>);

pub fn render(launcher: &Launcher, cx: &Context<'_, Launcher>) -> Div {
    let new = cx.listener(|launcher, _, _, cx| {
        launcher.open_wizard(None, cx);
        cx.notify();
    });
    let new = button("new console", "New console", Weight::First, new);
    let page = div().flex().flex_col().gap_3();
    if launcher.consoles.is_empty() {
        let text = "There is no console yet. You need one file for a new console: \
                    the update file of a PSP.";
        return page
            .child(parts::header("Consoles", None))
            .child(parts::empty(text).child(new));
    }
    page.child(parts::header("Consoles", Some(new)))
        .children(launcher.consoles.iter().map(|console| {
            if launcher.deletion.as_ref() == Some(&console.name) {
                question(launcher, &console.name, cx)
            } else {
                let is_open = launcher.open_console.as_ref() == Some(&console.name);
                let is_first = launcher.has_help(&console.name);
                row(launcher, console, is_open, cx).when(is_first, |row| {
                    row.child(
                        div()
                            .px_4()
                            .py_3()
                            .child(parts::first_start(console.custom_firmware.is_some())),
                    )
                })
            }
        }))
}

fn row(launcher: &Launcher, console: &Console, is_open: bool, cx: &Context<'_, Launcher>) -> Div {
    let (text, color) = match console.state {
        State::Idle => ("Ready", parts::quiet_text()),
        State::Running => ("Runs now", parts::good()),
        State::Incomplete => ("The setup is not complete", parts::danger()),
    };
    let firmware = console
        .firmware_text()
        .map(|version| format!("Firmware {version}"));
    let detail = div()
        .flex()
        .gap_3()
        .children(firmware)
        .child(div().text_color(color).child(text));
    let first = match console.state {
        State::Idle => Some(("Start", start as Act)),
        State::Incomplete => Some(("Continue the setup", continue_setup as Act)),
        // A console that runs does not change.
        State::Running => None,
    };
    let actions = first.map(|(label, act)| {
        let more = if is_open { "Less" } else { "More" };
        vec![
            action(more, Weight::Second, console, cx, open).into_any_element(),
            action(label, Weight::First, console, cx, act).into_any_element(),
        ]
    });
    let is_open = is_open && actions.is_some();
    let row = parts::row(console.name.clone(), detail, actions.unwrap_or_default());
    div().flex().flex_col().child(row).when(is_open, |row| {
        let named = Named::Console(console.name.clone());
        match new_name::field(launcher, &named, cx) {
            Some(field) => row.child(field),
            None => row.child(other_actions(console, cx)),
        }
    })
}

/// "Delete" is at the left, away from "Start".
fn other_actions(console: &Console, cx: &Context<'_, Launcher>) -> Div {
    let can_copy = console.state == State::Idle;
    div()
        .flex()
        .gap_2()
        .px_4()
        .py_3()
        .child(action("Delete", Weight::Second, console, cx, ask_deletion))
        .when(can_copy, |line| {
            let named = Named::Console(console.name.clone());
            line.child(action("Duplicate", Weight::Second, console, cx, duplicate))
                .child(new_name::change_button(named, cx))
        })
}

fn action(
    label: &'static str,
    weight: Weight,
    console: &Console,
    cx: &Context<'_, Launcher>,
    act: Act,
) -> Stateful<Div> {
    let name = console.name.clone();
    let id = SharedString::from(format!("{label} {name}"));
    let click = cx.listener(move |launcher, _, _, cx| {
        act(launcher, &name, cx);
        cx.notify();
    });
    button(id, label, weight, click)
}

fn open(launcher: &mut Launcher, name: &str, _: &mut Context<'_, Launcher>) {
    let is_open = launcher.open_console.as_deref() == Some(name);
    launcher.open_console = (!is_open).then(|| name.to_owned());
}

fn start(launcher: &mut Launcher, name: &str, _: &mut Context<'_, Launcher>) {
    launcher.start_console(name, None);
}

fn continue_setup(launcher: &mut Launcher, name: &str, cx: &mut Context<'_, Launcher>) {
    launcher.open_wizard(Some(name.to_owned()), cx);
}

/// The copy can be large, so the window must not wait for it.
fn duplicate(launcher: &mut Launcher, name: &str, cx: &mut Context<'_, Launcher>) {
    let new = launcher.store.free_name(name);
    launcher.tell(format!("The app copies \"{name}\" to \"{new}\"."));
    launcher.open_console = None;
    let store = Consoles::new(&launcher.place.consoles());
    let name = name.to_owned();
    let copy = cx.background_spawn(async move {
        let result = store.duplicate(&name, &new, |_, _| ControlFlow::Continue(()));
        result.map_or_else(
            |error| error.to_string(),
            |()| format!("\"{new}\" is ready."),
        )
    });
    cx.spawn(async move |this, cx| {
        let text = copy.await;
        this.update(cx, |launcher, cx| {
            launcher.tell(text);
            launcher.load();
            cx.notify();
        })
    })
    .detach();
}

fn ask_deletion(launcher: &mut Launcher, name: &str, _: &mut Context<'_, Launcher>) {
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
    let actions: Vec<AnyElement> = vec![
        button("delete", "Delete it", Weight::Danger, delete).into_any_element(),
        button("keep", "Keep it", Weight::Second, keep).into_any_element(),
    ];
    parts::row(format!("Delete \"{name}\"?"), loss, actions).border_color(parts::danger())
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
