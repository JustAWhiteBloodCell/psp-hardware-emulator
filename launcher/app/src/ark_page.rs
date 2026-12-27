//! The page of the setup that asks for the folder of ARK-4. See docs/launcher.md#setup

use crate::{
    app::Launcher,
    parts::{self, Weight, act, button, in_line},
    wizard::WizardStep,
};
use gpui::{Context, Div, SharedString, div, prelude::*};
use std::path::Path;

impl Launcher {
    pub(crate) fn wants_ark(&self) -> bool {
        let step = self.wizard.as_ref().map(|wizard| &wizard.step);
        matches!(step, Some(WizardStep::SelectArk(_)))
    }

    /// Examines the folder, and then does the complete setup.
    pub(crate) fn use_ark(&mut self, folder: &Path, cx: &mut Context<'_, Self>) {
        let updater = self
            .wizard
            .as_ref()
            .and_then(|wizard| wizard.updater.clone());
        if let Some(updater) = updater {
            self.examine(&updater, Some(folder.to_owned()), cx);
        }
    }
}

pub fn render(problem: Option<SharedString>, cx: &Context<'_, Launcher>) -> Div {
    let select = act(cx, |_, cx| {
        Launcher::select(cx, true, "Select the folder", |launcher, folder, cx| {
            launcher.use_ark(&folder, cx);
        });
    });
    let other = act(cx, |_, cx| Launcher::select_file(cx, "Select EBOOT.PBP"));
    let cancel = act(cx, |launcher, _| launcher.close_wizard());
    parts::empty("Firmware 6.61 also needs an ARK-4 release. Select its folder.")
        .child("If you have a ZIP file, extract it first. You can also drop the folder on this window.")
        .children(problem.map(|text| {
            div()
                .debug_selector(|| "absent files".to_owned())
                .text_color(parts::danger())
                .child(text)
        }))
        .child(
            in_line()
                .child(button("cancel", "Cancel", Weight::Second, cancel))
                .child(button("other", "Select a different updater", Weight::Second, other))
                .child(button("ark", "Select the folder", Weight::First, select)),
        )
}
