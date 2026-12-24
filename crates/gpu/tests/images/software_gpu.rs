//! Runs a test with the software Vulkan driver of Mesa, without a display.
//!
//! The Vulkan loader reads the driver from the environment. A test cannot change its own
//! environment safely, so it starts the test program again with only this test.

use sdl3::gpu::{Device, ShaderFormat};
use std::{env, fs, path::PathBuf, process::Command};

const DRIVERS: &str = "/usr/share/vulkan/icd.d";
const DRIVER_VARIABLE: &str = "VK_DRIVER_FILES";
const CHILD_VARIABLE: &str = "GPU_TEST_CHILD";

/// `name` is the full name of the test that calls this function.
pub fn run(name: &str, test: fn(&Device)) {
    if env::var_os(CHILD_VARIABLE).is_some() {
        let video = sdl3::init().unwrap().video().unwrap();
        assert_eq!(video.current_video_driver(), "offscreen");
        test(&Device::new(&video, ShaderFormat::SPIRV, false).unwrap());
        return;
    }
    let output = Command::new(env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD_VARIABLE, "1")
        .env(DRIVER_VARIABLE, driver())
        .env("SDL_VIDEODRIVER", "offscreen")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}{errors}");
    assert!(text.contains("1 passed"), "no test has the name {name}");
}

/// The name of the file is different in each Linux distribution.
fn driver() -> PathBuf {
    let files = fs::read_dir(DRIVERS).into_iter().flatten().flatten();
    files
        .map(|file| file.path())
        .find(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("lvp_icd")
        })
        .unwrap_or_else(|| {
            panic!("install the software Vulkan driver of Mesa: no lvp_icd*.json in {DRIVERS}")
        })
}
