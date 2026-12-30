use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    buttons::{Button, Stick},
    cpu::StopCause,
    disc::{Disc, SECTOR_SIZE, SectorError},
    fault::Fault,
    graphics_engine::{
        GraphicsEngine,
        renderer::{Draw, Renderer},
        state::State,
    },
    kirk::keys::Keys,
    machine::Machine,
    memory::Memory,
    memory_stick::{self, Storage, StorageError},
    nand::{IMAGE_SIZE, NandImage},
    processor::Processor,
    saved_state::Section,
    scanout::Framebuffer,
    screen::{HEIGHT, WIDTH},
    syscon::KeptState,
};
use std::ops::Range;

const T0: u32 = 8;
const T1: u32 = 9;
const KEYS: &str = "kirk1 = 11111111111111111111111111111111";
const IDLE: u32 = 0x1000_FFFF;

fn lui(target: u32, value: u32) -> u32 {
    0x3C00_0000 | target << 16 | value
}

fn ori(target: u32, value: u32) -> u32 {
    0x3400_0000 | target << 21 | target << 16 | value
}

fn sw(source: u32, offset: u32, base: u32) -> u32 {
    0xAC00_0000 | base << 21 | source << 16 | offset
}

/// Write a value to a physical address through the segment without cache.
fn store(at: u32, value: u32) -> [u32; 5] {
    [
        // The CPU extends the sign of the offset.
        lui(T0, 0xA000 | (at + 0x8000) >> 16),
        lui(T1, value >> 16),
        ori(T1, value & 0xFFFF),
        sw(T1, at & 0xFFFF, T0),
        0,
    ]
}

/// A machine with a boot ROM that does these writes and then waits.
fn machine(writes: &[(u32, u32)]) -> Machine {
    machine_with(GraphicsEngine::default(), writes)
}

fn machine_with(graphics_engine: GraphicsEngine, writes: &[(u32, u32)]) -> Machine {
    let mut code: Vec<u32> = writes
        .iter()
        .flat_map(|&(at, value)| store(at, value))
        .collect();
    code.extend([IDLE, 0]);
    let mut rom = [0; 0x1000];
    for (bytes, instruction) in rom.as_chunks_mut().0.iter_mut().zip(code) {
        *bytes = instruction.to_le_bytes();
    }
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    Machine::new(rom, nand, Keys::parse(KEYS).unwrap(), graphics_engine)
}

#[test]
fn the_two_dma_controllers_have_their_own_registers() {
    let mut machine = machine(&[(0x1C90_0030, 1), (0x1CA0_0030, 0), (0x1CA0_0104, 5)]);
    run(&mut machine, 16);
}

fn run(machine: &mut Machine, steps: usize) {
    for _ in 0..steps {
        machine.step().unwrap();
    }
}

#[test]
fn each_device_has_its_address() {
    let mut machine = machine(&[]);
    let registers = [
        0x1C00_0050, // memory protection
        0x1C10_0040, // system registers
        0x1C20_0004, // clock ratio
        0x1C30_0008, // interrupt controller
        0x1C50_0004, // system timers
        0x1C60_0000, // clock
        0x1C80_0004, // interrupts of the DMA copy
        0x1C80_0100, // scanout
        0x1C80_0150, // color conversion
        0x1C80_0190, // DMA channel 2
        0x1C80_01B0, // DMA channel 3
        0x1C80_01C0, // DMA copy
        0x1C90_0030, // DMA controller
        0x1D00_0020, // memory controller
        0x1D10_1004, // NAND
        0x1D30_003C, // interface 1 of the Memory Stick controller
        0x1D40_0008, // graphics engine
        0x1D50_0010, // graphics memory
        0x1D60_0044, // ATA controller
        0x1DE0_001C, // KIRK
        0x1DF0_001C, // UMD controller
        0x1E00_0000, // audio
        0x1E14_0000, // LCD controller
        0x1E20_0000, // I2C
        0x1E24_0004, // GPIO
        0x1E30_0004, // PWM
        0x1E50_0018, // UART of the remote control
        0x1E58_000C, // syscon port
        0x1E74_0004, // display timer
        0x1FF0_0000, // NAND buffer
    ];
    for at in registers {
        assert!(machine.bus.read32(PhysAddr(at)).is_ok(), "{at:#x}");
    }
}

