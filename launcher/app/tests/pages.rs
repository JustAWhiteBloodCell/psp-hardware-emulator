//! Draws each page without a display. With PAGES=FOLDER, the test keeps the pictures.

use gpui::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use launcher::app::{Launcher, Page};
use launcher_core::place::Place;
use std::{fs, path::PathBuf, sync::Arc};

struct Project(PathBuf);

impl Project {
    /// The consoles have names and files, but no firmware.
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("launcher-{name}-{}", std::process::id()));
        let project = Self(folder);
        project.write("tools/start.py", b"");
        project
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn context() -> HeadlessAppContext {
    let text = gpui_platform::current_platform(true).text_system();
    HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer)
}

/// An empty picture has only one color.
fn picture(cx: &mut HeadlessAppContext, window: WindowHandle<Launcher>, name: &str) {
    let picture = cx.capture_screenshot(window.into()).unwrap();
    let first = picture.get_pixel(0, 0);
    assert!(picture.pixels().any(|pixel| pixel != first), "{name}");
    if let Some(folder) = std::env::var_os("PAGES") {
        picture
            .save(PathBuf::from(folder).join(format!("{name}.png")))
            .unwrap();
    }
}

#[test]
fn each_page_draws_its_contents() {
    let project = Project::new("pages");
    for console in ["PSP 1.50", "PSP 2.50"] {
        project.write(&format!("firmware/consoles/{console}/nand.bin"), b"");
    }
    project.write("firmware/consoles/Second try/stick.img", b"");
    let running = project.0.join("firmware/consoles/PSP 2.50/lock");
    let emulator = fs::File::create(running).unwrap();
    emulator.try_lock().unwrap();

    let mut cx = context();
    let place = Place::above(&project.0).unwrap();
    let window = cx
        .open_window(size(px(960.0), px(640.0)), |_, cx| {
            cx.new(|cx| Launcher::new(place, cx))
        })
        .unwrap();
    picture(&mut cx, window, "consoles");
    let show = |launcher: &mut Launcher, _: &mut _, cx: &mut gpui::Context<'_, Launcher>| {
        launcher.show(Page::Discs);
        cx.notify();
    };
    cx.update(|cx| window.update(cx, show)).unwrap();
    picture(&mut cx, window, "discs");
}
