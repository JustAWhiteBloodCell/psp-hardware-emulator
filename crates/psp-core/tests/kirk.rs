//! All keys and data in this file are invented.

use psp_core::{
    address::PhysAddr,
    crypto::{aes::Aes128, cmac::cmac, sha1::sha1},
    device::Device,
    fault::Fault,
    kirk::{
        Kirk,
        keys::{Keys, KeysError},
    },
    memory::Memory,
};

const MASTER_KEY: [u8; 16] = [0x11; 16];
const SLOT_KEY: [u8; 16] = [0x22; 16];
const DATA_KEY: [u8; 16] = [0x33; 16];
const CMAC_KEY: [u8; 16] = [0x44; 16];
const CERTIFICATE_KEY: [u8; 16] = [0x55; 16];
/// See docs/hardware/kirk.md#key-of-the-console
const CONSOLE_KEY: [u8; 16] = *b"INVENTED CONSOLE";
const KEYS: &str = "# invented\n\
    kirk1 = 11111111111111111111111111111111\n\
    kirk7-21 = 22222222222222222222222222222222\n";

const INTERRUPT: u64 = 1 << 24;
/// The status bits that the kernel driver enables.
const DRIVER_MASK: u32 = 0x33;

const SOURCE: PhysAddr = PhysAddr(0x0800_1000);
const TARGET: PhysAddr = PhysAddr(0x0800_8000);
const PLAIN: &[u8; 40] = b"This is an invented program. 40 bytes!!!";

const START: u32 = 0x0C;
const COMMAND: u32 = 0x10;
const ERROR: u32 = 0x08;
const RESULT: u32 = 0x14;
const STATUS: u32 = 0x1C;
const INTERRUPT_ENABLE: u32 = 0x20;
const INTERRUPT_DISABLE: u32 = 0x24;
const COMMAND_END: u32 = 0x28;
const SOURCE_ADDRESS: u32 = 0x2C;
const TARGET_ADDRESS: u32 = 0x30;

struct Bench {
    kirk: Kirk,
    memory: Memory,
}

impl Bench {
    fn new(input: &[u8]) -> Self {
        let mut memory = Memory::new([0; 0x1000]);
        let area = memory.slice_mut(SOURCE, input.len()).unwrap();
        area.copy_from_slice(input);
        let kirk = Kirk::new(Keys::parse(KEYS).unwrap(), [7; 32]);
        Self { kirk, memory }
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.kirk.write(offset, value, &mut self.memory)
    }

    fn start(&mut self, command: u32, target: PhysAddr) -> Result<(), Fault> {
        self.write(COMMAND, command)?;
        self.write(SOURCE_ADDRESS, SOURCE.0)?;
        self.write(TARGET_ADDRESS, target.0)?;
        self.write(START, 1)
    }

    /// Run a command as the boot ROM does, and return the result code.
    fn run(&mut self, command: u32) -> u32 {
        self.start(command, TARGET).unwrap();
        let status = self.kirk.read(STATUS).unwrap();
        assert_eq!(status, 1, "phase 1 is complete");
        self.write(COMMAND_END, status).unwrap();
        self.kirk.read(RESULT).unwrap()
    }

    fn bytes(&self, at: PhysAddr, size: usize) -> &[u8] {
        self.memory.slice(at, size).unwrap()
    }
}

fn encrypt_cbc(key: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let aes = Aes128::new(key);
    let mut previous = [0; 16];
    let mut out = Vec::new();
    for chunk in data.chunks(16) {
        let mut block = previous;
        for (byte, plain) in block.iter_mut().zip(chunk) {
            *byte ^= plain;
        }
        previous = aes.encrypt(block);
        out.extend(previous);
    }
    out
}

fn put(data: &mut [u8], offset: usize, value: u32) {
    data[offset..][..4].copy_from_slice(&value.to_le_bytes());
}

fn sign(block: &mut [u8]) {
    let header = cmac(&CMAC_KEY, &block[0x60..0x90]);
    let all = cmac(&CMAC_KEY, &block[0x60..]);
    block[0x20..0x30].copy_from_slice(&header);
    block[0x30..0x40].copy_from_slice(&all);
}

