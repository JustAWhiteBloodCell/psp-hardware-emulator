//! The list of the Memory Sticks.

use crate::{
    app::Launcher,
    files_page,
    new_name::{self, Named},
    parts::{self, Weight, act, button, in_line},
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*};
use launcher_core::sticks::{Home, Stick};

/// The names and the sizes in megabytes.
const SIZES: [(&str, u32); 4] = [
    ("1 GB", 1 << 10),
    ("4 GB", 4 << 10),
    ("16 GB", 16 << 10),
    ("32 GB", 32 << 10),
];

pub fn render(launcher: &Launcher, cx: &Context<'_, Launcher>) -> Div {
    if let Some(open) = &launcher.sticks.open {
        return files_page::render(launcher, open, cx);
    }
    let new = act(cx, |launcher, _| launcher.sticks.is_new = true);
    let new = button("new stick", "New Memory Stick", Weight::First, new);
    let page = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(parts::header("Memory Sticks", Some(new)))
        .when(launcher.sticks.is_new, |page| page.child(sizes(cx)));
    let lost = launcher.sticks.without_image.iter();
    let page = page.children(lost.map(|file| {
        parts::card().border_color(parts::danger()).child(format!(
            "This file has saved data, but its Memory Stick is absent: {}. Do not delete it. \
             The computer probably stopped while the app moved the Memory Stick.",
            file.display()
        ))
    }));
    if launcher.sticks.list.is_empty() {
        return page.child(parts::empty("There is no Memory Stick yet."));
    }
    page.children(
        launcher
            .sticks
            .list
            .iter()
            .map(|stick| row(launcher, stick, cx)),
    )
}

fn sizes(cx: &Context<'_, Launcher>) -> Div {
    let buttons = SIZES.map(|(name, megabytes)| {
        let make = act(cx, move |launcher, cx| {
            launcher.make_stick(None, Some(megabytes), cx);
        });
        button(name, name, Weight::Second, make)
    });
    let from_folder = act(cx, |_, cx| {
        Launcher::select(cx, true, "Select the folder", |launcher, folder, cx| {
            launcher.make_stick(Some(folder), None, cx);
        });
    });
    let cancel = act(cx, |launcher, _| launcher.sticks.is_new = false);
    parts::card()
        .child("Select the size. An empty Memory Stick uses almost no space on your disk.")
        .child(in_line().flex_wrap().children(buttons))
        .child("Or make one with the contents of a folder. The app then selects the size.")
        .child(
            in_line()
                .child(button("cancel stick", "Cancel", Weight::Second, cancel))
                .child(button(
                    "from folder",
                    "Select a folder",
                    Weight::Second,
                    from_folder,
                )),
        )
}

pub fn title(home: &Home) -> String {
    match home {
        Home::Console(name) => format!("Memory Stick in \"{name}\""),
        Home::Free(name) => name.clone(),
    }
}

fn row(launcher: &Launcher, stick: &Stick, cx: &Context<'_, Launcher>) -> Div {
    let home = &stick.home;
    if launcher.sticks.deletion.as_ref() == Some(home) {
        return question(home, cx);
    }
    let is_open = launcher.sticks.menu.as_ref() == Some(home);
    let toggle = {
        let home = home.clone();
        act(cx, move |launcher, _| {
            launcher.sticks.menu = (!is_open).then(|| home.clone());
        })
    };
    let show = {
        let home = home.clone();
        act(cx, move |launcher, cx| {
            launcher.open_folder(home.clone(), String::new(), cx);
        })
    };
    let more = if is_open { "Less" } else { "More" };
    let actions = vec![
        button(id("more", home), more, Weight::Second, toggle).into_any_element(),
        button(id("files", home), "Show the files", Weight::First, show).into_any_element(),
    ];
    let place = match home {
        Home::Console(_) => "",
        Home::Free(_) => ", in no console",
    };
    let detail = format!("{}{place}", parts::size_text(stick.size));
    div()
        .flex()
        .flex_col()
        .child(parts::row(title(home), detail, actions))
        .when(is_open, |row| {
            row.child(menu(launcher, home, cx))
                .children(state_note(launcher, home))
        })
}

