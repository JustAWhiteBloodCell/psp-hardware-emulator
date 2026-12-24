use psp::{boot, pace::Pace};
use psp_core::{
    access::Access,
    address::PhysAddr,
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
};
use std::{ops::ControlFlow, time::Duration};

/// The boot ROM contains only `nop`.
fn machine() -> Machine {
    machine_with(&[0; 0x1000])
}

fn machine_with(rom: &[u8; 0x1000]) -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    Machine::new(*rom, nand, keys, GraphicsEngine::default())
}

#[test]
fn each_frame_has_the_same_number_of_steps() {
    let mut addresses = Vec::new();
    let result = boot::run(
        &mut machine(),
        0..25,
        |step| step + 10,
        |machine, _| {
            addresses.push(machine.cpu.pc().0);
            Ok(ControlFlow::Continue(()))
        },
    );
    assert_eq!(result.unwrap(), "25 steps, the CPU is at 0xbfc00064");
    // The last frame is not complete.
    assert_eq!(addresses, [0xBFC0_0028, 0xBFC0_0050, 0xBFC0_0064]);
}

#[test]
fn a_frame_can_end_the_run() {
    let result = boot::run(
        &mut machine(),
        0..25,
        |step| step + 10,
        |_, _| Ok(ControlFlow::Break(())),
    );
    assert_eq!(result.unwrap(), "10 steps, the CPU is at 0xbfc00028");
}

/// A saved state gives the first step of a run.
#[test]
fn a_run_can_start_at_a_later_step() {
    let mut pauses = Vec::new();
    let next_pause = |step: u64| (step / 10 + 1) * 10;
    let result = boot::run(&mut machine(), 15..25, next_pause, |_, step| {
        pauses.push(step);
        Ok(ControlFlow::Continue(()))
    });
    assert_eq!(result.unwrap(), "25 steps, the CPU is at 0xbfc00028");
    assert_eq!(pauses, [20, 25]);
}

/// A jump over idle steps must end at each frame, because the buttons change there.
#[test]
fn a_halted_cpu_has_the_same_frames() {
    const HALT: u32 = 0x7000_0000;
    const START_CLOCK: [u32; 4] = [
        0x3C08_BC60, // lui t0, 0xBC60
        0x2409_0001, // li t1, 1
        0xAD09_000C, // sw t1, 0xC(t0), the divisor
        0xAD09_0008, // sw t1, 8(t0), the multiplier
    ];
    let mut rom = [0; 0x1000];
    let code = START_CLOCK.into_iter().chain([HALT]);
    for (bytes, word) in rom.as_chunks_mut().0.iter_mut().zip(code) {
        *bytes = word.to_le_bytes();
    }
    let mut machine = machine_with(&rom);
    machine.check_events(false);
    let mut times = Vec::new();
    let result = boot::run(
        &mut machine,
        0..5000,
        |step| step + 2220,
        |machine, _| {
            times.push(machine.bus.read32(PhysAddr(0x1C60_0000)).unwrap());
            Ok(ControlFlow::Continue(()))
        },
    );
    assert_eq!(result.unwrap(), "5000 steps, the CPU is at 0xbfc00014");
    // The clock counts at 48 MHz, and the CPU at 222 MHz.
    assert_eq!(times, [479, 959, 1080]);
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