/// Input for command 1, with 0x20 bytes between the header and the data.
fn signed_block() -> Vec<u8> {
    let mut block = encrypt_cbc(&MASTER_KEY, &[DATA_KEY, CMAC_KEY].concat());
    block.resize(0x90, 0);
    put(&mut block, 0x60, 1);
    put(&mut block, 0x70, PLAIN.len() as u32);
    put(&mut block, 0x74, 0x20);
    block.extend([0x55; 0x20]);
    block.extend(encrypt_cbc(&DATA_KEY, PLAIN));
    sign(&mut block);
    block
}

/// Input for command 5 or 8.
fn console_block(mode: u32, data: &[u8]) -> Vec<u8> {
    let mut block = vec![0; 0x14];
    put(&mut block, 0x00, mode);
    put(&mut block, 0x0C, 0x100);
    put(&mut block, 0x10, data.len() as u32);
    block.extend(data);
    block
}

/// Input for command 7.
fn slot_block(slot: u32) -> Vec<u8> {
    let mut block = vec![0; 0x14];
    put(&mut block, 0x00, 5);
    put(&mut block, 0x0C, slot);
    put(&mut block, 0x10, PLAIN.len() as u32);
    block.extend(encrypt_cbc(&SLOT_KEY, PLAIN));
    block
}

#[test]
fn command_1_decrypts_only_the_data() {
    let mut bench = Bench::new(&signed_block());
    assert_eq!(bench.run(1), 0);
    assert_eq!(bench.bytes(TARGET, 40), PLAIN);
    assert_eq!(bench.bytes(PhysAddr(TARGET.0 + 40), 8), [0; 8]);
}

#[test]
fn command_1_can_write_over_its_input() {
    let mut bench = Bench::new(&signed_block());
    bench.start(1, SOURCE).unwrap();
    assert_eq!(bench.kirk.read(RESULT), Ok(0));
    assert_eq!(bench.bytes(SOURCE, 40), PLAIN);
}

#[test]
fn command_1_reports_incorrect_input() {
    let cases: [(usize, u8, u32); 5] = [
        (0x60, 2, 0x02), // mode
        (0x70, 0, 0x10), // size
        (0x78, 1, 0x03), // header
        (0x91, 1, 0x04), // padding
        (0xB1, 1, 0x04), // data
    ];
    for (offset, value, expected) in cases {
        let mut block = signed_block();
        block[offset] = value;
        let mut bench = Bench::new(&block);
        assert_eq!(bench.run(1), expected, "byte {offset:#x}");
        assert_eq!(bench.bytes(TARGET, 40), [0; 40]);
        assert_eq!(bench.bytes(SOURCE, block.len()), block);
    }
}

#[test]
fn command_1_erases_incorrect_data_if_the_header_permits_it() {
    let mut block = signed_block();
    put(&mut block, 0x68, 1);
    sign(&mut block);
    block[0xB1] ^= 1;
    let size = block.len();
    block.extend([0xEE; 4]);
    let mut bench = Bench::new(&block);
    assert_eq!(bench.run(1), 4);
    assert_eq!(bench.bytes(SOURCE, size), vec![0; size]);
    assert_eq!(bench.bytes(PhysAddr(SOURCE.0 + size as u32), 4), [0xEE; 4]);
}

#[test]
fn command_7_decrypts_with_a_slot_key() {
    let mut bench = Bench::new(&slot_block(0x21));
    assert_eq!(bench.run(7), 0);
    assert_eq!(bench.bytes(TARGET, 40), PLAIN);
}

#[test]
fn command_7_reports_incorrect_input() {
    // The offset, the value and the result.
    let cases = [
        (0x00, 4, 0x02),
        (0x0C, 0x121, 0x02),
        (0x10, 0, 0x10),
        (0x0C, 0x80, 0x0F),
    ];
    for (offset, value, expected) in cases {
        let mut block = slot_block(0x21);
        put(&mut block, offset, value);
        assert_eq!(Bench::new(&block).run(7), expected, "{value:#x}");
    }
}

#[test]
fn command_8_decrypts_with_the_key_of_the_console() {
    let data = encrypt_cbc(&CONSOLE_KEY, &PLAIN[..32]);
    let mut bench = Bench::new(&console_block(5, &data));
    assert_eq!(bench.run(8), 0);
    assert_eq!(bench.bytes(TARGET, 32), &PLAIN[..32]);
}

