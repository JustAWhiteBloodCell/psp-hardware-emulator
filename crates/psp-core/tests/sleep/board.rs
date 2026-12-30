//! A machine with an invented program. The main CPU counts its starts in the main RAM, and the
//! Media Engine writes to its local RAM.

use psp_core::{
    access::Access,
    address::PhysAddr,
    buttons::{Button, Buttons},
    cpu::Stop,
    disc::{Disc, SECTOR_SIZE, SectorError},
    graphics_engine::{GraphicsEngine, Stalls, renderer::Renderer},
    kirk::keys::Keys,
    machine::Machine,
    memory_stick::{Sector, Stick, Storage, StorageError},
    nand::{IMAGE_SIZE, NandImage},
    saved_state::Origin,
};

const STARTS: u32 = 0x0800_0000;
const PROGRAM: [u32; 15] = [
    0x4008_B000, // mfc0 t0, the number of the CPU
    0x1500_0008, // bne t0, zero, the code of the Media Engine
    0x0000_0000,
    0x3C08_A800, // lui t0, 0xA800
    0x8D09_0000, // lw t1, 0(t0)
    0x2529_0001, // addiu t1, t1, 1
    0xAD09_0000, // sw t1, 0(t0)
    0x0000_0000, // nop
    0x1000_FFFF, // wait here
    0x0000_0000,
    0x3C08_A000, // lui t0, 0xA000
    0x2409_0001, // addiu t1, zero, 1
    0xAD09_0000, // sw t1, 0(t0)
    0x1000_FFFF, // wait here
    0x0000_0000,
];
/// The program waits after this number of steps.
pub const START: u32 = 10;
pub const CONDITION: u8 = 0x20;

const DATA: u32 = 0x1E58_0008;
const PORT_CONTROL: u32 = 0x1E58_0004;
const PIN_ENABLE: u32 = 0x1E24_0000;
pub const PIN_SET: u32 = 0x1E24_0008;
const PIN_CLEAR: u32 = 0x1E24_000C;
pub const REQUEST: u32 = 1 << 3;
const PORT_ON: u32 = 6;

pub struct Blank;

impl Disc for Blank {
    fn sector_count(&self) -> u32 {
        100
    }

    fn read_sector(&mut self, _: u32, _: &mut [u8; SECTOR_SIZE]) -> Result<(), SectorError> {
        Ok(())
    }
}

impl Storage for Blank {
    fn sector_count(&self) -> u32 {
        100
    }

    fn read_sector(&mut self, _: u32, _: &mut Sector) -> Result<(), StorageError> {
        Ok(())
    }

    fn write_sector(&mut self, _: u32, _: &Sector) -> Result<(), StorageError> {
        Ok(())
    }
}

pub fn origin() -> Origin {
    Origin::new(b"rom", b"image")
}

pub struct Board(pub Machine);

impl Board {
    pub fn new() -> Self {
        Self::with_engine(GraphicsEngine::default())
    }

    pub fn with_renderer(renderer: Box<dyn Renderer>) -> Self {
        Self::with_engine(GraphicsEngine::with_renderer(renderer).with_stalls(Stalls::Fast))
    }

    fn with_engine(engine: GraphicsEngine) -> Self {
        let mut rom = [0; 0x1000];
        for (bytes, instruction) in rom.as_chunks_mut().0.iter_mut().zip(PROGRAM) {
            *bytes = instruction.to_le_bytes();
        }
        let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
        let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
        let mut machine = Machine::new(rom, nand, keys, engine);
        machine.insert_disc(Box::new(Blank));
        machine.insert_memory_stick(Stick::new(Box::new(Blank)));
        Self(machine)
    }

    pub fn read(&mut self, at: u32) -> u32 {
        self.0.bus.read32(PhysAddr(at)).unwrap()
    }

    pub fn write(&mut self, at: u32, value: u32) {
        self.0.bus.write32(PhysAddr(at), value).unwrap();
    }

    pub fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.0.step().unwrap();
        }
    }

    /// How many times the program started.
    pub fn starts(&mut self) -> u32 {
        self.read(STARTS)
    }

    /// Sends a command to syscon and gives the words of the answer.
    pub fn ask(&mut self, command: u8, data: &[u8]) -> Vec<u32> {
        self.request(command, data);
        self.write(PIN_CLEAR, REQUEST);
        let mut words = Vec::new();
        while self.read(DATA + 4) & 1 << 2 != 0 {
            words.push(self.read(DATA));
        }
        words
    }

    pub fn request(&mut self, command: u8, data: &[u8]) {
        self.prepare_request(command, data);
        self.write(PIN_SET, REQUEST);
    }

    /// Syscon does the command after `REQUEST` goes to `PIN_SET`.
    pub fn prepare_request(&mut self, command: u8, data: &[u8]) {
        let mut bytes = vec![command, data.len() as u8 + 2];
        bytes.extend(data);
        bytes.push(!bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)));
        bytes.resize(bytes.len().next_multiple_of(2), 0xFF);
        self.write(PORT_CONTROL, PORT_ON);
        self.write(PIN_ENABLE, REQUEST);
        for pair in bytes.as_chunks::<2>().0 {
            self.write(DATA, u16::from_be_bytes(*pair).into());
        }
    }

    /// The power goes off at the end of the step.
    pub fn fall_asleep(&mut self) {
        self.try_to_sleep().unwrap();
    }

    pub fn try_to_sleep(&mut self) -> Result<(), Stop> {
        self.request(0x36, &[CONDITION]);
        self.0.step()
    }

    pub fn switch_off(&mut self) {
        self.try_to_switch_off().unwrap();
    }

    pub fn try_to_switch_off(&mut self) -> Result<(), Stop> {
        self.request(0x35, &[]);
        self.0.step()
    }

    pub fn reset(&mut self, mode: u8) {
        self.try_to_reset(mode).unwrap();
    }

    pub fn try_to_reset(&mut self, mode: u8) -> Result<(), Stop> {
        self.request(0x32, &[mode]);
        self.0.step()
    }

    pub fn press_power(&mut self) {
        self.0.set_buttons([Button::Power].into_iter().collect());
    }

    pub fn release(&mut self) {
        self.0.set_buttons(Buttons::default());
    }

    pub fn save(&mut self, step: u64) -> Vec<u8> {
        self.0.save_state(&origin(), step).unwrap()
    }
}
