use psp::{boot, pace::Pace};
use psp_core::{
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
};
use std::{ops::ControlFlow, time::Duration};

/// The boot ROM contains only `nop`.
fn machine() -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    Machine::new([0; 0x1000], nand, keys, GraphicsEngine::default())
}

#[test]
fn each_frame_has_the_same_number_of_steps() {
    let mut addresses = Vec::new();
    let result = boot::run(&mut machine(), 25, 10, |machine| {
        addresses.push(machine.cpu.pc().0);
        Ok(ControlFlow::Continue(()))
    });
    assert_eq!(result.unwrap(), "25 steps, the CPU is at 0xbfc00064");
    // The last frame is not complete.
    assert_eq!(addresses, [0xBFC0_0028, 0xBFC0_0050, 0xBFC0_0064]);
}

#[test]
fn a_frame_can_end_the_run() {
    let result = boot::run(&mut machine(), 25, 10, |_| Ok(ControlFlow::Break(())));
    assert_eq!(result.unwrap(), "10 steps, the CPU is at 0xbfc00028");
}

const FRAME: Duration = Duration::from_nanos(16_683_333);

#[test]
fn a_fast_host_waits_for_the_next_frame() {
    let mut pace = Pace::default();
    assert_eq!(pace.delay(Duration::ZERO), FRAME);
    let work = Duration::from_millis(5);
    assert_eq!(pace.delay(FRAME + work) + work, FRAME);
}

/// The lost time does not come back as frames that are too fast.
#[test]
fn a_slow_host_does_not_wait() {
    let mut pace = Pace::default();
    let late = Duration::from_secs(3);
    assert_eq!(pace.delay(late), Duration::ZERO);
    assert_eq!(pace.delay(late), FRAME);
}