#[test]
fn the_memory_stick_controller_has_its_address() {
    let mut machine = machine(&[]);
    let at = PhysAddr(0x1D20_003C);
    // Bit 14 is serial mode.
    assert_eq!(machine.bus.read16(at), Ok(0x4000));
    assert_eq!(machine.bus.write32(PhysAddr(0x1D20_0040), 0), Ok(()));
}

#[test]
fn the_ata_drive_has_its_address() {
    let mut machine = machine(&[]);
    assert_eq!(machine.bus.read8(PhysAddr(0x1D70_000E)), Ok(0));
}

#[test]
fn time_moves_forward_with_each_step() {
    let mut machine = machine(&[(0x1C60_000C, 1), (0x1C60_0008, 48)]);
    run(&mut machine, 10 + 2220);
    assert_eq!(machine.bus.read32(PhysAddr(0x1C60_0000)), Ok(10));
}

/// The start of an output in audio.prx 1.50. See docs/hardware/dma-controller.md
#[test]
fn the_dma_controller_sends_words_to_the_audio_output() {
    const WORDS: u32 = 30;
    let mut machine = machine(&[
        (0x1E00_0038, 0x80),
        (0x1E00_0008, 7),
        (0x1E00_0004, 1),
        (0x1C90_0030, 1),
        (0x1C90_0100, 0x0800_0000),
        (0x1C90_0104, 0x1E00_0060),
        (0x1C90_010C, 0x8448_9000 | WORDS),
        (0x1C90_0110, 0x0100_C941),
    ]);
    // The queue holds 24 words, so the other words wait for the output.
    run(&mut machine, 100);
    let read = |machine: &mut Machine, at| machine.bus.read32(PhysAddr(at)).unwrap();
    assert_eq!(read(&mut machine, 0x1C90_010C) & 0xFFF, WORDS - 24);
    assert_eq!(read(&mut machine, 0x1C90_0004), 0);
    run(&mut machine, 6 * 5035);
    assert_eq!(read(&mut machine, 0x1C90_0004), 1);
    assert_eq!(read(&mut machine, 0x1C30_0004), 1 << 22);
}

/// An empty Memory Stick, because these tests use only its registers.
struct EmptyStorage;

impl Storage for EmptyStorage {
    fn sector_count(&self) -> u32 {
        0
    }

    fn read_sector(&mut self, _: u32, _: &mut memory_stick::Sector) -> Result<(), StorageError> {
        Err(StorageError)
    }
}

/// The machine starts DMA channel 0, and then the controller of the stick starts a packet.
/// See docs/hardware/memory-stick.md#dma
fn run_packet(channel: [u32; 4], packet: u32) -> Machine {
    const CONTROLLER: u32 = 0x1D20_0000;
    let [source, destination, control, configuration] = channel;
    let mut machine = machine(&[
        (0x0800_0000, 0x1111_1111),
        (0x0800_0004, 0x2222_2222),
        (0x1C90_0030, 1),
        (0x1C90_0100, source),
        (0x1C90_0104, destination),
        (0x1C90_010C, control),
        (0x1C90_0110, configuration),
    ]);
    machine.insert_memory_stick(memory_stick::Stick::new(Box::new(EmptyStorage)));
    run(&mut machine, 40);
    // The driver clears the changes, and syscon starts the power of the stick.
    let bus = &mut machine.bus;
    for (at, value) in [
        (0x1C10_0080, 0x0600),
        (0x1E24_0000, 1 << 3),
        (0x1E58_0008, 0x4C03),
        (0x1E58_0008, 0x01AF),
        (0x1E58_0004, 6),
        (0x1E24_0008, 1 << 3),
    ] {
        bus.write32(PhysAddr(at), value).unwrap();
    }
    bus.write16(PhysAddr(CONTROLLER + 0x3C), 0x6017).unwrap();
    let request = 0x1_0000 | 1 << (packet >> 12);
    bus.write32(PhysAddr(CONTROLLER + 0x40), request).unwrap();
    bus.write16(PhysAddr(CONTROLLER + 0x30), packet as u16)
        .unwrap();
    run(&mut machine, 5);
    machine
}

/// Both interrupts are there: the DMA controller, and the end of the packet.
const PACKET_AND_DMA_ENDED: u64 = 1 << 22 | 1 << 7;

