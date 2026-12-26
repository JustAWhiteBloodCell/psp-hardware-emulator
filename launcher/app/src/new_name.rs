//! The field for the new name of a console or a free Memory Stick.

use crate::{
    app::Launcher,
    parts::{self, Weight, act, button, in_line},
};
use gpui::{Context, Div, KeyDownEvent, SharedString, Stateful, div, prelude::*, px};

#[derive(Clone, PartialEq, Eq)]
pub enum Named {
    Console(String),
    Stick(String),
}

impl Named {
    fn name(&self) -> &str {
        match self {
            Self::Console(name) | Self::Stick(name) => name,
        }
    }
}

pub struct NewName {
    of: Named,
    text: String,
}

impl Launcher {
    fn key(&mut self, event: &KeyDownEvent) {
        let Some(new) = &mut self.new_name else {
            return;
        };
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "enter" => self.save_name(),
            "escape" => self.new_name = None,
            "backspace" => {
                new.text.pop();
            }
            _ => {
                let held = keystroke.modifiers;
                let text = keystroke.key_char.iter().flat_map(|text| text.chars());
                if !held.control && !held.platform {
                    new.text.extend(text.filter(|c| !c.is_control()));
                }
            }
        }
    }

    /// After an error, the person can correct the name.
    fn save_name(&mut self) {
        let Some(NewName { of, text }) = &self.new_name else {
            return;
        };
        let (of, text) = (of.clone(), text.clone());
        if of.name() == text {
            self.new_name = None;
            return;
        }
        if self.is_busy() {
            return;
        }
        let result = match &of {
            Named::Console(name) => self.store.rename(name, &text).map_err(|e| e.to_string()),
            Named::Stick(name) => {
                let result = self.stick_store().rename(name, &text);
                result.map_err(|e| e.to_string())
            }
        };
        if let Err(error) = result {
            self.tell(error);
            return;
        }
        self.new_name = None;
        self.open_console = None;
        self.sticks.menu = None;
        if let (Named::Console(name), Some(wizard)) = (&of, &mut self.wizard)
            && wizard.console.as_ref() == Some(name)
        {
            wizard.console = Some(text);
        }
        self.load();
        self.load_sticks();
    }
}

pub fn change_button(of: Named, cx: &Context<'_, Launcher>) -> Stateful<Div> {
    let id = SharedString::from(format!("new name {}", of.name()));
    let click = cx.listener(move |launcher, _, window, cx| {
        launcher.new_name = Some(NewName {
            text: of.name().to_owned(),
            of: of.clone(),
        });
        window.focus(&launcher.keys, cx);
        cx.notify();
    });
    button(id, "Change the name", Weight::Second, click)
}

/// Shows the field if the person changes this name now.
pub fn field(launcher: &Launcher, of: &Named, cx: &Context<'_, Launcher>) -> Option<Div> {
    let new = launcher.new_name.as_ref().filter(|new| new.of == *of)?;
    let key = cx.listener(|launcher, event: &KeyDownEvent, _, cx| {
        launcher.key(event);
        cx.stop_propagation();
        cx.notify();
    });
    let text = div()
        .id("name")
        .track_focus(&launcher.keys)
        .on_key_down(key)
        .flex()
        .flex_1()
        .items_center()
        .min_w(px(0.0))
        .px_3()
        .py_1p5()
        .rounded_md()
        .border_1()
        .border_color(parts::accent())
        .bg(parts::background())
        .child(new.text.clone())
        .child(div().w(px(2.0)).h(px(18.0)).bg(parts::accent()));
    let cancel = act(cx, |launcher, _| launcher.new_name = None);
    let save = act(cx, |launcher, _| launcher.save_name());
    let line = in_line()
        .child(text)
        .child(button("cancel name", "Cancel", Weight::Second, cancel))
        .child(button("save name", "Save", Weight::First, save));
    let hint = "Type the new name. The key Backspace deletes the last character.";
    Some(parts::card().child(hint).child(line))
}
