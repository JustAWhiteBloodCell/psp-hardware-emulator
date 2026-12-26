#![allow(dead_code, reason = "each test file uses a different part")]

use gpui::{AppContext, Context, HeadlessAppContext, WindowHandle, px, size};
use launcher::app::Launcher;
use launcher_core::place::Place;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Gives the events of docs/setup-events.md. The updater tells what happens.
pub const SETUP: &str = r#"
import json, sys
from pathlib import Path

def write(event, **values):
    print(json.dumps({"event": event, **values}), flush=True)

updater = Path(sys.argv[-1]).read_text()
if "--check" in sys.argv:
    is_new = updater == "new"
    write("check", version={"new": "6.60", "old": "1.50"}.get(updater, "2.50"), can_start=not is_new,
          reason="The emulator cannot start firmware 6.60 yet." if is_new else None)
    sys.exit()
names = {"programs": "Look for the necessary programs", "keys": "Get the keys",
         "emulator": "Build the emulator", "nand": "Make the image of the firmware"}
write("steps", steps=[{"id": name, "text": text} for name, text in names.items()])
write("start", step="programs")
if updater == "absent":
    print("cargo: not found", file=sys.stderr, flush=True)
    write("error", step="programs", code="absent-programs", text="The program cargo is absent.",
          commands=["sudo apt install rustup", "rustup default stable"])
    sys.exit(1)
write("done", step="programs")
write("start", step="keys")
write("ask", id="network", text="Get the keys from the source of PPSSPP", address="https://example.org")
if json.loads(sys.stdin.readline()) != {"answer": "yes"}:
    write("error", step="keys", code="refused", text="You did not permit the network.", commands=[])
    sys.exit(1)
write("done", step="keys")
write("start", step="emulator")
write("done", step="emulator")
write("start", step="nand")
write("progress", step="nand", done=1, of=3)
if updater == "slow":
    write("ask", id="network", text="Wait here", address="https://example.org")
    sys.stdin.readline()
write("done", step="nand")
folder = Path(sys.argv[sys.argv.index("--console") + 1])
(folder / "nand.bin").touch()
(folder / "firmware-version").write_text("2.50")
write("ready", console=str(folder))
"#;

pub struct Project {
    folder: PathBuf,
    /// A folder of the caller stays.
    is_new: bool,
}

impl Project {
    /// The consoles have names and files, but no firmware.
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("launcher-{name}-{}", std::process::id()));
        let project = Self {
            folder,
            is_new: true,
        };
        project.write("tools/start.py", SETUP.as_bytes());
        fs::create_dir(project.folder.join("firmware")).unwrap();
        project
    }

    pub fn existing(folder: PathBuf) -> Self {
        Self {
            folder,
            is_new: false,
        }
    }

    /// The tools that make a stick need no firmware.
    pub fn use_real_tools(&self) {
        let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
        for tool in ["stick_image.py", "fat_names.py", "fat_volume.py"] {
            fs::copy(tools.join(tool), self.folder.join("tools").join(tool)).unwrap();
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn consoles(&self) -> Vec<PathBuf> {
        let folder = fs::read_dir(self.folder.join("firmware/consoles")).unwrap();
        folder.map(|entry| entry.unwrap().path()).collect()
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    pub fn has(&self, name: &str) -> bool {
        self.folder.join(name).exists()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        if self.is_new {
            fs::remove_dir_all(&self.folder).unwrap();
        }
    }
}

pub struct Shown {
    cx: HeadlessAppContext,
    window: WindowHandle<Launcher>,
}

impl Shown {
    pub fn new(project: &Project) -> Self {
        Self::with_height(project, 640.0)
    }

    pub fn with_height(project: &Project, height: f32) -> Self {
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(
            text,
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let place = Place::above(&project.folder).unwrap();
        let build = |_: &mut _, cx: &mut gpui::App| cx.new(|cx| Launcher::new(place, cx));
        let window = cx.open_window(size(px(960.0), px(height)), build).unwrap();
        Self { cx, window }
    }

    /// Does this and all work in the background.
    pub fn act(&mut self, act: impl FnOnce(&mut Launcher, &mut Context<'_, Launcher>)) {
        let window = self.window;
        let update = |launcher: &mut Launcher, _: &mut _, cx: &mut Context<'_, Launcher>| {
            act(launcher, cx);
            cx.notify();
        };
        self.cx.update(|cx| window.update(cx, update)).unwrap();
        self.cx.run_until_parked();
    }

    /// An empty picture has only one color.
    pub fn picture(&mut self, name: &str) {
        let picture = self.cx.capture_screenshot(self.window.into()).unwrap();
        let first = picture.get_pixel(0, 0);
        assert!(picture.pixels().any(|pixel| pixel != first), "{name}");
        if let Some(folder) = std::env::var_os("PAGES") {
            let file = Path::new(&folder).join(format!("{name}.png"));
            picture.save(file).unwrap();
        }
    }
}