#[test]
fn the_dma_controller_takes_words_from_the_memory_stick() {
    let channel = [0x1D20_0034, 0x0800_0000, 0x8848_9002, 0x0100_D003];
    let mut machine = run_packet(channel, 0x7001);
    // The interrupt register of a new stick has bit 7.
    assert_eq!(machine.bus.read32(PhysAddr(0x0800_0000)), Ok(0x80));
    assert_eq!(machine.bus.read32(PhysAddr(0x0800_0004)), Ok(0));
    assert_eq!(machine.bus.interrupts(), PACKET_AND_DMA_ENDED);
}

#[test]
fn the_dma_controller_sends_words_to_the_memory_stick() {
    let channel = [0x0800_0000, 0x1D20_0034, 0x8448_9002, 0x0100_C841];
    let machine = run_packet(channel, 0x8004);
    assert_eq!(machine.bus.interrupts(), PACKET_AND_DMA_ENDED);
}

/// See docs/design.md#events
#[test]
fn the_words_for_the_audio_move_in_the_same_step_with_events() {
    let [with_steps, with_events] = [true, false].map(|checks_events| {
        let mut machine = machine(&[
            (0x1C30_0008, 1 << 22),
            (0x1E00_0038, 0x80),
            (0x1E00_0008, 7),
            (0x1E00_0004, 1),
            (0x1C90_0030, 1),
            (0x1C90_0100, 0x0800_0000),
            (0x1C90_0104, 0x1E00_0060),
            (0x1C90_010C, 0x8448_9000 | 30),
            (0x1C90_0110, 0x0100_C941),
        ]);
        machine.bus.check_events(checks_events);
        (0..100_000)
            .find(|_| {
                machine.step().unwrap();
                machine.is_interrupt_active()
            })
            .expect("the DMA controller must end")
    });
    assert_eq!(with_events, with_steps);
    assert!((5 * 5034..7 * 5035).contains(&with_steps));
}

/// A write to memory is not an access to a device, but the line must change.
#[test]
fn the_end_of_a_transfer_to_memory_gives_an_interrupt() {
    let mut machine = machine(&[
        (0x1E00_0038, 0x80),
        (0x1E00_0008, 7),
        (0x1E00_0004, 1),
        (0x1C90_0030, 1),
        (0x1C90_0100, 0x0800_0000),
        (0x1C90_0104, 0x0800_0100),
        (0x1C90_010C, 0x8448_9001),
        (0x1C90_0110, 0x0100_C941),
    ]);
    run(&mut machine, 100);
    assert_eq!(machine.bus.interrupts(), 1 << 22);
}

#[test]
fn an_interrupt_of_a_device_gets_to_the_cpu() {
    let mut machine = machine(&[
        (0x1C30_0008, 1 << 19),
        (0x1C60_0004, 1),
        (0x1C60_000C, 1),
        (0x1C60_0008, 48),
    ]);
    run(&mut machine, 20);
    assert!(!machine.is_interrupt_active());
    run(&mut machine, 230);
    assert!(machine.is_interrupt_active());
}

#[test]
fn a_cpu_reset_starts_the_program_in_the_shared_ram() {
    const SHARED_RAM: u32 = 0x1FD0_0000;
    let mut machine = machine(&[
        (SHARED_RAM, IDLE),
        (SHARED_RAM + 4, 0),
        (0x1C10_004C, 1 << 1),
    ]);
    machine.cpu.set_register(29, 0x8001_3F00);
    machine.bus.write32(PhysAddr(0x0001_3F00), 1).unwrap();
    run(&mut machine, 14);
    assert_eq!(machine.cpu.pc(), VirtAddr(0xBFC0_0000));
    assert_eq!(machine.bus.read32(PhysAddr(0x1FC0_0000)), Ok(IDLE));
    // The cIPL of ARK-4 needs the stack. See docs/hardware/cpu.md#reset
    assert_eq!(machine.cpu.register(29), 0x8001_3F00);
    assert_eq!(machine.bus.read32(PhysAddr(0x0001_3F00)), Ok(1));
}

#[test]
fn a_stop_gives_the_address_of_the_instruction() {
    let mut machine = machine(&[(0x1CF0_0000, 1)]);
    run(&mut machine, 3);
    let stop = machine.step().unwrap_err();
    assert_eq!(stop.pc, VirtAddr(0xBFC0_000C));
    let fault = Fault::Unmapped(PhysAddr(0x1CF0_0000));
    assert!(stop.to_string().contains(&fault.to_string()));
}

