//! Makes a boot ROM, or the same program for the main RAM, in which both CPUs halt and count their interrupts in the main RAM.

const ROM: u32 = 0xBFC0_0000;
/// Only the main RAM has decoded code. See docs/design.md#decoded-code
pub const RAM: u32 = 0x8880_0000;
const MEDIA_ENGINE_CODE: usize = 0x400;
const MAIN_HANDLER: usize = 0x800;
const MEDIA_ENGINE_HANDLER: usize = 0xC00;

const T0: u32 = 8;
const T1: u32 = 9;
/// Counts the loops of the program.
const S0: u32 = 16;
const K0: u32 = 26;
/// The address for the next entry of the record.
const K1: u32 = 27;

const COUNT: u32 = 9;
const COMPARE: u32 = 11;
const STATUS: u32 = 12;
const CPU_ID: u32 = 22;
const EBASE: u32 = 25;

const HALT: u32 = 0x7000_0000;
const ERET: u32 = 0x4200_0018;

/// The interrupt switch, and the masks of the controller and of the CPU timer.
pub const SWITCH: u32 = 1;
pub const CONTROLLER: u32 = 1 << 10;
pub const TIMER: u32 = 1 << 15;

/// Where each CPU writes its record. One entry is the time of an interrupt.
pub const RECORDS: [u32; 2] = [0x0800_1000, 0x0800_2000];

/// What one CPU does.
#[derive(Clone, Copy, Default)]
pub struct Task<'a> {
    pub status: u32,
    /// The program does not halt, and waits in a loop.
    pub is_busy: bool,
    /// The timer gives an interrupt after this number of steps, and again in each handler.
    pub timer: u32,
    /// The instructions of the loop, before the `halt`. They cannot use the registers 8, 16, 26
    /// and 27.
    pub work: &'a [u32],
    /// The writes before the first `halt`.
    pub start: &'a [(u32, u32)],
    /// The writes in each interrupt.
    pub handler: &'a [(u32, u32)],
}

pub fn boot_rom(main: Task<'_>, media_engine: Task<'_>) -> [u8; 0x1000] {
    program(ROM, main, media_engine)
}

/// The two CPUs start at the first instruction.
pub fn program(base: u32, main: Task<'_>, media_engine: Task<'_>) -> [u8; 0x1000] {
    let mut rom = [0; 0x1000];
    // `bne` to the code of the Media Engine.
    let distance = (MEDIA_ENGINE_CODE as u32 - 8) / 4;
    put(&mut rom, 0, &[mfc0(T0, CPU_ID), 0x1500_0000 | distance, 0]);
    put(
        &mut rom,
        12,
        &code(main, base + MAIN_HANDLER as u32, RECORDS[0]),
    );
    let second = code(media_engine, base + MEDIA_ENGINE_HANDLER as u32, RECORDS[1]);
    put(&mut rom, MEDIA_ENGINE_CODE, &second);
    put(&mut rom, MAIN_HANDLER, &handler(main));
    put(&mut rom, MEDIA_ENGINE_HANDLER, &handler(media_engine));
    rom
}

fn code(task: Task<'_>, handler: u32, record: u32) -> Vec<u32> {
    let mut code = stores(task.start);
    code.extend(load(K1, 0xA000_0000 | record));
    code.extend(load(T0, handler));
    code.push(mtc0(T0, EBASE));
    code.extend(set_timer(task.timer));
    code.extend(load(T0, task.status));
    code.push(mtc0(T0, STATUS));
    let wait = if task.is_busy { 0 } else { HALT };
    code.extend(task.work);
    // `addiu s0, s0, 1` and a branch back to the start of the work.
    let next = 0x2400_0000 | S0 << 21 | S0 << 16 | 1;
    let back = 0xFFFD - task.work.len() as u32;
    code.extend([wait, next, 0x1000_0000 | back, 0]);
    code
}

fn handler(task: Task<'_>) -> Vec<u32> {
    let mut code = vec![
        mfc0(K0, COUNT),
        sw(K0, K1),
        0x2400_0000 | K1 << 21 | K1 << 16 | 4,
    ];
    code.extend(stores(task.handler));
    code.extend(set_timer(task.timer));
    code.push(ERET);
    code
}

fn set_timer(steps: u32) -> Vec<u32> {
    if steps == 0 {
        return Vec::new();
    }
    let add = 0x2400_0000 | T0 << 21 | T0 << 16 | steps;
    vec![mfc0(T0, COUNT), add, mtc0(T0, COMPARE)]
}

fn stores(writes: &[(u32, u32)]) -> Vec<u32> {
    let store = |&(at, value): &(u32, u32)| {
        let [high, low] = load(T0, 0xA000_0000 | at);
        let [value_high, value_low] = load(T1, value);
        [high, low, value_high, value_low, sw(T1, T0)]
    };
    writes.iter().flat_map(store).collect()
}

pub fn load(target: u32, value: u32) -> [u32; 2] {
    let high = 0x3C00_0000 | target << 16 | value >> 16;
    let low = 0x3400_0000 | target << 21 | target << 16 | value & 0xFFFF;
    [high, low]
}

fn sw(source: u32, base: u32) -> u32 {
    0xAC00_0000 | base << 21 | source << 16
}

fn mfc0(target: u32, register: u32) -> u32 {
    0x4000_0000 | target << 16 | register << 11
}

fn mtc0(source: u32, register: u32) -> u32 {
    0x4080_0000 | source << 16 | register << 11
}

fn put(rom: &mut [u8], at: usize, code: &[u32]) {
    for (bytes, word) in rom[at..].as_chunks_mut().0.iter_mut().zip(code) {
        assert_eq!(*bytes, [0; 4], "two parts of the ROM overlap");
        *bytes = word.to_le_bytes();
    }
}
