//! The program tells that the console is off, and a press starts it again.

use super::{boot_with, store};

const STEPS_PER_FRAME: u64 = 3_703_700;
const TEXT: &str = "the console is off\n";

/// Sends the command of the power-off to syscon.
fn switch_off() -> Vec<u32> {
    let gpio = 0x3C08_BE24; // lui t0, 0xBE24
    let syscon = 0x3C08_BE58;
    [
        &[gpio][..],
        &store(8, 0),
        &[syscon],
        &store(0x3502, 8),
        &store(0xC8FF, 8),
        &store(6, 4),
        &[gpio],
        &store(8, 8),
        &[0x1000_FFFF, 0], // wait
    ]
    .concat()
}

#[test]
fn boot_tells_each_power_off_one_time() {
    let steps = (5 * STEPS_PER_FRAME).to_string();
    let press = ["--press", "power", "3", "4"];
    for (name, options, count) in [("off", &[][..], 1), ("on-again", &press, 2)] {
        let output = boot_with(name, &switch_off(), &steps, options);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(text.matches(TEXT).count(), count, "{name}: {text}");
        assert!(text.contains(&format!("{steps} steps")), "{text}");
    }
}
