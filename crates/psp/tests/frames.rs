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

/// The host that works for these times. The result is the time at the end of each frame.
fn ends(work: &[Duration]) -> Vec<Duration> {
    let mut pace = Pace::default();
    let mut now = Duration::ZERO;
    let end_of_frame = |time: &Duration| {
        now += *time;
        now += pace.delay(now);
        now
    };
    work.iter().map(end_of_frame).collect()
}

const FAST: Duration = Duration::from_millis(5);

#[test]
fn the_time_of_one_slow_frame_comes_back() {
    let slow = Duration::from_millis(40);
    let ends = ends(&[FAST, slow, FAST, FAST, FAST]);
    assert_eq!(ends[1], FRAME + slow);
    assert_eq!(ends[2..], [FRAME + slow + FAST, FRAME * 4, FRAME * 5]);
}

/// Without the limit, the frames after them are too fast for a long time.
#[test]
fn many_slow_frames_give_only_50_ms_back() {
    let slow = Duration::from_millis(20);
    let mut work = vec![slow; 100];
    work.extend([FAST; 10]);
    let ends = ends(&work);
    let most = Duration::from_millis(50);
    assert_eq!(ends[99], slow * 100);
    assert_eq!(ends[109] + most, slow * 100 + FRAME * 10);
}

#[test]
fn a_long_pause_gives_only_50_ms_back() {
    let pause = Duration::from_secs(3);
    let mut work = vec![pause];
    work.extend([FAST; 5]);
    let ends = ends(&work);
    let fast = [1, 2, 3, 4].map(|frame| pause + FAST * frame);
    assert_eq!(ends[1..5], fast);
    assert_eq!(ends[5] + Duration::from_millis(50), pause + FRAME * 5);
}

/// The window was not ready for 400 ms, and one complete frame waited for it. The host then gets the
/// same number of early frames as without this wait, and not one more.
#[test]
fn a_frame_that_waited_is_a_part_of_the_time_that_comes_back() {
    let early_frames = |waited| {
        let mut pace = Pace::default();
        let mut now = Duration::from_millis(400);
        assert_eq!(pace.delay_after_wait(now, waited), Duration::ZERO);
        let delays = (1..10).map(|_| {
            now += Duration::from_millis(1);
            let delay = pace.delay(now);
            now += delay;
            delay
        });
        delays.take_while(Duration::is_zero).count()
    };
    let without = early_frames(Duration::ZERO);
    assert_eq!(early_frames(Duration::from_millis(390)) + 1, without);
}
