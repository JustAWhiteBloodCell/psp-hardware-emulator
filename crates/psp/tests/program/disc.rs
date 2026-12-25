use super::{
    saved_states::{near, refuse, run},
    with_files,
};
use std::fs;

/// Sends pin 26, which shows that there is a disc, as one byte after each change.
const SEND_EACH_CHANGE: [u32; 17] = [
    0x3C08_BE24, // lui t0, 0xBE24
    0x3C09_0400, // lui t1, 0x0400
    0xAD09_0040, // sw t1, 0x40(t0), the pin is an input
    0x3C0B_BE4C, // lui t3, 0xBE4C
    0x3409_0301, // ori t1, zero, 0x301
    0xAD69_0030, // sw t1, 0x30(t3)
    0x340C_0008, // ori t4, zero, 8
    0x8D0A_0004, // read: lw t2, 4(t0)
    0,
    0x000A_5682, // srl t2, t2, 26
    0x114C_FFFC, // beq t2, t4, read
    0,
    0x000A_6021, // addu t4, zero, t2
    0x254D_0041, // addiu t5, t2, 'A'
    0xAD6D_0000, // sw t5, 0(t3)
    0x1000_FFF7, // b read
    0,
];
/// These frames are not complete, so the tests are short.
const IN_FRAME_2: &str = "3800000";
const IN_FRAME_3: &str = "7500000";

fn make_image(files: [&str; 3]) -> String {
    let image = near(files, "disc.iso");
    fs::write(&image, vec![0; 17 * 2048]).unwrap();
    image
}

#[test]
fn the_user_can_remove_the_disc_and_insert_it_again() {
    with_files("disc-removal", &SEND_EACH_CHANGE, |files| {
        let image = make_image(files);
        let options = ["--disc", &image, "--remove-disc", "2", "2"];
        let text = run(files, IN_FRAME_3, &options);
        assert!(text.starts_with("BAB\n"), "{text}");
    });
}

/// The save at the end of frame 1 is before the change. The load must find the same disc.
#[test]
fn a_state_knows_if_the_disc_is_outside() {
    with_files("disc-outside", &SEND_EACH_CHANGE, |files| {
        let image = make_image(files);
        let state = near(files, "disc.state");
        for (frames, expected) in [(["1", "1"], "AB\n"), (["2", "9"], "BA\n")] {
            let options = [&["--disc", &image, "--remove-disc"][..], &frames].concat();
            let save = ["--save-state", &state, "3703700"];
            let complete = run(files, IN_FRAME_2, &[&options[..], &save].concat());
            assert!(complete.starts_with(expected), "{complete}");
            let load = ["--load-state", &state];
            let loaded = run(files, IN_FRAME_2, &[&options[..], &load].concat());
            assert_eq!(loaded, complete);
        }
    });
}

#[test]
fn a_removal_needs_a_disc_and_correct_frames() {
    with_files("disc-frames", &SEND_EACH_CHANGE, |files| {
        let image = make_image(files);
        let error = refuse(files, "1", &["--remove-disc", "1", "2"]);
        assert!(error.contains("--remove-disc needs --disc"), "{error}");
        for (frames, expected) in [
            (&["1"][..], "needs a first frame and a last frame"),
            (&["0", "2"], "FIRST is 0"),
        ] {
            let options = [&["--disc", &image, "--remove-disc"][..], frames].concat();
            let error = refuse(files, "1", &options);
            assert!(error.contains(expected), "{error}");
        }
    });
}

#[test]
fn the_reads_of_the_guest_show_only_with_the_option() {
    with_files("disc-reads", &SEND_EACH_CHANGE, |files| {
        let image = make_image(files);
        let disc = ["--disc", &image];
        let text = run(files, "1", &[&disc[..], &["--show-reads"]].concat());
        assert!(text.contains("disc: the guest read no sector\n"), "{text}");
        assert!(!text.contains("Memory Stick:"), "{text}");
        let text = run(files, "1", &disc);
        assert!(!text.contains("the guest read"), "{text}");
        let error = refuse(files, "1", &["--show-reads"]);
        assert!(
            error.contains("--show-reads needs --disc or --memory-stick"),
            "{error}"
        );
    });
}