#[test]
fn command_5_makes_the_input_of_command_8() {
    let expected = console_block(5, &encrypt_cbc(&CONSOLE_KEY, &PLAIN[..32]));
    for target in [TARGET, SOURCE] {
        let mut bench = Bench::new(&[1; 0x1C]);
        assert_eq!(bench.run(15), 0);
        let input = console_block(4, &PLAIN[..32]);
        let area = bench.memory.slice_mut(SOURCE, input.len()).unwrap();
        area.copy_from_slice(&input);
        bench.start(5, target).unwrap();
        assert_eq!(bench.kirk.read(RESULT), Ok(0));
        assert_eq!(bench.bytes(target, expected.len()), expected);
    }
}

#[test]
fn command_5_needs_a_seed() {
    let mut bench = Bench::new(&console_block(4, &PLAIN[..32]));
    assert_eq!(bench.run(5), 0x0C);
}

#[test]
fn the_commands_for_the_console_report_that_there_is_no_data() {
    assert_eq!(Bench::new(&console_block(5, &[])).run(8), 0x10);
    let mut bench = Bench::new(&[0; 0x1C]);
    assert_eq!(bench.run(15), 0);
    let input = console_block(4, &[]);
    let area = bench.memory.slice_mut(SOURCE, input.len()).unwrap();
    area.copy_from_slice(&input);
    assert_eq!(bench.run(5), 0x10);
}

/// The key number, the mode and the size.
#[test]
fn a_different_format_for_the_key_of_the_console_is_a_fault() {
    for (command, mode) in [(5, 4), (8, 5)] {
        for (offset, value) in [(0x0C, 0), (0x0C, 0x101), (0x0C, 0x200), (0x00, 9 - mode)] {
            let mut input = console_block(mode, &PLAIN[..32]);
            put(&mut input, offset, value);
            let result = Bench::new(&input).start(command, TARGET);
            assert!(result.is_err(), "{command} {offset:#x} {value:#x}");
        }
        let input = console_block(mode, PLAIN);
        assert!(Bench::new(&input).start(command, TARGET).is_err());
    }
}

#[test]
fn command_11_calculates_sha1() {
    let mut input = 5u32.to_le_bytes().to_vec();
    input.extend(b"hello and more");
    let mut bench = Bench::new(&input);
    assert_eq!(bench.run(11), 0);
    assert_eq!(bench.bytes(TARGET, 20), sha1(b"hello"));
    assert_eq!(Bench::new(&[0; 4]).run(11), 0x10);
}

#[test]
fn command_15_increments_the_counter_and_changes_the_seed() {
    let mut input = [9; 0x1C];
    input[..8].copy_from_slice(&0x0000_0001_FFFF_FFFFu64.to_be_bytes());
    let mut bench = Bench::new(&input);
    assert_eq!(bench.run(15), 0);
    let first = bench.bytes(TARGET, 0x1C).to_vec();
    assert_eq!(first[..8], 0x0000_0002_0000_0000u64.to_be_bytes());
    assert_ne!(first[8..], input[8..]);

    let mut second = Bench::new(&input);
    second.run(15);
    assert_eq!(second.bytes(TARGET, 0x1C), first, "each run is equal");
}

/// The numbers of a bench after command 15 with this input.
fn random_numbers(input: u8, count: usize) -> Vec<[u8; 20]> {
    let mut bench = Bench::new(&[input; 0x1C]);
    assert_eq!(bench.run(15), 0);
    let mut next = || {
        assert_eq!(bench.run(14), 0);
        bench.bytes(TARGET, 20).try_into().unwrap()
    };
    (0..count).map(|_| next()).collect()
}

#[test]
fn command_14_gives_a_different_number_each_time() {
    let mut numbers = random_numbers(9, 100);
    assert_eq!(random_numbers(9, 100), numbers, "each run is equal");
    numbers.extend(random_numbers(8, 100));
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 200);
}

#[test]
fn command_14_writes_only_20_bytes() {
    let mut bench = Bench::new(&[9; 0x1C]);
    bench.run(15);
    bench.memory.slice_mut(TARGET, 24).unwrap().fill(0x5A);
    bench.run(14);
    assert_eq!(bench.bytes(PhysAddr(TARGET.0 + 20), 4), [0x5A; 4]);
}

/// See docs/hardware/kirk.md#commands
#[test]
fn command_14_needs_a_seed() {
    let mut bench = Bench::new(&[9; 0x1C]);
    assert_eq!(bench.run(14), 0xC);
    assert_eq!(bench.bytes(TARGET, 20), [0; 20]);
}

