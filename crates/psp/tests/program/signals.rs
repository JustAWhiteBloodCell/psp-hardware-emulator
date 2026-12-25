use super::{RED_PIXEL, with_files};
use std::{
    env, fs,
    path::Path,
    process::{Command, ExitStatus},
    thread,
    time::Duration,
};

/// Starts a run that does not end alone, and sends the signal after the first picture.
/// Gives `None` if the program does not stop.
fn stop_with(signal: &str, driver: &str, folder: &Path, options: &[&str]) -> Option<ExitStatus> {
    with_files(signal, &RED_PIXEL, |[rom, nand, keys]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_psp"))
            .env("SDL_VIDEODRIVER", driver)
            .args(["--boot", rom, nand, keys, "1000000000000000"])
            .args(["--pictures", folder.to_str().unwrap(), "1"])
            .args(options)
            .spawn()
            .unwrap();
        let is_running =
            wait_until(|| fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some()));
        let id = child.id().to_string();
        let sent = Command::new("kill").args(["-s", signal, &id]).status();
        assert!(sent.unwrap().success());
        let is_stopped = wait_until(|| child.try_wait().unwrap().is_some());
        child.kill().unwrap();
        let status = child.wait().unwrap();
        assert!(is_running, "there is no picture");
        is_stopped.then_some(status)
    })
}

/// The time only limits a test that fails. A frame can be slow in a debug build.
fn wait_until(mut is_complete: impl FnMut() -> bool) -> bool {
    (0..30_000).any(|_| {
        thread::sleep(Duration::from_millis(10));
        is_complete()
    })
}

/// SDL then does not catch the signals for the renderer.
#[test]
fn ctrl_c_ends_a_run_without_a_renderer() {
    examine_end("INT", "dummy");
}

/// This driver uses the GPU of the computer. SDL then changes the signals into events.
#[test]
fn a_signal_ends_a_run_with_a_renderer() {
    examine_end("TERM", "offscreen");
}

/// See docs/formats/nand-changes.md#use
fn examine_end(signal: &str, driver: &str) {
    let folder = env::temp_dir().join(format!("psp-signal-{signal}-{}", std::process::id()));
    let changes = folder.with_extension("changes");
    let syscon = folder.with_extension("syscon");
    let options = [
        "--nand-changes",
        changes.to_str().unwrap(),
        "--syscon-state",
        syscon.to_str().unwrap(),
    ];
    let status = stop_with(signal, driver, &folder, &options);
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(status.map(|status| status.code()), Some(Some(0)));
    fs::remove_file(changes).unwrap();
    fs::remove_file(syscon).unwrap();
}