#[test]
fn the_screen_shows_the_framebuffer() {
    const RED: u32 = 0x0000_00FF;
    let mut machine = machine(&[
        (0x0400_0000, RED),
        (0x1C80_0100, 0x0400_0000),
        (0x1C80_0104, 0),
        (0x1C80_0108, 480),
        (0x1C80_010C, 512),
        (0x1C80_0110, 1),
    ]);
    assert_eq!(machine.picture(), Ok(None));
    run(&mut machine, 30);
    let picture = machine.picture().unwrap().unwrap();
    assert_eq!(picture.len(), WIDTH * HEIGHT * 3);
    assert_eq!(picture[..6], [0xFF, 0, 0, 0, 0, 0]);
}

#[test]
fn the_vertical_blank_gets_to_the_cpu() {
    let mut machine = machine(&[
        (0x1C30_0008, 1 << 30),
        (0x1E14_0010, 0),
        (0x1E14_0014, 0),
        (0x1E14_0018, 0),
        (0x1E14_001C, 8),
        (0x1E14_0020, 0),
        (0x1E14_0024, 0),
        (0x1E14_0028, 1),
        (0x1E14_002C, 2),
        (0x1E14_0000, 3),
    ]);
    // Two lines of 8 pixels are 395 cycles.
    run(&mut machine, 50 + 300);
    assert!(!machine.is_interrupt_active());
    run(&mut machine, 100);
    assert!(machine.is_interrupt_active());
}

/// The program switches the right speaker on, but not the left one.
#[test]
fn the_machine_gives_the_levels_of_the_speakers() {
    let writes = [(5, 0), (26, 0x088), (37, 0x150), (41, 0x16E)].map(|(register, value)| {
        [
            (0x1E20_0008, 2),
            (0x1E20_000C, 0x34),
            (0x1E20_000C, register << 1 | value >> 8),
            (0x1E20_000C, value & 0xFF),
            (0x1E20_0004, 0x87),
        ]
    });
    let mut machine = machine(writes.as_flattened());
    assert_eq!(machine.sound_levels(), [None; 2]);
    run(&mut machine, 5 * writes.as_flattened().len());
    assert_eq!(machine.sound_levels(), [None, Some(0x6E)]);
}

#[test]
fn the_machine_gives_the_debug_text() {
    let mut machine = machine(&[(0x1E4C_0030, 0x301), (0x1E4C_0000, 0x41)]);
    run(&mut machine, 10);
    assert_eq!(machine.take_debug_text(), b"A");
}

/// All version values are from one board. See docs/hardware/sysreg.md#memory-size-and-version
#[test]
fn the_chip_version_is_from_the_board_ta_079_v1() {
    let version = machine(&[]).bus.read32(PhysAddr(0x1C10_0040));
    assert_eq!(version, Ok(0x1400_0001));
}

/// Both CPUs start at the reset vector, so both run this program.
#[test]
fn the_media_engine_can_interrupt_the_main_cpu() {
    let mut machine = machine(&[(0x1C30_0008, 1 << 31), (0x1C10_0050, 1), (0x1C10_0044, 1)]);
    run(&mut machine, 15);
    assert!(!machine.is_interrupt_active());
    run(&mut machine, 15);
    assert!(machine.is_interrupt_active());
}

/// The main CPU has graphics memory at this address, and the Media Engine has nothing.
#[test]
fn a_fault_of_the_media_engine_stops_the_machine() {
    let mut machine = machine(&[(0x1C10_0050, 1), (0x0400_8000, 1)]);
    let stop = (0..30).find_map(|_| machine.step().err()).unwrap();
    assert_eq!(stop.processor, Processor::MediaEngine);
}

/// For the main CPU, these addresses are graphics memory.
#[test]
fn the_machine_gives_the_warnings_of_the_media_engine() {
    let mut machine = machine(&[
        (0x1C10_0050, 1),
        (0x040F_F010, 0x4000_0000),
        (0x040F_F008, 0x1D),
    ]);
    assert_eq!(machine.warnings(), []);
    run(&mut machine, 30);
    let warnings = machine.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!((warnings[0].device, warnings[0].count), ("VME DMA", 1));
}