/// 0xA8 bytes of data and their CMAC. The bytes after it are not part of the certificate.
/// See docs/hardware/kirk.md#data-layout-of-command-18
fn certificate() -> Vec<u8> {
    let mut block: Vec<u8> = (0..0xA8).collect();
    block.extend(cmac(&CERTIFICATE_KEY, &block));
    block.extend([0xEE; 8]);
    block
}

/// The bench of one console, with an invented key.
fn console(input: &[u8]) -> Bench {
    let mut bench = Bench::new(input);
    let keys = format!(
        "{KEYS}kirk18 = 55555555555555555555555555555555
"
    );
    bench.kirk = Kirk::new(Keys::parse(&keys).unwrap(), [7; 32]);
    bench
}

#[test]
fn command_18_accepts_a_certificate_of_this_console() {
    let mut bench = console(&certificate());
    assert_eq!(bench.run(18), 0);
    assert_eq!(bench.bytes(TARGET, 0xB8), [0; 0xB8]);
    assert_eq!(bench.bytes(SOURCE, 0xC0), certificate());
    assert_eq!(bench.kirk.warnings().len(), 0);
}

#[test]
fn command_18_refuses_a_different_certificate() {
    for offset in [0x00, 0xA7, 0xA8, 0xB7] {
        let mut block = certificate();
        block[offset] ^= 1;
        let mut bench = console(&block);
        assert_eq!(bench.run(18), 5, "byte {offset:#x}");
        assert_eq!(bench.kirk.warnings().len(), 0);
    }
}

#[test]
fn command_18_without_its_key_refuses_with_a_warning() {
    let mut bench = Bench::new(&certificate());
    assert_eq!(bench.kirk.warnings().len(), 0);
    assert_eq!(bench.run(18), 5);
    assert_eq!(bench.bytes(TARGET, 0xB8), [0; 0xB8]);
    let warnings = bench.kirk.warnings();
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0].what,
        "the emulated console has no key for a certificate, command"
    );
    assert_eq!(warnings[0].value, 18);
}

#[test]
fn command_18_accepts_each_certificate_if_the_user_selects_it() {
    for more_keys in [
        "",
        "kirk18 = 55555555555555555555555555555555
",
    ] {
        let mut bench = Bench::new(&[1; 0xB8]);
        let mut keys = Keys::parse(&format!("{KEYS}{more_keys}")).unwrap();
        keys.accept_each_certificate();
        bench.kirk = Kirk::new(keys, [7; 32]);
        assert_eq!(bench.run(18), 0);
        let warnings = bench.kirk.warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].what,
            "accepted a certificate and did not examine it, command"
        );
    }
}

#[test]
fn a_certificate_outside_memory_is_a_fault() {
    let mut bench = Bench::new(&[]);
    bench.write(COMMAND, 18).unwrap();
    bench.write(SOURCE_ADDRESS, 0x0A00_0000 - 0xB4).unwrap();
    assert!(matches!(bench.write(START, 1), Err(Fault::Unmapped(_))));
}

#[test]
fn a_new_start_clears_the_old_result() {
    let mut bench = Bench::new(&slot_block(0x80));
    assert_eq!(bench.run(7), 0x0F);
    let good = slot_block(0x21);
    let area = bench.memory.slice_mut(SOURCE, good.len()).unwrap();
    area.copy_from_slice(&good);
    assert_eq!(bench.run(7), 0);
}

#[test]
fn an_enabled_interrupt_stays_active_until_the_command_end() {
    let mut bench = Bench::new(&slot_block(0x21));
    bench.write(INTERRUPT_ENABLE, DRIVER_MASK).unwrap();
    assert_eq!(bench.kirk.interrupts(), 0);
    bench.start(7, TARGET).unwrap();
    assert_eq!(bench.kirk.interrupts(), INTERRUPT);
    bench.write(COMMAND_END, 1).unwrap();
    assert_eq!(bench.kirk.interrupts(), 0);
}

#[test]
fn a_disabled_interrupt_is_not_active() {
    let mut bench = Bench::new(&slot_block(0x21));
    bench.start(7, TARGET).unwrap();
    assert_eq!(bench.kirk.interrupts(), 0);
    bench.write(INTERRUPT_ENABLE, DRIVER_MASK).unwrap();
    bench.write(INTERRUPT_DISABLE, DRIVER_MASK).unwrap();
    bench.start(7, TARGET).unwrap();
    assert_eq!(bench.kirk.interrupts(), 0);
}

