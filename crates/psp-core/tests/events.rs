//! The bus gives the cycles to the devices only at events. The result must be the same as
//! with single steps. See docs/design.md#events

use psp_core::{
    access::Access, address::PhysAddr, audio::Audio, bus::Bus, clock::Clock, device::Device,
    lcd_controller::LcdController, memory::Memory, system_timers::SystemTimers,
};

const COUNT: u32 = 0x1C60_0000;
const ALARM: u32 = 0x1C60_0004;
const CLOCK_DIVISOR: u32 = 0x1C60_0008;
const CLOCK_MULTIPLIER: u32 = 0x1C60_000C;
const CLOCK_LINE: u64 = 1 << 19;

const TIMERS: u32 = 0x1C50_0000;
const TIMER_SIZE: u32 = 0x10;
const REMAINING: u32 = 4;
const MULTIPLIER: u32 = 8;
const DIVISOR: u32 = 0xC;
/// Reset, count and send interrupts.
const START: u32 = 1 << 31 | 1 << 23 | 1 << 22;
const TIMER_LINES: [u64; 2] = [1 << 15, 1 << 16];

const LCD: u32 = 0x1E14_0000;
const LCD_ON: u32 = 3;
const LCD_POSITION: [u32; 2] = [LCD + 0x30, LCD + 0x34];
const BLANK_LINE: u64 = 1 << 30;

const AUDIO: u32 = 0x1E00_0000;
const AUDIO_RUN: u32 = AUDIO + 0x04;
const AUDIO_DMA_REQUEST: u32 = AUDIO + 0x08;
const AUDIO_CLEAR: u32 = AUDIO + 0x20;
const AUDIO_ENABLE: u32 = AUDIO + 0x24;
const AUDIO_QUEUE_STATE: u32 = AUDIO + 0x28;
const AUDIO_RATE: u32 = AUDIO + 0x38;
const AUDIO_QUEUE: u32 = AUDIO + 0x60;
const AUDIO_LINE: u64 = 1 << 10;

/// The first bus moves the devices in each cycle, and the second one at events.
struct Pair([Bus; 2]);

impl Pair {
    fn new() -> Self {
        Self([true, false].map(|checks_events| {
            let mut bus = Bus::new(Memory::new([0; 0x1000]));
            bus.check_events(checks_events);
            bus.attach(PhysAddr(COUNT), 0x14, Box::new(Clock::default()));
            bus.attach(PhysAddr(TIMERS), 0x140, Box::new(SystemTimers::default()));
            bus.attach(PhysAddr(LCD), 0x74, Box::new(LcdController::default()));
            bus.attach(PhysAddr(AUDIO), 0x100, Box::new(Audio::default()));
            bus
        }))
    }

    fn write(&mut self, at: u32, value: u32) {
        let [steps, events] = &mut self.0;
        let result = steps.write32(PhysAddr(at), value);
        assert_eq!(events.write32(PhysAddr(at), value), result);
        self.compare();
    }

    fn read(&mut self, at: u32) -> u32 {
        let [steps, events] = &mut self.0;
        let value = steps.read32(PhysAddr(at)).unwrap();
        assert_eq!(events.read32(PhysAddr(at)), Ok(value), "{at:#x}");
        self.compare();
        value
    }

    fn compare(&self) -> u64 {
        let [steps, events] = &self.0;
        let lines = steps.interrupts();
        assert_eq!(events.interrupts(), lines);
        lines
    }

    fn step(&mut self) -> u64 {
        for bus in &mut self.0 {
            bus.advance(1);
        }
        self.compare()
    }

    /// Gives all lines that were active in one of the cycles.
    fn run(&mut self, cycles: u32) -> u64 {
        (0..cycles).fold(0, |lines, _| lines | self.step())
    }

    /// Runs until these lines are active, and gives the number of cycles.
    fn cycles_until(&mut self, lines: u64) -> u32 {
        (1..100_000)
            .find(|_| self.step() & lines == lines)
            .expect("the lines must become active")
    }

    /// The clock counts microseconds, and the LCD has a picture of 4 lines with 3 pixels.
    fn started() -> Self {
        let mut pair = Self::new();
        pair.write(CLOCK_DIVISOR, 48);
        pair.write(CLOCK_MULTIPLIER, 1);
        for offset in (0x10..0x30).step_by(4) {
            pair.write(LCD + offset, 1);
        }
        pair.write(LCD + 0x1C, 3);
        pair.write(LCD + 0x2C, 4);
        pair
    }
}