/// A display list that draws one point. The graphics engine starts it.
const DRAW_A_POINT: [(u32, u32); 7] = [
    (0x0800_1000, 0x1008_0000), // the high bits of the addresses
    (0x0800_1004, 0x0100_2000), // the vertices
    (0x0800_1008, 0x1280_0100), // through mode, positions of 16 bits
    (0x0800_100C, 0x0400_0001), // draw
    (0x0800_1010, 0x0C00_0000), // end
    (0x1D40_0108, 0x0800_1000),
    (0x1D40_0100, 1),
];

/// Paints the first pixel of the graphics memory red.
struct RedPixel;

impl Renderer for RedPixel {
    fn draw(&mut self, _: &Draw<'_>, _: &State, memory: &mut Memory) -> Result<(), Fault> {
        memory.write(PhysAddr(0x0400_0000), [0xFF, 0, 0, 0])
    }

    fn write_back(&mut self, _: &Range<u64>, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}

#[test]
fn the_renderer_of_the_program_draws() {
    let engine = GraphicsEngine::with_renderer(Box::new(RedPixel));
    let mut machine = machine_with(engine, &DRAW_A_POINT);
    run(&mut machine, 40);
    let pixel = machine.bus.read32(PhysAddr(0x0400_0000));
    assert_eq!(pixel, Ok(0x0000_00FF));
}

/// Draws nothing, and shows each picture.
struct Screen;

impl Renderer for Screen {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(true)
    }
}

#[test]
fn the_renderer_shows_the_picture_of_the_scanout() {
    // The buffer of the draw has 480 x 272 pixels of 32 bits, and a line has 512.
    let list = [
        0x1008_0000,
        0x0100_2000,
        0x1280_0100,
        0x9D04_0200,
        0xD200_0003,
        0xD504_3DDF,
        0x0400_0001,
        0x0C00_0000,
    ];
    let list = (0x0800_1000..).step_by(4).zip(list);
    let start = [(0x1D40_0108, 0x0800_1000), (0x1D40_0100, 1)];
    let settings: Vec<_> = list.chain(start).collect();
    let scanout = [
        (0x1C80_0100, 0x0400_0000),
        (0x1C80_0104, 3),
        (0x1C80_0108, 480),
        (0x1C80_010C, 512),
    ];
    for (config, expected) in [(0, false), (1, true)] {
        let engine = GraphicsEngine::with_renderer(Box::new(Screen));
        let writes = [&settings[..], &scanout, &[(0x1C80_0110, config)]].concat();
        let mut machine = machine_with(engine, &writes);
        assert_eq!(machine.show_picture(), Ok(false), "before the draw");
        run(&mut machine, 90);
        assert_eq!(machine.show_picture(), Ok(expected), "{config}");
    }
}

#[test]
fn a_draw_without_a_renderer_stops_the_machine() {
    let mut machine = machine(&DRAW_A_POINT);
    let stop = (0..40).find_map(|_| machine.step().err()).unwrap();
    assert!(stop.to_string().contains("the draw command"), "{stop}");
}

/// A machine that sends one command without data to syscon.
fn ask_syscon(command: u32) -> Machine {
    machine(&[
        (0x1E24_0000, 1 << 3), // pin 3 is an output
        (0x1E58_0008, command << 8 | 2),
        (0x1E58_0008, (0xFD - command) << 8 | 0xFF), // the checksum
        (0x1E58_0004, 6),
        (0x1E24_0008, 1 << 3),
    ])
}

fn syscon_answer<const N: usize>(machine: &mut Machine) -> [u32; N] {
    run(machine, 25);
    std::array::from_fn(|_| machine.bus.read32(PhysAddr(0x1E58_0008)).unwrap())
}

#[test]
fn syscon_gets_the_buttons_of_the_machine() {
    let mut machine = ask_syscon(0x07);
    machine.set_buttons([Button::Cross].into_iter().collect());
    assert_eq!(syscon_answer(&mut machine), [0x0007, 0x82BF]);
}

/// The part of the present half second. See docs/formats/syscon-state.md
fn cycles(mut state: KeptState) -> [u8; 4] {
    let mut section = Section::save("syscon");
    section.value(&mut state).unwrap();
    section.into_bytes()[4..8].try_into().unwrap()
}

/// The bus has cycles that the devices did not get yet.
#[test]
fn the_kept_state_of_syscon_has_each_cycle() {
    let mut machine = machine(&[]);
    machine.check_events(false);
    run(&mut machine, 1000);
    let kept = machine.syscon_state();
    assert_eq!(cycles(kept.clone()), 1000_u32.to_le_bytes());

    let mut next = self::machine(&[]);
    next.set_syscon_state(&kept);
    run(&mut next, 10);
    assert_eq!(cycles(next.syscon_state()), 1010_u32.to_le_bytes());
}

