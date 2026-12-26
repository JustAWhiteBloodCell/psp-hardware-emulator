//! The parts of the app that wait: the emulator, the dialogs and large jobs.

use crate::app::Launcher;
use gpui::{AppContext, Context, PathPromptOptions};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, PoisonError},
};

impl Launcher {
    pub(crate) fn start_console(&mut self, name: &str, disc: Option<&Path>) {
        let mut command = self.place.emulator(name, disc);
        let emulator = match command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn() {
            Ok(emulator) => emulator,
            Err(error) => {
                self.tell(format!(
                    "The emulator cannot start: {error}. Make a new console, which builds it."
                ));
                return;
            }
        };
        let failures = Arc::clone(&self.failures);
        std::thread::spawn(move || {
            let text = match emulator.wait_with_output() {
                Ok(output) if output.status.success() => return,
                Ok(output) => {
                    let text = String::from_utf8_lossy(&output.stderr).into_owned();
                    text.lines().next_back().unwrap_or("no reason").to_owned()
                }
                Err(error) => error.to_string(),
            };
            let text = format!("The emulator stopped because of an error: {text}");
            failures
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(text);
        });
    }

    /// Opens the dialog of the system for one file.
    pub(crate) fn select_file(cx: &Context<'_, Self>, prompt: &'static str) {
        Self::select(cx, false, prompt, |launcher, path, cx| {
            launcher.use_file(&path, cx);
        });
    }

    /// Opens the dialog of the system for one file or one folder.
    pub(crate) fn select(
        cx: &Context<'_, Self>,
        is_folder: bool,
        prompt: &'static str,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<'_, Self>) + 'static,
    ) {
        Self::select_all(cx, is_folder, false, prompt, |launcher, paths, cx| {
            if let Some(path) = paths.into_iter().next() {
                then(launcher, path, cx);
            }
        });
    }

    /// With `multiple`, the person can select more than one file or folder.
    pub(crate) fn select_all(
        cx: &Context<'_, Self>,
        is_folder: bool,
        multiple: bool,
        prompt: &'static str,
        then: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Context<'_, Self>) + 'static,
    ) {
        let selected = cx.prompt_for_paths(PathPromptOptions {
            files: !is_folder,
            directories: is_folder,
            multiple,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let selected = selected.await;
            this.update(cx, |launcher, cx| {
                match selected {
                    Ok(Ok(Some(paths))) => then(launcher, paths, cx),
                    // The person closed the dialog.
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(error)) => launcher.tell(format!(
                        "The dialog cannot open: {error}. Drop the file on this window."
                    )),
                }
                cx.notify();
            })
        })
        .detach();
    }

    /// A free stick has no lock, so nothing can move or delete it during a job.
    pub(crate) fn is_busy(&mut self) -> bool {
        if self.busy.is_some() {
            self.tell("The app does a different job now. Wait for its end.");
        }
        self.busy.is_some()
    }

    /// Does one large job in the background. `text` tells what the app does.
    pub(crate) fn work(
        &mut self,
        text: &'static str,
        cx: &mut Context<'_, Self>,
        job: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) {
        if self.is_busy() {
            return;
        }
        self.busy = Some(text);
        let result = cx.background_spawn(async move { job() });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |launcher, cx| {
                launcher.busy = None;
                if let Err(text) = result {
                    launcher.tell(text);
                }
                launcher.load();
                launcher.load_sticks();
                launcher.open_again(cx);
                cx.notify();
            })
        })
        .detach();
    }
}