#[test]
fn the_alarm_of_the_clock_comes_in_the_same_cycle() {
    let mut pair = Pair::started();
    pair.write(ALARM, 5);
    assert_eq!(pair.cycles_until(CLOCK_LINE), 5 * 222);
    pair.write(ALARM, 100);
    pair.run(1000);
    let count = pair.read(COUNT);
    pair.write(ALARM, count + 1);
    assert!(pair.cycles_until(CLOCK_LINE) <= 222);
}

#[test]
fn a_stopped_clock_has_no_alarm() {
    let mut pair = Pair::started();
    pair.write(ALARM, 2);
    pair.run(300);
    pair.write(CLOCK_MULTIPLIER, 0);
    assert_eq!(pair.run(2000), 0);
    assert_eq!(pair.read(COUNT), 1);
    pair.write(CLOCK_MULTIPLIER, 1);
    assert_eq!(pair.run(222), CLOCK_LINE);
}

#[test]
fn two_timers_can_expire_in_the_same_cycle() {
    let mut pair = Pair::started();
    pair.write(TIMERS, START | 47);
    pair.write(TIMERS + TIMER_SIZE, START | 47);
    assert_eq!(pair.cycles_until(TIMER_LINES[0]), 222);
    assert_eq!(pair.compare(), TIMER_LINES[0] | TIMER_LINES[1]);
    let control = pair.read(TIMERS);
    assert_eq!(control >> 24, 1);
    assert_eq!(pair.compare(), TIMER_LINES[1]);
}

#[test]
fn a_timer_can_expire_many_times_in_one_cycle() {
    let mut pair = Pair::started();
    pair.write(TIMERS + MULTIPLIER, 100);
    pair.write(TIMERS, START | 3);
    assert_eq!(pair.step(), TIMER_LINES[0]);
    assert_eq!(pair.read(TIMERS) >> 24, 5);
    pair.run(20);
    assert_eq!(pair.read(TIMERS) >> 24, 108);
}

#[test]
fn a_program_can_stop_and_continue_a_timer() {
    let mut pair = Pair::started();
    pair.write(TIMERS, START | 47);
    pair.run(100);
    pair.write(TIMERS, 1 << 22 | 47);
    let remaining = pair.read(TIMERS + REMAINING);
    assert_eq!(pair.run(500), 0);
    assert_eq!(pair.read(TIMERS + REMAINING), remaining);
    pair.write(TIMERS, 1 << 23 | 1 << 22 | 47);
    assert_eq!(pair.cycles_until(TIMER_LINES[0]), 122);
}

#[test]
fn the_vertical_blank_comes_in_the_same_cycle() {
    let mut pair = Pair::started();
    pair.write(LCD, LCD_ON);
    // 4 lines with 6 pixels, and each pixel has 24.67 cycles.
    assert_eq!(pair.cycles_until(BLANK_LINE), 592);
    for _ in 0..50 {
        pair.run(97);
        for at in LCD_POSITION {
            pair.read(at);
        }
    }
    pair.write(LCD, 0);
    assert_eq!(pair.run(1000), 0);
}

/// The position can be outside of a smaller picture.
#[test]
fn a_write_can_make_the_picture_smaller() {
    let mut pair = Pair::started();
    pair.write(LCD + 0x2C, 40);
    pair.write(LCD, LCD_ON);
    pair.run(4000);
    pair.write(LCD + 0x2C, 2);
    pair.write(LCD + 0x1C, 1);
    assert_eq!(pair.run(1000), BLANK_LINE);
}

/// Two words at 48000 Hz have 9250 cycles, and the output needs the third one after 13875.
#[test]
fn an_empty_audio_queue_gives_its_interrupt_in_the_same_cycle() {
    let mut pair = Pair::started();
    pair.write(AUDIO_RATE, 0x100);
    pair.write(AUDIO_ENABLE, 1);
    pair.write(AUDIO_QUEUE, 0);
    pair.write(AUDIO_QUEUE, 0);
    pair.write(AUDIO_RUN, 1);
    assert_eq!(pair.cycles_until(AUDIO_LINE), 13_875);
    // The output is off now. See docs/hardware/audio.md#end-of-the-data
    pair.write(AUDIO_CLEAR, 1);
    assert_eq!(pair.run(10_000), 0);
    pair.write(AUDIO_QUEUE, 0);
    pair.write(AUDIO_RUN, 1);
    assert_eq!(pair.cycles_until(AUDIO_LINE), 9250);
    pair.write(AUDIO_CLEAR, 1);
    assert_eq!(pair.run(10_000), 0);
}