#[test]
fn syscon_gets_the_stick_of_the_machine() {
    let mut machine = ask_syscon(0x08);
    machine.set_stick(Stick { x: 0x12, y: 0x34 });
    let expected = [0x0009, 0x82FF, 0x7F0F, 0x0212];
    assert_eq!(syscon_answer(&mut machine), expected);
}

/// See docs/hardware/memory-stick.md#interrupts
#[test]
fn a_memory_stick_gives_an_interrupt_for_each_change() {
    const STATE: PhysAddr = PhysAddr(0x1C10_0080);
    let mut machine = machine(&[(0x1C30_0018, 1 << 28 | 1 << 29)]);
    machine.check_events(false);
    run(&mut machine, 30);
    assert!(!machine.is_interrupt_active());
    assert_eq!(machine.bus.read32(STATE), Ok(0));

    machine.insert_memory_stick(memory_stick::Stick::new(Box::new(EmptyStorage)));
    run(&mut machine, 1);
    assert_eq!(machine.bus.read32(STATE), Ok(0x0300));
    assert!(machine.is_interrupt_active());
    machine.bus.write32(STATE, 0x0600).unwrap();
    run(&mut machine, 1);
    assert!(!machine.is_interrupt_active());

    machine.remove_memory_stick();
    run(&mut machine, 1);
    assert_eq!(machine.bus.read32(STATE), Ok(0x0400));
    assert!(machine.is_interrupt_active());
}

struct TestDisc;

impl Disc for TestDisc {
    fn sector_count(&self) -> u32 {
        1
    }

    fn read_sector(&mut self, _: u32, bytes: &mut [u8; SECTOR_SIZE]) -> Result<(), SectorError> {
        bytes.fill(0);
        Ok(())
    }
}

const DISC_PIN: u32 = 1 << 26;
const DISC_POWER: u32 = 1 << 25;
const PIN_OUTPUT: PhysAddr = PhysAddr(0x1E24_0000);
const PIN_SET: PhysAddr = PhysAddr(0x1E24_0008);
const PIN_CLEAR: PhysAddr = PhysAddr(0x1E24_000C);
const PINS: PhysAddr = PhysAddr(0x1E24_0004);
const PIN_FALLING: u32 = 0x1E24_0014;
const PIN_RISING: u32 = 0x1E24_0018;
const PIN_INTERRUPT: u32 = 0x1E24_001C;
const PIN_INPUT: u32 = 0x1E24_0040;

/// See docs/hardware/umd.md#no-disc
#[test]
fn a_disc_changes_its_pin_and_makes_the_drive_ready() {
    let mut machine = machine(&[
        (PIN_INPUT, DISC_PIN),
        (PIN_RISING, DISC_PIN),
        (PIN_INTERRUPT, DISC_PIN),
        (0x1C30_0008, 1 << 4),
    ]);
    run(&mut machine, 30);
    assert_eq!(machine.bus.read32(PINS), Ok(0));
    assert!(!machine.is_interrupt_active());

    machine.insert_disc(Box::new(TestDisc));
    run(&mut machine, 1);
    assert_eq!(machine.bus.read32(PINS), Ok(DISC_PIN));
    assert!(machine.is_interrupt_active());

    assert_eq!(test_unit_ready(&mut machine), 0x41);
    machine.bus.write32(PIN_OUTPUT, DISC_POWER).unwrap();
    machine.bus.write32(PIN_SET, DISC_POWER).unwrap();
    assert_eq!(test_unit_ready(&mut machine), 0x40);
    machine.bus.write32(PIN_CLEAR, DISC_POWER).unwrap();
    assert_eq!(test_unit_ready(&mut machine), 0x41);
}

