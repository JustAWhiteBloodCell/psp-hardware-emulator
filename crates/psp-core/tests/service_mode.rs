//! The start from the Memory Stick. See docs/hardware/syscon.md#service-mode
//! All keys, programs and sectors in this file are invented.

use psp_core::{
    access::Access,
    address::PhysAddr,
    crypto::{aes::Aes128, cmac::cmac},
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    memory_stick::{SECTOR_SIZE, Sector, Stick, Storage, StorageError},
    nand::{IMAGE_SIZE, NandImage},
};
use std::{
    fs::{self, File},
    os::unix::fs::FileExt,
    path::Path,
    process::Command,
};

const BOOT_ROM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bootrom/build/bootrom.bin"
);
const KEYS: &str = "kirk1 = 11111111111111111111111111111111";
const MASTER_KEY: [u8; 16] = [0x11; 16];
const DATA_KEY: [u8; 16] = [0x33; 16];
const CMAC_KEY: [u8; 16] = [0x44; 16];

const PINS: PhysAddr = PhysAddr(0x1E24_0004);
const PIN_INPUT: PhysAddr = PhysAddr(0x1E24_0040);
const READY: u32 = 1 << 4;
const STICK_PACKET: PhysAddr = PhysAddr(0x1D20_0030);
const STICK_STATUS: PhysAddr = PhysAddr(0x1D20_0038);
const GET_INTERRUPT: u16 = 0x7001;
const NO_ANSWER: u16 = 1 << 8;

const WAIT_HERE: [u32; 2] = [0x1000_FFFF, 0];
/// The IPL writes its mark to this address in the graphics memory.
const MARK_PLACE: PhysAddr = PhysAddr(0x0400_1000);
const MARK: u32 = 0x1234;
const LOAD: u32 = 0x8400_0000;
const IPL: [u32; 5] = [
    0x3C08_A400, // lui t0, 0xA400
    0x2409_1234, // addiu t1, zero, 0x1234
    0xAD09_1000, // sw t1, 0x1000(t0)
    WAIT_HERE[0],
    WAIT_HERE[1],
];
/// The IPL needs approximately 300,000 steps.
const MOST_STEPS: u32 = 2_000_000;

const FIRST_SECTOR: usize = 16;
const BLOCK_SIZE: usize = 0x1000;
const KIRK_HEADER: usize = 0x90;

/// The script makes a magic stick with an invented loader. It has the key of `tools/ipl_blocks.py`.
const STICK_SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/invented_magic_stick.py"
);
const SCRIPT_KEYS: &str = "kirk1 = 01010101010101010101010101010101";

struct Sectors(Vec<u8>);

impl Storage for Sectors {
    fn sector_count(&self) -> u32 {
        (self.0.len() / SECTOR_SIZE) as u32
    }

    fn read_sector(&mut self, number: u32, sector: &mut Sector) -> Result<(), StorageError> {
        sector.copy_from_slice(&self.0[number as usize * SECTOR_SIZE..][..SECTOR_SIZE]);
        Ok(())
    }
}

struct ImageFile(File);

impl Storage for ImageFile {
    fn sector_count(&self) -> u32 {
        (self.0.metadata().unwrap().len() / SECTOR_SIZE as u64) as u32
    }

    fn read_sector(&mut self, number: u32, sector: &mut Sector) -> Result<(), StorageError> {
        let at = u64::from(number) * SECTOR_SIZE as u64;
        self.0.read_exact_at(sector, at).unwrap();
        Ok(())
    }
}

