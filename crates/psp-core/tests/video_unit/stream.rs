//! Builds small streams, and drives the unit in the same sequence as the firmware.

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, cpu::VideoUnit, fault::Fault, memory::Memory,
};

/// The address is in the window of the main RAM.
pub const DATA: u32 = 0x0800_1000;
const WINDOW: u32 = 0x0800_0000;
const LOCAL_RAM_SIZE: u32 = 0x20_0000;

/// Writes bits, the high bit first.
#[derive(Default)]
pub struct Bits {
    bits: Vec<bool>,
}

impl Bits {
    pub fn put(mut self, count: u32, value: u32) -> Self {
        self.bits
            .extend((0..count).rev().map(|bit| value >> bit & 1 == 1));
        self
    }

    /// The rest of the last byte is 0.
    pub fn bytes(&self) -> Vec<u8> {
        let byte = |bits: &[bool]| {
            let bit = |place| u8::from(bits.get(place) == Some(&true));
            (0..8).fold(0, |byte, place| byte << 1 | bit(place))
        };
        self.bits.chunks(8).map(byte).collect()
    }
}

/// A start code, the first byte, and the data with the additional bytes.
pub fn part(first: u8, data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0, 0, 1, first];
    let mut zeros = 0;
    for &byte in data {
        if zeros == 2 && byte <= 3 {
            bytes.push(3);
            zeros = 0;
        }
        bytes.push(byte);
        zeros = if byte == 0 { zeros + 1 } else { 0 };
    }
    bytes
}

/// The address in the form that the unit uses.
pub fn unit_address(at: u32) -> u32 {
    let is_local = at < LOCAL_RAM_SIZE;
    let blocks = (at & 0x3F_FFFF) >> 4;
    let low = blocks & 0x3_001F | (blocks & 0x7FE0) << 1 | (blocks & 0x8000) >> 10;
    low | u32::from(!is_local) << 18
}

pub struct Unit {
    pub unit: VideoUnit,
    pub bus: Bus,
}

impl Unit {
    pub fn new() -> Self {
        Self {
            unit: VideoUnit::default(),
            bus: Bus::new(Memory::new([0; 0x1000])),
        }
    }

    pub fn with_stream(at: u32, stream: &[u8]) -> Self {
        let mut unit = Self::new();
        unit.start(at, stream);
        unit
    }

    pub fn start(&mut self, at: u32, stream: &[u8]) {
        for (address, &byte) in (at..).zip(stream) {
            self.bus.write8(PhysAddr(address), byte).unwrap();
        }
        let blocks = (stream.len() as u32 / 16 + 8) & !7;
        self.write(0x112, 1);
        self.write(0x111, WINDOW >> 22 << 16);
        assert_eq!(self.read(0x200) & 1, 1);
        self.write(0x200, unit_address(at));
        self.write(0x201, blocks);
        self.write(0x202, 1);
        self.write(0x203, 0);
    }

    pub fn write(&mut self, number: u32, value: u32) {
        self.try_write(number, value).unwrap();
    }

    pub fn try_write(&mut self, number: u32, value: u32) -> Result<(), Fault> {
        self.unit.write(number, value, &mut self.bus)
    }

    pub fn read(&mut self, number: u32) -> u32 {
        self.unit.read(number).unwrap()
    }

    /// Finds the next part of the stream. Gives its first byte, or nothing at the end.
    pub fn next_part(&mut self) -> Option<u32> {
        self.write(0x350, 0);
        let is_ready = self.read(0x370) & 1 == 1;
        is_ready.then(|| self.read(0x371))
    }

    pub fn start_header(&mut self) {
        assert_eq!(self.read(0x350) & 1, 1);
        self.write(0x350, 1);
    }

    pub fn bits(&mut self, count: u32) -> u32 {
        assert_eq!(self.read(0x360) & 1, 1);
        self.write(0x360, count);
        assert_eq!(self.read(0x361) & 1, 1);
        self.read(0x362)
    }
}