/// See docs/hardware/umd.md#removal
#[test]
fn a_removal_of_the_disc_gives_an_interrupt_at_the_falling_edge() {
    let mut machine = machine(&[
        (PIN_INPUT, DISC_PIN),
        (PIN_FALLING, DISC_PIN),
        (PIN_INTERRUPT, DISC_PIN),
        (0x1C30_0008, 1 << 4),
        (PIN_OUTPUT.0, DISC_POWER),
        (PIN_SET.0, DISC_POWER),
    ]);
    machine.check_events(false);
    machine.insert_disc(Box::new(TestDisc));
    run(&mut machine, 40);
    assert!(!machine.is_interrupt_active());
    assert_eq!(test_unit_ready(&mut machine), 0x40);

    machine.remove_disc();
    run(&mut machine, 1);
    assert_eq!(machine.bus.read32(PINS).map(|pins| pins & DISC_PIN), Ok(0));
    assert!(machine.is_interrupt_active());
    assert_eq!(test_unit_ready(&mut machine), 0x41);
}

/// Sends the packet and gives the status of the drive.
fn test_unit_ready(machine: &mut Machine) -> u8 {
    machine.bus.write8(PhysAddr(0x1D70_0007), 0xA0).unwrap();
    for _ in 0..6 {
        machine.bus.write16(PhysAddr(0x1D70_0000), 0).unwrap();
    }
    machine.bus.read8(PhysAddr(0x1D70_0007)).unwrap()
}

/// The local RAM starts at 0. The main CPU sees no memory there. See docs/hardware/dma.md#channel-2
#[test]
fn channel_2_writes_to_the_addresses_of_the_media_engine() {
    for to in [0x0004_A000, 0x0800_2000] {
        let mut machine = machine(&channel_2(to));
        machine.bus.write32(PhysAddr(0x0800_1000), 0x1234).unwrap();
        run(&mut machine, 30);
        let mut view = machine.media_engine.view(&mut machine.bus);
        assert_eq!(view.read32(PhysAddr(to)), Ok(0x1234), "{to:#x}");
    }
}

#[test]
fn channel_2_does_not_write_to_the_graphics_memory() {
    let mut machine = machine(&channel_2(0x0400_0000));
    let stop = (0..30).find_map(|_| machine.step().err()).unwrap();
    let fault = Fault::Unmapped(PhysAddr(0x0400_0000));
    assert_eq!(stop.cause, StopCause::Fault(fault));
}

fn channel_2(to: u32) -> [(u32, u32); 5] {
    [
        (0x1C80_0180, 0x0800_1000),
        (0x1C80_0184, to),
        (0x1C80_0188, 0),
        (0x1C80_018C, 0x8A90_9004),
        (0x1C80_0190, 0xC001),
    ]
}

/// The picture buffers have the addresses of the Media Engine. One of them is at the address of
/// the scratchpad. See docs/hardware/display.md#picture-buffers
#[test]
fn the_color_conversion_reads_the_memory_of_the_media_engine() {
    for buffers in [0x0000_F000, 0x0800_8000] {
        let mut machine = machine(&color_conversion(buffers));
        for index in 0..4 {
            let mut view = machine.media_engine.view(&mut machine.bus);
            let row = PhysAddr(buffers + index * 0x400);
            view.write32(row, 0x0403_0201).unwrap();
        }
        run(&mut machine, 80);
        let pixels = [0, 4, 8].map(|offset| machine.bus.read32(PhysAddr(0x0800_2000 + offset)));
        assert_eq!(pixels, [Ok(1), Ok(2), Ok(3)], "{buffers:#x}");
        assert_eq!(machine.bus.read32(PhysAddr(0x1C80_0004)), Ok(1 << 1));
    }
}

#[test]
fn the_color_conversion_does_not_read_a_place_without_memory() {
    let mut machine = machine(&color_conversion(0x0020_0000));
    let stop = (0..80).find_map(|_| machine.step().err()).unwrap();
    let fault = Fault::Unmapped(PhysAddr(0x0020_0000));
    assert_eq!(stop.cause, StopCause::Fault(fault));
}

/// Only red has a factor, and it shows the brightness of a picture with one macroblock.
fn color_conversion(buffers: u32) -> Vec<(u32, u32)> {
    const BLOCK: u32 = 0x1C80_0120;
    const USER: u32 = 1 << 30;
    let addresses = (0..8).map(|index| (BLOCK + index * 4, USER | (buffers + index * 0x400)));
    let settings = [
        (BLOCK + 0x20, 1 << 16 | 1 << 8),
        (BLOCK + 0x24, 0x0800_2000),
        (BLOCK + 0x2C, 16 << 8),
        (BLOCK + 0x30, 128),
        (BLOCK + 0x3C, 0x100),
        (BLOCK + 0x40, 0xD),
    ];
    addresses.chain(settings).collect()
}