#[test]
fn a_program_sees_the_space_in_the_audio_queue_in_the_same_cycle() {
    let mut pair = Pair::started();
    pair.write(AUDIO_RATE, 0x80);
    pair.write(AUDIO_DMA_REQUEST, 1);
    pair.write(AUDIO_RUN, 1);
    for _ in 0..24 {
        pair.write(AUDIO_QUEUE, 0);
    }
    for _ in 0..200 {
        pair.run(97);
        pair.read(AUDIO_QUEUE_STATE);
    }
}

/// Small numbers that are different in each call, and the same in each run.
struct Numbers(u32);

impl Numbers {
    fn next(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % limit
    }
}

#[test]
fn a_mix_of_writes_gives_the_same_lines() {
    let mut numbers = Numbers(0x1234_5678);
    let mut pair = Pair::started();
    let mut seen = 0;
    for _ in 0..3000 {
        let timer = TIMERS + numbers.next(4) * TIMER_SIZE;
        match numbers.next(10) {
            0 => pair.write(COUNT, numbers.next(4)),
            1 => pair.write(ALARM, numbers.next(6)),
            2 => pair.write(CLOCK_MULTIPLIER, numbers.next(300)),
            3 => pair.write(timer, (numbers.next(16) << 28) | numbers.next(200)),
            4 => pair.write(timer, START | numbers.next(200)),
            5 => pair.write(timer + MULTIPLIER, numbers.next(300)),
            6 => pair.write(timer + DIVISOR, 1 + numbers.next(9)),
            7 => pair.write(LCD + 0x10 + 4 * numbers.next(8), numbers.next(6)),
            8 => pair.write(LCD, numbers.next(4)),
            _ => {
                for at in [COUNT, timer, timer + REMAINING]
                    .iter()
                    .chain(&LCD_POSITION)
                {
                    pair.read(*at);
                }
            }
        }
        let cycles = numbers.next(150);
        seen |= pair.run(cycles);
    }
    let all = CLOCK_LINE | BLANK_LINE | 0b1111 << 15;
    assert_eq!(seen, all, "the test must use all lines");
}

#[test]
fn a_device_knows_its_next_event() {
    let mut memory = Memory::new([0; 0x1000]);
    let mut clock = Clock::default();
    assert_eq!(clock.cycles_to_event(), None);
    for (offset, value) in [(8, 48), (0xC, 1), (4, 10)] {
        clock.write(offset, value, &mut memory).unwrap();
    }
    clock.advance(100);
    assert_eq!(clock.cycles_to_event(), Some(2120));

    let mut timers = SystemTimers::default();
    assert_eq!(timers.cycles_to_event(), None);
    timers.write(0, START | 47, &mut memory).unwrap();
    assert_eq!(timers.cycles_to_event(), Some(222));

    let mut audio = Audio::default();
    assert_eq!(audio.cycles_to_event(), None);
    for (offset, value) in [(0x38, 0x100), (0x60, 0), (0x04, 1)] {
        audio.write(offset, value, &mut memory).unwrap();
    }
    // The queue becomes empty, and then the output needs one more word.
    assert_eq!(audio.cycles_to_event(), Some(2 * 4625));
    for _ in 0..23 {
        audio.write(0x60, 0, &mut memory).unwrap();
    }
    assert_eq!(audio.cycles_to_event(), Some(25 * 4625));
    // The output requests data when the full queue has space.
    audio.write(0x08, 1, &mut memory).unwrap();
    assert_eq!(audio.cycles_to_event(), Some(4625));

    let mut lcd = LcdController::default();
    assert_eq!(lcd.cycles_to_event(), None);
    for porch_or_sync in [0x10, 0x14, 0x18, 0x20, 0x24, 0x28] {
        lcd.write(porch_or_sync, 0, &mut memory).unwrap();
    }
    for (offset, value) in [(0x1C, 480), (0x2C, 272), (0, LCD_ON)] {
        lcd.write(offset, value, &mut memory).unwrap();
    }
    assert_eq!(lcd.cycles_to_event(), Some(480 * 222 / 9));
}