/// The emulator refuses a state if the stick is different, and tells it only in the terminal.
pub fn state_note(launcher: &Launcher, home: &Home) -> Option<Div> {
    let text = "This console has a state from \"Save\" in its menu bar. If you change this Memory \
                Stick or take it out, \"Load\" refuses this state. If you need the state, first \
                load it and save in the game.";
    let has_state = launcher.stick_store().has_saved_state(home);
    has_state.then(|| parts::card().child(text))
}

fn menu(launcher: &Launcher, home: &Home, cx: &Context<'_, Launcher>) -> Div {
    let copy = {
        let home = home.clone();
        act(cx, move |launcher, cx| {
            let (store, home) = (launcher.stick_store(), home.clone());
            launcher.work("The app copies the Memory Stick.", cx, move || {
                let result = store.duplicate(&home).map(|_| ());
                result.map_err(|error| error.to_string())
            });
        })
    };
    let copy = button(id("copy", home), "Make a backup copy", Weight::Second, copy);
    let line = in_line().flex_wrap().px_4().py_3();
    match home {
        Home::Console(name) => {
            let name = name.clone();
            let take = act(cx, move |launcher, _| {
                launcher.take_out(&name);
            });
            line.child(button(
                id("take", home),
                "Take it out",
                Weight::Second,
                take,
            ))
            .child(copy)
        }
        Home::Free(name) => {
            let named = Named::Stick(name.clone());
            if let Some(field) = new_name::field(launcher, &named, cx) {
                return field;
            }
            let home = home.clone();
            let delete = {
                let home = home.clone();
                act(cx, move |launcher, _| {
                    launcher.sticks.deletion = Some(home.clone());
                })
            };
            line.child(button(
                id("delete", &home),
                "Delete",
                Weight::Second,
                delete,
            ))
            .child(copy)
            .child(new_name::change_button(named, cx))
            .children(consoles(launcher, name, cx))
            .children(no_place(launcher))
        }
    }
}

fn has_stick(launcher: &Launcher, console: &str) -> bool {
    let home = Home::Console(console.to_owned());
    launcher.sticks.list.iter().any(|stick| stick.home == home)
}

/// Without this text, the person does not know why there is no button "Put it in".
fn no_place(launcher: &Launcher) -> Option<Div> {
    let mut consoles = launcher.consoles.iter();
    let is_full = consoles.all(|console| has_stick(launcher, &console.name));
    let text = "Each console has a Memory Stick. Take one out first.";
    let text = || div().debug_selector(|| "no place".to_owned()).child(text);
    (is_full && !launcher.consoles.is_empty()).then(text)
}

/// One button for each console that has no stick.
fn consoles(launcher: &Launcher, stick: &str, cx: &Context<'_, Launcher>) -> Vec<AnyElement> {
    let names = launcher.consoles.iter().map(|console| &console.name);
    names
        .filter(|name| !has_stick(launcher, name))
        .map(|name| {
            let label = format!("Put it in \"{name}\"");
            let (stick, name) = (stick.to_owned(), name.clone());
            let give = act(cx, move |launcher, _| {
                launcher.give(&stick, &name);
            });
            button(
                SharedString::from(label.clone()),
                label,
                Weight::Second,
                give,
            )
            .into_any_element()
        })
        .collect()
}

fn question(home: &Home, cx: &Context<'_, Launcher>) -> Div {
    let keep = act(cx, |launcher, _| launcher.sticks.deletion = None);
    let delete = act(cx, |launcher, _| {
        if let Some(Home::Free(name)) = launcher.sticks.deletion.take() {
            launcher.delete_stick(&name);
        }
    });
    let text = "You lose all programs and saved games on it. You cannot get this back.";
    let actions = vec![
        button("delete stick", "Delete it", Weight::Danger, delete).into_any_element(),
        button("keep stick", "Keep it", Weight::Second, keep).into_any_element(),
    ];
    parts::row(format!("Delete \"{}\"?", title(home)), text, actions).border_color(parts::danger())
}

fn id(action: &str, home: &Home) -> SharedString {
    format!("{action} {home:?}").into()
}
