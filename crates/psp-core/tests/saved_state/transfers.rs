//! The interrupts, the audio and the DMA.

use crate::device::{check, load, save, write};
use psp_core::{
    address::PhysAddr,
    audio::Audio,
    device::Device,
    dma_controller::{DmaController, SecondDmaController},
    dma_copy::{self, Channel, Interrupts},
    dma_to_media_engine,
    fault::Fault,
    interrupt_controller::InterruptController,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

/// The vertical blank ended, but the program did not clear it. Interrupt 20 is active now.
#[test]
fn the_interrupts_stay_active() {
    let mut interrupts = InterruptController::default();
    write(
        &mut interrupts,
        &[(0x08, 1 << 30 | 1 << 20), (0x18, 5), (0x28, 6)],
    );
    interrupts.set_lines(1 << 30);
    interrupts.set_lines(1 << 20);
    let loaded = load(InterruptController::default(), &save(&mut interrupts)).unwrap();
    assert!(loaded.is_active() && loaded.has_lines(1 << 20));
    check(0x30, InterruptController::default, interrupts);
}

/// Version 1 did not have the third bank, and each access to that bank was a fault.
#[test]
fn an_old_state_of_the_interrupts_has_no_third_mask() {
    let version_1 = SectionId {
        name: "interrupt controller",
        version: 1,
    };
    let mut file = StateFile::save();
    file.section(version_1, |section| {
        section.value(&mut (1u64 << 20))?;
        section.value(&mut (1u64 << 30))?;
        section.value(&mut (5u64 << 32 | 1 << 20))
    })
    .unwrap();
    let mut loaded = load(InterruptController::default(), &file.into_bytes().unwrap()).unwrap();
    assert!(loaded.is_active() && loaded.has_lines(1 << 20));
    let registers = [0x04, 0x08, 0x18, 0x28].map(|offset| loaded.read(offset).unwrap());
    assert_eq!(registers, [1 << 20 | 1 << 30, 1 << 20, 5, 0]);
}

/// A line that is already active does not give its interrupt again.
#[test]
fn an_old_line_is_not_a_new_interrupt() {
    let mut interrupts = InterruptController::default();
    write(&mut interrupts, &[(0x08, 1 << 30)]);
    interrupts.set_lines(1 << 30);
    write(&mut interrupts, &[(0x00, 1 << 30)]);
    let mut loaded = load(InterruptController::default(), &save(&mut interrupts)).unwrap();
    loaded.set_lines(1 << 30);
    assert!(!loaded.is_active());
}

/// The queue has some words, and the time is between two of them.
#[test]
fn the_audio_continues_in_the_same_word() {
    let mut audio = Audio::default();
    let settings = [
        (0x00, 1),
        (0x08, 1),
        (0x24, 1),
        (0x38, 0x80),
        (0x50, 0x8000),
    ];
    write(&mut audio, &settings);
    write(&mut audio, &[(0x60, 0); 24]);
    write(&mut audio, &[(0x04, 1)]);
    audio.advance(30_000);
    assert_ne!(audio.dma_requests(), 0);
    let loaded = load(Audio::default(), &save(&mut audio)).unwrap();
    assert_eq!(loaded.dma_requests(), audio.dma_requests());
    check(0x54, Audio::default, audio);
}

#[test]
fn output_1_continues_in_the_same_word() {
    let mut audio = Audio::default();
    let settings = [(0x08, 2), (0x38, 0x80), (0x40, 4), (0x44, 1), (0x50, 0x400)];
    write(&mut audio, &settings);
    write(&mut audio, &[(0x70, 0); 24]);
    write(&mut audio, &[(0x04, 2)]);
    audio.advance(30_000);
    let loaded = load(Audio::default(), &save(&mut audio)).unwrap();
    assert_eq!(loaded.dma_requests(), 1 << 6);
    assert_eq!(loaded.cycles_to_event(), audio.cycles_to_event());
    check(0x54, Audio::default, audio);
}

#[test]
fn the_interrupt_of_the_audio_stays_active() {
    let mut audio = Audio::default();
    write(
        &mut audio,
        &[(0x24, 1), (0x38, 0x100), (0x60, 0), (0x04, 1)],
    );
    audio.advance(10_000);
    assert_ne!(audio.interrupts(), 0);
    write(&mut audio, &[(0x04, 0)]);
    check(0x54, Audio::default, audio);
}

const RAM: u32 = 0;
const AUDIO_REQUEST: u32 = 1 << 5;
const WORDS: u32 = 0x0448_9000;
const INTERRUPT: u32 = 1 << 31;

/// Channel 2 has 3 words, and channel 0 did all its words.
fn dma_controller(memory: &Memory) -> DmaController {
    let mut dma = DmaController::default();
    write(&mut dma, &[(0x30, 1)]);
    for (channel, count) in [(0, 2), (2, 3)] {
        let base = 0x100 + channel * 0x20;
        let transfer = [
            (base, RAM),
            (base + 0x04, 0x1E00_0060),
            (base + 0x0C, INTERRUPT | WORDS | count),
            (base + 0x10, 0x0100_C941),
        ];
        write(&mut dma, &transfer);
    }
    for _ in 0..3 {
        dma.next(AUDIO_REQUEST, memory).unwrap().unwrap();
    }
    dma
}

#[test]
fn a_transfer_to_the_audio_continues_in_the_middle() {
    let mut memory = Memory::local_ram();
    for index in 0..8_u32 {
        let at = PhysAddr(RAM + 4 * index);
        memory.write(at, index.to_le_bytes()).unwrap();
    }
    let mut dma = dma_controller(&memory);
    assert_ne!(dma.interrupts(), 0);
    let mut loaded = load(DmaController::default(), &save(&mut dma)).unwrap();
    for _ in 0..3 {
        let expected = dma.next(AUDIO_REQUEST, &memory);
        assert_eq!(loaded.next(AUDIO_REQUEST, &memory), expected);
    }
    check(0x200, DmaController::default, dma);
}

#[test]
fn the_second_controller_keeps_its_registers() {
    let mut dma = SecondDmaController::default();
    write(&mut dma, &[(0x30, 1), (0x104, 6), (0x1F0, 1 << 18)]);
    check(0x200, SecondDmaController::default, dma);
}

/// The emulator then had a fault at each access, so no program changed a register.
#[test]
fn an_old_state_has_no_second_controller() {
    let mut dma = SecondDmaController::default();
    write(&mut dma, &[(0x30, 1)]);
    let old = StateFile::save().into_bytes().unwrap();
    let mut loaded = load(dma, &old).unwrap();
    assert_eq!(loaded.read(0x30), Ok(0));
}

/// The channel subtracts 1 from the number of words, so 0 must not get into it.
#[test]
fn a_running_channel_needs_words() {
    let mut dma = dma_controller(&Memory::local_ram());
    write(&mut dma, &[(0x14C, 0)]);
    let mut file = StateFile::save();
    let error = dma.state(&mut file).unwrap_err();
    assert!(matches!(error, StateError::Invalid { .. }), "{error}");
}

/// The channel and its interrupt registers have two slots.
struct Copy(Channel, Interrupts);

const INTERRUPT_REGISTERS: u32 = 0x14;

impl Copy {
    fn new() -> Self {
        let (channel, interrupts) = dma_copy::new();
        Self(channel, interrupts)
    }
}

impl Device for Copy {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset.checked_sub(INTERRUPT_REGISTERS) {
            Some(offset) => self.1.read(offset),
            None => self.0.read(offset),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        self.0.write(offset, value, memory)
    }

    fn interrupts(&self) -> u64 {
        self.0.interrupts()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.1.state(file)?;
        self.0.state(file)
    }
}

#[test]
fn a_complete_copy_stays_complete() {
    let mut copy = Copy::new();
    let registers = [(0x00, 0x100), (0x04, 0x200), (0x0C, 0x8C00_0004)];
    write(&mut copy, &registers);
    write(&mut copy, &[(0x10, 0xC001), (0x08, 0x300)]);
    assert_ne!(copy.interrupts(), 0);
    check(INTERRUPT_REGISTERS + 0x1C, Copy::new, copy);
}

#[test]
fn the_configuration_of_a_copy_is_in_the_state() {
    let (mut channel, _) = dma_copy::new();
    // The copy stops because the memory has no such address.
    let registers = [(0x00, 0xFF00_0000), (0x0C, 0x0C00_0001)];
    write(&mut channel, &registers);
    let memory = &mut Memory::local_ram();
    assert!(channel.write(0x10, 0xC001, memory).is_err());
    check(0x14, || dma_copy::new().0, channel);
}

#[test]
fn a_complete_copy_to_the_media_engine_stays_complete() {
    let new = || dma_to_media_engine::Channel::new(&mut dma_copy::new().1);
    let mut channel = new();
    let registers = [(0x00, 0x100), (0x04, 0x200), (0x0C, 0x8A90_9004)];
    write(&mut channel, &registers);
    write(&mut channel, &[(0x10, 0xC001), (0x08, 0x300)]);
    assert_ne!(channel.interrupts(), 0);
    check(0x14, new, channel);
}
