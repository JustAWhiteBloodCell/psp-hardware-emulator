use psp_core::{device::Device, fault::Fault, memory::Memory, memory_protection::MemoryProtection};

const DEVICE: &str = "memory protection";

struct Block {
    registers: MemoryProtection,
    memory: Memory,
}

impl Block {
    fn new() -> Self {
        Self {
            registers: MemoryProtection::default(),
            memory: Memory::new([0; 0x1000]),
        }
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.registers.write(offset, value, &mut self.memory)
    }
}

#[test]
fn the_registers_keep_the_values_of_the_kernel() {
    let mut block = Block::new();
    for (offset, value) in [
        (0x00, 0xCCCC_CCCC),
        (0x04, 0xCCCC_CCCC),
        (0x08, u32::MAX),
        (0x0C, u32::MAX),
        (0x30, 0x0000_0300),
        (0x34, 0x0000_0F00),
        (0x38, 0x0000_0400),
        (0x3C, 0x0400_0000),
        (0x40, 0x0000_0001),
        (0x44, 0x60),
        (0x48, 1),
        (0x50, 0x2_0000),
    ] {
        assert_eq!(block.registers.read(offset), Ok(0), "{offset:#x}");
        assert_eq!(block.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(block.registers.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_bit_with_no_known_region_is_a_fault() {
    let mut block = Block::new();
    for (offset, value) in [(0x30, 1 << 14), (0x34, 1 << 18), (0x38, 1 << 4)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the protection bits",
            value,
        };
        assert_eq!(block.write(offset, value), Err(fault));
        assert_eq!(block.registers.read(offset), Ok(0));
    }
}

#[test]
fn the_registers_of_other_memory_are_faults() {
    let mut block = Block::new();
    for offset in [0x10, 0x2C, 0x80] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(block.registers.read(offset), Err(fault));
        assert_eq!(block.write(offset, 0), Err(fault));
    }
}

/// See docs/hardware/memory-protection.md#registers-from-0x1c000040
#[test]
fn unknown_bits_of_the_last_registers_give_a_warning() {
    let mut block = Block::new();
    for offset in (0x40..0x80).step_by(4) {
        assert_eq!(block.write(offset, u32::MAX), Ok(()), "{offset:#x}");
    }
    let known = [(0x40, 0x3F3), (0x44, 0x60), (0x48, 1), (0x50, 0x2_0000)];
    for (offset, value) in known {
        assert_eq!(block.registers.read(offset), Ok(value), "{offset:#x}");
    }
    let warnings = block.registers.warnings();
    let warnings: Vec<_> = warnings.iter().map(ToString::to_string).collect();
    let expected: Vec<_> = (0x40..0x80).step_by(4).map(warning).collect();
    assert_eq!(warnings, expected);
}

fn warning(offset: u32) -> String {
    format!(
        "{DEVICE}: ignored the unknown bits of the register at offset {offset:#x} \
         in the value 0xffffffff"
    )
}

#[test]
fn known_bits_give_no_warning_and_a_repeated_write_gives_one() {
    let mut block = Block::new();
    block.write(0x50, 0x2_0000).unwrap();
    assert_eq!(block.registers.warnings(), []);
    for _ in 0..3 {
        block.write(0x50, u32::MAX).unwrap();
    }
    let warnings = block.registers.warnings();
    assert_eq!((warnings.len(), warnings[0].count), (1, 3));
}

#[test]
fn a_read_of_an_unknown_register_is_a_fault() {
    let mut block = Block::new();
    for offset in [0x4C, 0x54, 0x7C] {
        block.write(offset, 0).unwrap();
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(block.registers.read(offset), Err(fault));
    }
}