#[test]
fn an_interrupt_needs_the_status_bit_that_is_set() {
    let mut bench = Bench::new(&slot_block(0x21));
    bench.write(INTERRUPT_ENABLE, 2).unwrap();
    bench.start(7, TARGET).unwrap();
    assert_eq!(bench.kirk.interrupts(), 0);
}

/// The IPL of 6.61 waits for this.
#[test]
fn the_start_register_is_0_before_and_after_a_command() {
    let mut bench = Bench::new(&signed_block());
    assert_eq!(bench.kirk.read(START), Ok(0));
    assert_eq!(bench.run(1), 0);
    assert_eq!(bench.kirk.read(START), Ok(0));
}

/// The IPL of 6.61 reads this register. See docs/hardware/kirk.md#emulation
#[test]
fn the_driver_can_read_the_enabled_interrupts() {
    let mut bench = Bench::new(&signed_block());
    assert_eq!(bench.kirk.read(INTERRUPT_ENABLE), Ok(0));
    bench.write(INTERRUPT_ENABLE, 3).unwrap();
    bench.write(INTERRUPT_DISABLE, 1).unwrap();
    assert_eq!(bench.kirk.read(INTERRUPT_ENABLE), Ok(2));
}

#[test]
fn unknown_operations_are_faults() {
    let unsupported = |what, value| {
        Err(Fault::Unsupported {
            device: "KIRK",
            what,
            value,
        })
    };
    let mut bench = Bench::new(&slot_block(0x22));
    assert_eq!(bench.start(12, TARGET), unsupported("command", 12));
    assert_eq!(bench.start(7, TARGET), unsupported("missing key", 0x22));
    assert_eq!(bench.write(START, 2), unsupported("start value", 2));

    let register = Err(Fault::Register {
        device: "KIRK",
        offset: 0x04,
    });
    assert_eq!(bench.write(0x04, 1), register);
    assert_eq!(bench.kirk.read(0x04), register.map(|()| 0));
}

/// The kernel driver does this when the console wakes up. It waits while the register is 1.
#[test]
fn the_error_register_resets_kirk() {
    let mut bench = Bench::new(&slot_block(0x21));
    bench.write(INTERRUPT_ENABLE, 1).unwrap();
    bench.start(7, TARGET).unwrap();
    assert_ne!(bench.kirk.interrupts(), 0);
    bench.write(ERROR, 1).unwrap();
    assert_eq!(bench.kirk.read(ERROR), Ok(0));
    assert_eq!(bench.kirk.interrupts(), 0);
    for register in [COMMAND, RESULT, STATUS, SOURCE_ADDRESS, TARGET_ADDRESS] {
        assert_eq!(bench.kirk.read(register), Ok(0), "{register:#x}");
    }
    assert_eq!(bench.run(7), 0, "a new command operates");
}

#[test]
fn other_values_for_the_error_register_are_faults() {
    for value in [0, 2, 3] {
        let fault = Fault::Unsupported {
            device: "KIRK",
            what: "error register value",
            value,
        };
        assert_eq!(Bench::new(&[]).write(ERROR, value), Err(fault));
    }
}

#[test]
fn a_block_outside_memory_is_a_fault() {
    let mut block = signed_block();
    put(&mut block, 0x70, 0xFFFF_0000);
    sign(&mut block);
    let mut bench = Bench::new(&block);
    assert!(matches!(bench.start(1, TARGET), Err(Fault::Unmapped(_))));
}

#[test]
fn key_errors_give_the_line_and_not_the_text() {
    let good = "kirk1 = 11111111111111111111111111111111";
    let bad_lines = [
        "kirk1 = 1111",
        "kirk1 = 1111111111111111111111111111111g",
        "kirk7-80 = 22222222222222222222222222222222",
        "kirk18 = 2222",
        "other = 22222222222222222222222222222222",
        "no value",
        good,
    ];
    for line in bad_lines {
        let result = Keys::parse(&format!("{good}\n\n{line}\n"));
        assert_eq!(result.err(), Some(KeysError::Line(3)), "{line}");
    }
    assert_eq!(Keys::parse("").err(), Some(KeysError::Missing("kirk1")));
}

#[test]
fn keys_for_other_tools_are_permitted() {
    for name in ["module-0b000000-4e", "psar-names-661"] {
        let text = format!("{KEYS}{name} = 00\n");
        assert!(Keys::parse(&text).is_ok(), "{name}");
    }
}
