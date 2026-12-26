//! The files of one Memory Stick.

use crate::{
    app::Launcher,
    parts::{self, Weight, act, button, in_line},
    sticks::OpenStick,
    sticks_page::{state_note, title},
};
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*};
use launcher_core::{
    placement::{PROGRAMS, SAVED_GAMES},
    stick::Entry,
};

const TWO_FOLDERS: &str =
    "A program for firmware 1.50 can have two folders: NAME and NAME%. Add both of them.";

pub fn render(launcher: &Launcher, open: &OpenStick, cx: &Context<'_, Launcher>) -> Div {
    let back = act(cx, |launcher, _| {
        launcher.sticks.open = None;
        launcher.load_sticks();
    });
    let back = button("all sticks", "All Memory Sticks", Weight::Second, back);
    let folder = if open.folder.is_empty() {
        "All files".to_owned()
    } else {
        open.folder.replace('/', " / ")
    };
    let page = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(parts::header(title(&open.home), Some(back)))
        .children(state_note(launcher, &open.home))
        .child(places(open, cx))
        .child(div().text_color(parts::quiet_text()).child(folder))
        .when(open.folder == PROGRAMS, |page| page.child(TWO_FOLDERS));
    if open.entries.is_empty() {
        return page.child(parts::empty(
            "This folder is empty. Drop files on this window to add them.",
        ));
    }
    page.children(open.entries.iter().map(|entry| row(open, entry, cx)))
}

/// The usual folders at the left, and the buttons that add files at the right.
fn places(open: &OpenStick, cx: &Context<'_, Launcher>) -> Div {
    let places = [
        ("All files", ""),
        ("Programs", PROGRAMS),
        ("Saved games", SAVED_GAMES),
    ];
    let places = places.map(|(name, folder)| go_to(name, name, folder.to_owned(), open, cx));
    let add = |is_folder, prompt| {
        act(cx, move |_, cx| {
            Launcher::select_all(cx, is_folder, true, prompt, |launcher, sources, cx| {
                launcher.add_files(sources, cx);
            });
        })
    };
    in_line()
        .justify_between()
        .flex_wrap()
        .child(in_line().children(places))
        .child(
            in_line()
                .child(button(
                    "add folder",
                    "Add folders",
                    Weight::Second,
                    add(true, "Select folders"),
                ))
                .child(button(
                    "add file",
                    "Add files",
                    Weight::First,
                    add(false, "Select files"),
                )),
        )
}

fn go_to(
    id: impl Into<SharedString>,
    label: &'static str,
    folder: String,
    open: &OpenStick,
    cx: &Context<'_, Launcher>,
) -> Stateful<Div> {
    let home = open.home.clone();
    let go = act(cx, move |launcher, cx| {
        launcher.open_folder(home.clone(), folder.clone(), cx);
    });
    button(id.into(), label, Weight::Second, go)
}

fn row(open: &OpenStick, entry: &Entry, cx: &Context<'_, Launcher>) -> Div {
    let path = open.path_of(&entry.name);
    if open.deletion.as_ref() == Some(&path) {
        return question(&entry.name, path, cx);
    }
    let ask = {
        let path = path.clone();
        act(cx, move |launcher, _| {
            if let Some(open) = &mut launcher.sticks.open {
                open.deletion = Some(path.clone());
            }
        })
    };
    let get = {
        let path = path.clone();
        act(cx, move |_, cx| {
            let path = path.clone();
            Launcher::select(
                cx,
                true,
                "Select the folder for the copy",
                move |launcher, folder, cx| {
                    launcher.copy_out(path, &folder, cx);
                },
            );
        })
    };
    let id = |action: &str| SharedString::from(format!("{action} {path}"));
    let mut actions = vec![
        button(id("delete"), "Delete", Weight::Second, ask).into_any_element(),
        button(id("get"), "Copy to the computer", Weight::Second, get).into_any_element(),
    ];
    let detail = if entry.is_folder {
        actions.push(go_to(id("open"), "Open", path.clone(), open, cx).into_any_element());
        "Folder".to_owned()
    } else {
        parts::size_text(entry.size)
    };
    parts::row(entry.name.clone(), detail, actions)
}

fn question(name: &str, path: String, cx: &Context<'_, Launcher>) -> Div {
    let keep = act(cx, |launcher, _| {
        if let Some(open) = &mut launcher.sticks.open {
            open.deletion = None;
        }
    });
    let delete = act(cx, move |launcher, cx| {
        launcher.delete_file(path.clone(), cx);
    });
    let actions = vec![
        button("delete file", "Delete it", Weight::Danger, delete).into_any_element(),
        button("keep file", "Keep it", Weight::Second, keep).into_any_element(),
    ];
    parts::row(
        format!("Delete \"{name}\"?"),
        "You cannot get it back.",
        actions,
    )
    .border_color(parts::danger())
}
