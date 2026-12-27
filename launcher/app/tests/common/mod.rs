#![allow(dead_code, reason = "each test file uses a different part")]

use gpui::{
    AppContext, Context, ExternalPaths, FileDropEvent, HeadlessAppContext, Modifiers,
    TestAppContext, VisualTestContext, WindowHandle, point, px, size,
};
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

def option(name):
    return Path(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else None

def problem():
    """The code, the text and the absent files, if the version or the folder of ARK-4 is not correct."""
    if version == "6.60":
        return "cannot-start", "The emulator cannot start firmware 6.60 yet.", []
    if ark and version != "6.61":
        return "cannot-start", "ARK-4 needs the updater of 6.61.", []
    if version != "6.61" or console and all((console / name).exists() for name in ("nand.bin", "stick.img")):
        return None
    if not ark:
        return "needs-ark", "Use --ark in the terminal.", []
    absent = [name for name in ("cipl_01g.bin", "ARK_01234/FLASH0.ARK") if not (ark / name).is_file()]
    return ("ark-files", "Use --ark again in the terminal.", absent) if absent else None

updater = Path(sys.argv[-1]).read_text()
version = {"new": "6.60", "old": "1.50", "ark": "6.61"}.get(updater, "2.50")
ark, console = option("--ark"), option("--console")
code, reason, absent = problem() or (None, None, [])
if "--check" in sys.argv:
    write("check", version=version, can_start=code is None, reason=reason, needs_ark=version == "6.61", absent=absent)
    sys.exit()
if code:
    write("error", step=None, code=code, text=reason, commands=[],
          **({"absent": absent} if code == "ark-files" else {}))
    sys.exit(1)
(console / "firmware-version").write_text(version)
if version == "6.61":
    (console / "custom-firmware").write_text("ARK-4")
names = {"programs": "Look for the necessary programs", "keys": "Get the keys",
         "emulator": "Build the emulator", "nand": "Make the image of the firmware",
         "stick": "Make the Memory Stick"}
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
(console / "nand.bin").touch()
write("done", step="nand")
write("start", step="stick")
if updater == "no stick":
    write("error", step="stick", code="file-error", text="The disk is full.", commands=[])
    sys.exit(1)
(console / "stick.img").touch()
write("done", step="stick")
write("ready", console=str(console))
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

    /// Only the names of an ARK-4 release, for the invented tool above.
    pub fn ark(&self, folder: &str) -> PathBuf {
        self.write(&format!("{folder}/cipl_01g.bin"), b"invented");
        self.write(&format!("{folder}/ARK_01234/FLASH0.ARK"), b"invented");
        self.folder.join(folder)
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

/// The app, used only with clicks, keys and selected files.
pub struct Window(pub VisualTestContext);

impl Window {
    pub fn new(project: &Project) -> Self {
        let mut cx = TestAppContext::single();
        let place = Place::above(project.folder()).unwrap();
        let window = cx.open_window(size(px(960.0), px(640.0)), |_, cx| Launcher::new(place, cx));
        cx.run_until_parked();
        Self(VisualTestContext::from_window(window.into(), &cx))
    }

    /// Clicks each button in the middle. If two have the same text, it takes the last one.
    pub fn click(&mut self, names: &[&'static str]) {
        for name in names {
            let bounds = self.0.debug_bounds(name);
            let bounds = bounds.unwrap_or_else(|| panic!("there is no button \"{name}\""));
            self.0.simulate_click(bounds.center(), Modifiers::none());
            self.0.run_until_parked();
        }
    }

    /// Answers the dialog of the system.
    pub fn select(&mut self, path: &Path) {
        self.select_all(vec![path.to_owned()]);
    }

    pub fn select_all(&mut self, paths: Vec<PathBuf>) {
        self.0.simulate_path_prompt_response(|_| Some(paths));
        self.0.run_until_parked();
    }

    /// Writes a new name into the field in place of the old one.
    pub fn write(&mut self, old: &str, new: &str) {
        for _ in old.chars() {
            self.0.simulate_keystrokes("backspace");
        }
        self.0.simulate_input(new);
    }

    pub fn drop_file(&mut self, path: &Path) {
        let position = point(px(500.0), px(400.0));
        let paths = ExternalPaths(vec![path.to_owned()].into());
        self.0
            .simulate_event(FileDropEvent::Entered { position, paths });
        self.0.simulate_event(FileDropEvent::Submit { position });
        self.0.run_until_parked();
    }

    /// Finds a part with its selector.
    pub fn shows(&mut self, name: &'static str) -> bool {
        self.0.debug_bounds(name).is_some()
    }
}