fn encrypt(key: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let aes = Aes128::new(key);
    let mut previous = [0; 16];
    let mut out = Vec::new();
    for chunk in data.chunks(16) {
        for (byte, plain) in previous.iter_mut().zip(chunk) {
            *byte ^= plain;
        }
        previous = aes.encrypt(previous);
        out.extend(previous);
    }
    out
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// See docs/hardware/kirk.md#data-layout-of-command-1
fn encrypted_block(mut plain: Vec<u8>) -> Vec<u8> {
    plain.resize(BLOCK_SIZE - KIRK_HEADER, 0);
    let mut signed = bytes(&[1, 0, 0, 0, plain.len() as u32, 0]);
    signed.resize(KIRK_HEADER - 0x60, 0);
    let header_signature = cmac(&CMAC_KEY, &signed);
    signed.extend(encrypt(&DATA_KEY, &plain));
    let mut block = encrypt(&MASTER_KEY, &[DATA_KEY, CMAC_KEY].concat());
    block.extend(header_signature);
    block.extend(cmac(&CMAC_KEY, &signed));
    block.resize(0x60, 0);
    block.extend(signed);
    block
}

/// The first block has only the first word of the program.
fn ipl_blocks() -> Vec<u8> {
    let (first, others) = IPL.split_at(1);
    let block = |address, entry, checksum, data: &[u32]| {
        let header = [address, 4 * data.len() as u32, entry, checksum];
        encrypted_block(bytes(&[&header, data].concat()))
    };
    let first_block = block(LOAD, 0, 0, first);
    let last_block = block(LOAD + 4, LOAD, first[0], others);
    [first_block, last_block].concat()
}

fn machine(rom: &[u8; 0x1000]) -> Machine {
    let mut sectors = vec![0; FIRST_SECTOR * SECTOR_SIZE];
    sectors.extend(ipl_blocks());
    machine_with(rom, KEYS, Box::new(Sectors(sectors)))
}

fn machine_with(rom: &[u8; 0x1000], keys: &str, stick: Box<dyn Storage>) -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse(keys).unwrap();
    let mut machine = Machine::new(*rom, nand, keys, GraphicsEngine::default());
    machine.insert_memory_stick(Stick::new(stick));
    machine
}

fn mark_after_the_start(mut machine: Machine) -> u32 {
    machine.use_service_mode();
    for _ in 0..MOST_STEPS {
        machine.step().unwrap();
    }
    machine.bus.read32(MARK_PLACE).unwrap()
}

/// The first partition of the stick starts at `first`.
fn magic_stick(first: u32) -> ImageFile {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("magic-stick-{first}"));
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    let status = Command::new("python3")
        .args(["-I", STICK_SCRIPT])
        .arg(&folder)
        .arg(first.to_string())
        .status()
        .unwrap();
    assert!(status.success());
    ImageFile(File::open(folder.join("stick.img")).unwrap())
}

/// The value of pin 4, and if the stick answers to a packet.
fn state_at_the_start(machine: &mut Machine) -> (bool, bool) {
    let bus = &mut machine.bus;
    bus.write32(PIN_INPUT, READY).unwrap();
    let is_high = bus.read32(PINS).unwrap() & READY != 0;
    bus.write16(STICK_PACKET, GET_INTERRUPT).unwrap();
    let has_answer = bus.read16(STICK_STATUS).unwrap() & NO_ANSWER == 0;
    (is_high, has_answer)
}

#[test]
fn a_usual_start_selects_the_nand_and_the_stick_has_no_power() {
    let mut machine = machine(&[0; 0x1000]);
    assert_eq!(state_at_the_start(&mut machine), (false, false));
}

#[test]
fn the_service_mode_selects_the_stick_and_gives_it_power() {
    let mut machine = machine(&[0; 0x1000]);
    machine.use_service_mode();
    assert_eq!(state_at_the_start(&mut machine), (true, true));
}

#[test]
#[ignore = "needs bootrom/build/bootrom.bin. tools/check.sh runs it"]
fn our_boot_rom_starts_an_ipl_from_the_stick() {
    let rom = fs::read(BOOT_ROM).unwrap().try_into().unwrap();
    assert_eq!(mark_after_the_start(machine(&rom)), MARK);
}

/// See docs/magic-memory-stick.md#test-in-the-emulator
#[test]
#[ignore = "needs bootrom/build/bootrom.bin. tools/check.sh runs it"]
fn our_boot_rom_starts_the_loader_of_magic_stick_py() {
    let rom = fs::read(BOOT_ROM).unwrap().try_into().unwrap();
    for first in [63, 2048] {
        let machine = machine_with(&rom, SCRIPT_KEYS, Box::new(magic_stick(first)));
        assert_eq!(mark_after_the_start(machine), MARK, "partition at {first}");
    }
}
