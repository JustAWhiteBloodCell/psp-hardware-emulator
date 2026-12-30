use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    buttons::{Button, Buttons, Stick},
    device::{Device, Narrow},
    fault::Fault,
    gpio::Gpio,
    memory::Memory,
    memory_stick::{self, MemoryStick, Sector, Storage, StorageError},
    saved_state::{Section, StateError},
    syscon::{self, KeptState, Port, Syscon},
    warning::Warning,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

const CONTROL_0: u32 = 0x1E58_0000;
const CONTROL_1: u32 = 0x1E58_0004;
const DATA: u32 = 0x1E58_0008;
const STATUS: u32 = 0x1E58_000C;
const RAW_INTERRUPTS: u32 = 0x1E58_0018;
const INTERRUPT_CLEAR: u32 = 0x1E58_0020;
const PIN_OUTPUT: u32 = 0x1E24_0000;
const PIN_READ: u32 = 0x1E24_0004;
const PIN_SET: u32 = 0x1E24_0008;
const PIN_CLEAR: u32 = 0x1E24_000C;
const PIN_RISING: u32 = 0x1E24_0018;
const PIN_INTERRUPT: u32 = 0x1E24_0020;
const PIN_ACKNOWLEDGE: u32 = 0x1E24_0024;
const PIN_INPUT: u32 = 0x1E24_0040;

const REQUEST: u32 = 1 << 3;
const READY: u32 = 1 << 4;
/// The UMD controller operates. See docs/hardware/gpio.md#pins
const UMD_ALIVE: u32 = 1 << 24;
const PORT_ON: u32 = 6;
const PORT_OFF: u32 = 4;
const RECEIVED: u32 = 1 << 2;
const OVERRUN: u32 = 1;

struct Machine(Bus, Rc<RefCell<Port>>);

impl Machine {
    fn new() -> Self {
        Self::with_pins(0)
    }

    fn with_pins(inputs: u32) -> Self {
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        let chip = Syscon {
            version: 0x1234_5678,
            build_time: *b"200102030405",
            pommel_version: 0x9ABC_DEF0,
            scratchpad: std::array::from_fn(|index| index as u8),
            parameter: [0; 8],
        };
        let port = syscon::attach(chip, Rc::new(RefCell::new(Gpio::new(inputs))), &mut bus);
        let mut machine = Self(bus, port);
        machine.write(CONTROL_0, 0xCF);
        machine.write(CONTROL_1, PORT_OFF);
        machine.write(PIN_OUTPUT, REQUEST);
        machine.write(PIN_INPUT, READY);
        machine.write(PIN_RISING, READY);
        machine
    }

    fn read(&mut self, at: u32) -> u32 {
        self.0.read32(PhysAddr(at)).unwrap()
    }

    fn write(&mut self, at: u32, value: u32) {
        self.0.write32(PhysAddr(at), value).unwrap();
    }

    fn write_fault(&mut self, at: u32, value: u32) -> Fault {
        self.0.write32(PhysAddr(at), value).unwrap_err()
    }

    fn put(&mut self, bytes: &[u8]) {
        for pair in bytes.chunks(2) {
            let low = pair.get(1).copied().unwrap_or(0xFF);
            self.write(DATA, u32::from(pair[0]) << 8 | u32::from(low));
        }
    }

    fn take(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        while self.read(STATUS) & RECEIVED != 0 {
            let word = self.read(DATA);
            bytes.extend([(word >> 8) as u8, word as u8]);
        }
        bytes
    }

    /// Send a command with a correct checksum and get the answer.
    fn exchange(&mut self, command: &[u8]) -> Vec<u8> {
        self.put(&with_checksum(command));
        self.write(CONTROL_1, PORT_ON);
        self.write(PIN_SET, REQUEST);
        assert_eq!(self.read(PIN_INTERRUPT), READY);
        self.write(PIN_ACKNOWLEDGE, READY);
        let answer = self.take();
        self.write(CONTROL_1, PORT_OFF);
        self.write(PIN_CLEAR, REQUEST);
        answer
    }

    fn request_fault(&mut self, bytes: &[u8]) -> Fault {
        self.put(bytes);
        self.write(CONTROL_1, PORT_ON);
        self.write_fault(PIN_SET, REQUEST)
    }
}

fn with_checksum(bytes: &[u8]) -> Vec<u8> {
    let sum = bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    [bytes, &[!sum]].concat()
}

/// The status byte, the length, the success code, the data, the checksum and the padding.
fn answer(data: &[u8]) -> Vec<u8> {
    let mut bytes = with_checksum(&[&[0, data.len() as u8 + 3, 0x82], data].concat());
    if bytes.len() % 2 == 1 {
        bytes.push(0xFF);
    }
    bytes
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "syscon",
        what,
        value,
    }
}

#[test]
fn syscon_gives_its_version_with_the_low_byte_first() {
    let expected = answer(&[0x78, 0x56, 0x34, 0x12]);
    assert_eq!(Machine::new().exchange(&[0x01, 2]), expected);
}

#[test]
fn syscon_gives_the_version_of_the_power_chip() {
    let expected = answer(&[0xF0, 0xDE, 0xBC, 0x9A]);
    assert_eq!(Machine::new().exchange(&[0x40, 2]), expected);
}

#[test]
fn syscon_gives_the_time_of_its_build_as_text() {
    let expected = answer(b"200102030405");
    assert_eq!(Machine::new().exchange(&[0x11, 2]), expected);
}

#[test]
fn no_button_is_pressed() {
    let expected = answer(&[0xFF, 0x7F, 0x0F, 0x02]);
    assert_eq!(Machine::new().exchange(&[0x07, 2]), expected);
}

/// The pin is 1 before the first command in the service mode, and the program waits for an edge.
#[test]
fn an_answer_makes_an_edge_if_the_pin_is_1_before_the_request() {
    let mut machine = Machine::with_pins(READY);
    assert_eq!(machine.read(PIN_READ), READY);
    machine.write(PIN_ACKNOWLEDGE, READY);
    let expected = answer(&[0x78, 0x56, 0x34, 0x12]);
    assert_eq!(machine.exchange(&[0x01, 2]), expected);
    assert_eq!(machine.read(PIN_READ), 0);
}

/// A pressed button is 0.
#[test]
fn each_button_has_its_bit() {
    let buttons = [
        (Button::Up, 0),
        (Button::Right, 1),
        (Button::Down, 2),
        (Button::Left, 3),
        (Button::Triangle, 4),
        (Button::Circle, 5),
        (Button::Cross, 6),
        (Button::Square, 7),
        (Button::Select, 8),
        (Button::L, 9),
        (Button::R, 10),
        (Button::Start, 11),
        (Button::Home, 12),
        (Button::VolumeUp, 16),
        (Button::VolumeDown, 17),
        (Button::Display, 18),
        (Button::Sound, 19),
    ];
    let mut machine = Machine::new();
    for (button, bit) in buttons {
        machine
            .1
            .borrow_mut()
            .set_buttons([button].into_iter().collect());
        let expected = answer(&(0x020F_7FFF_u32 & !(1 << bit)).to_le_bytes());
        assert_eq!(machine.exchange(&[0x07, 2]), expected, "{button:?}");
    }
}

#[test]
fn a_released_button_is_not_pressed() {
    let mut machine = Machine::new();
    let pressed = [Button::Cross, Button::L].into_iter().collect();
    machine.1.borrow_mut().set_buttons(pressed);
    let both = answer(&[0xBF, 0x7D, 0x0F, 0x02]);
    assert_eq!(machine.exchange(&[0x07, 2]), both);
    machine.1.borrow_mut().set_buttons(Buttons::default());
    let none = answer(&[0xFF, 0x7F, 0x0F, 0x02]);
    assert_eq!(machine.exchange(&[0x07, 2]), none);
}

/// The bit is in the status byte, which is the first byte of each answer.
#[test]
fn each_answer_shows_the_power_switch() {
    let mut machine = Machine::new();
    let pressed = [Button::Power].into_iter().collect();
    machine.1.borrow_mut().set_buttons(pressed);
    for command in [&[0x07, 2][..], &[0x25, 10, 0, 0, 0, 0, 0, 0, 0, 0]] {
        let received = machine.exchange(command);
        assert_eq!(received[0], 0x10, "{command:x?}");
        let sum = received[..received[1].into()]
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        assert_eq!(received[usize::from(received[1])], !sum, "the checksum");
    }
    let buttons = machine.exchange(&[0x07, 2]);
    assert_eq!(buttons[3..7], [0xFF, 0x7F, 0x0F, 0x02], "no other button");
    machine.1.borrow_mut().set_buttons(Buttons::default());
    assert_eq!(machine.exchange(&[0x07, 2])[0], 0);
}

/// The buttons come first, and then the horizontal and the vertical position.
#[test]
fn syscon_gives_the_buttons_with_the_stick() {
    let mut machine = Machine::new();
    let center = answer(&[0xFF, 0x7F, 0x0F, 0x02, 0x80, 0x80]);
    assert_eq!(machine.exchange(&[0x08, 2]), center);
    let pressed = [Button::Cross].into_iter().collect();
    machine.1.borrow_mut().set_buttons(pressed);
    machine.1.borrow_mut().set_stick(Stick { x: 0, y: 0xFF });
    let moved = answer(&[0xBF, 0x7F, 0x0F, 0x02, 0x00, 0xFF]);
    assert_eq!(machine.exchange(&[0x08, 2]), moved);
}

#[test]
fn a_cold_start_has_no_power_state_and_no_resume() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x46, 2]), answer(&[0; 4]));
    assert_eq!(machine.exchange(&[0x0E, 2]), answer(&[0; 2]));
}

#[test]
fn syscon_accepts_a_voltage_and_sends_no_data() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x42, 5, 1, 0, 0x0B]), answer(&[]));
}

#[test]
fn syscon_reads_1_2_4_or_8_bytes_of_its_scratchpad() {
    let mut machine = Machine::new();
    for (selection, data) in [
        (0x7C, &[31][..]),
        (0x09, &[2, 3]),
        (0x22, &[8, 9, 10, 11]),
        (0x43, &[16, 17, 18, 19, 20, 21, 22, 23]),
    ] {
        let received = machine.exchange(&[0x24, 3, selection]);
        assert_eq!(received, answer(data), "{selection:#x}");
    }
}

#[test]
fn a_read_after_the_end_of_the_scratchpad_is_a_fault() {
    for selection in [0x7D, 0x80] {
        let fault = Machine::new().request_fault(&with_checksum(&[0x24, 3, selection]));
        let expected = unsupported("a scratchpad access with the selection", selection.into());
        assert_eq!(fault, expected);
    }
}

#[test]
fn syscon_accepts_the_switches_that_have_no_effect() {
    let mut machine = Machine::new();
    for (command, value) in [
        (0x31, 0x00),
        (0x31, 0x81),
        (0x31, 0xFF),
        (0x33, 0x00),
        (0x47, 0x50),
        (0x47, 0x90),
        (0x4B, 0x01),
        (0x32, 0x02),
        (0x32, 0x82),
        (0x34, 0x00),
    ] {
        let received = machine.exchange(&[command, 3, value]);
        assert_eq!(received, answer(&[]), "{command:#x} {value:#x}");
    }
}

#[test]
fn an_unknown_switch_value_is_a_fault() {
    for (command, value) in [
        (0x31, 0x01),
        (0x31, 0x80),
        (0x33, 0x04),
        (0x47, 0x01),
        (0x4B, 2),
        (0x4C, 2),
        (0x32, 0x03),
        (0x32, 0x81),
        (0x34, 2),
    ] {
        let fault = Machine::new().request_fault(&with_checksum(&[command, 3, value]));
        let expected = unsupported(
            "the switch command and value",
            u32::from_be_bytes([0, 0, command, value]),
        );
        assert_eq!(fault, expected);
    }
}

#[test]
fn the_temperature_and_the_power_supply_status_are_zero() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x05, 2]), answer(&[0; 2]));
    assert_eq!(machine.exchange(&[0x0B, 2]), answer(&[0]));
}

#[test]
fn syscon_accepts_a_battery_parameter_and_sends_no_data() {
    let mut machine = Machine::new();
    let received = machine.exchange(&[0x25, 10, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(received, answer(&[]));
}

#[test]
fn syscon_gives_the_last_battery_parameter() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x26, 2]), answer(&[0; 8]));
    machine.exchange(&[0x25, 10, 1, 2, 3, 4, 5, 6, 7, 8]);
    machine.exchange(&[0x25, 10, 8, 7, 6, 5, 4, 3, 2, 1]);
    let expected = answer(&[8, 7, 6, 5, 4, 3, 2, 1]);
    assert_eq!(machine.exchange(&[0x26, 2]), expected);
}

/// A game sends 0x08, and the menu sends 0x20. The menu of 3.52 sends 0x28.
#[test]
fn syscon_accepts_the_sleep_conditions_of_a_game_and_of_the_menu() {
    for condition in [0x08, 0x20, 0x28] {
        let mut machine = Machine::new();
        assert_eq!(machine.exchange(&[0x36, 3, condition]), answer(&[]));
    }
}

#[test]
fn a_sleep_with_an_unknown_condition_is_a_fault() {
    for condition in [0x00, 0x10, 0x18, 0x30] {
        let fault = Machine::new().request_fault(&with_checksum(&[0x36, 3, condition]));
        let value = 0x3600 | u32::from(condition);
        assert_eq!(fault, unsupported("the switch command and value", value));
    }
}

/// The IPL sends these commands after a sleep. The values are guesses.
#[test]
fn the_commands_after_a_sleep_show_no_battery() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x0F, 2]), answer(&[0xFF]));
    assert_eq!(machine.exchange(&[0x61, 2]), answer(&[0; 3]));
    assert_eq!(machine.exchange(&[0x67, 2]), answer(&[0; 2]));
}

/// The error is a guess. See docs/hardware/syscon.md#battery-memory
#[test]
fn the_memory_of_an_absent_battery_gives_an_error() {
    let mut machine = Machine::new();
    for address in [7, 9] {
        assert_eq!(
            machine.exchange(&[0x74, 3, address]),
            with_checksum(&[0, 3, 0x83])
        );
    }
    let warning = |address| Warning {
        device: "syscon",
        what: "gave an error for the memory of an absent battery, at".into(),
        value: address,
        count: 1,
    };
    assert_eq!(machine.0.warnings(), [warning(7), warning(9)]);
}

/// The forms with the parameter number are for a different syscon.
#[test]
fn a_parameter_number_is_a_fault() {
    for command in [&[0x26, 3, 0][..], &[0x25, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8]] {
        let fault = Machine::new().request_fault(&with_checksum(command));
        let expected = unsupported("this data length for command", command[0].into());
        assert_eq!(fault, expected);
    }
}

#[test]
fn the_ready_pin_follows_the_request_pin() {
    let mut machine = Machine::new();
    machine.put(&with_checksum(&[0x01, 2]));
    machine.write(CONTROL_1, PORT_ON);
    assert_eq!(machine.read(PIN_READ) & READY, 0);
    machine.write(PIN_SET, REQUEST);
    assert_eq!(machine.read(PIN_READ) & READY, READY);
    machine.write(PIN_CLEAR, REQUEST);
    assert_eq!(machine.read(PIN_READ) & READY, 0);
}

#[test]
fn a_pin_shows_the_power_of_the_umd_controller() {
    let mut machine = Machine::new();
    machine.write(PIN_INPUT, READY | UMD_ALIVE);
    assert_eq!(machine.read(PIN_READ) & UMD_ALIVE, 0);
    machine.exchange(&[0x4B, 3, 1]);
    assert_eq!(machine.read(PIN_READ) & UMD_ALIVE, UMD_ALIVE);
    machine.exchange(&[0x33, 3, 0]);
    assert_eq!(machine.read(PIN_READ) & UMD_ALIVE, UMD_ALIVE);
    machine.exchange(&[0x4B, 3, 0]);
    assert_eq!(machine.read(PIN_READ) & UMD_ALIVE, 0);
}

/// The storage has no sectors, because these tests do not read them.
struct EmptyStorage;

impl Storage for EmptyStorage {
    fn sector_count(&self) -> u32 {
        0
    }

    fn read_sector(&mut self, _: u32, _: &mut Sector) -> Result<(), StorageError> {
        Err(StorageError)
    }
}

/// Tells if the stick answers a packet.
fn has_answer(controller: &RefCell<MemoryStick>) -> bool {
    let mut memory = Memory::local_ram();
    let mut controller = controller.borrow_mut();
    // A reset, serial mode and the packet GET_INT.
    for (at, value) in [(0x3C, 1 << 15), (0x3C, 0x6017), (0x30, 0x7001)] {
        let result = controller.write_narrow(at, Narrow::Bits16, value, &mut memory);
        assert_eq!(result, Some(Ok(())));
    }
    let status = controller.read_narrow(0x38, Narrow::Bits16);
    status.unwrap().unwrap() & 1 << 8 == 0
}

#[test]
fn syscon_controls_the_power_of_the_memory_stick() {
    let mut machine = Machine::new();
    let controller = Rc::new(RefCell::new(MemoryStick::default()));
    machine
        .1
        .borrow_mut()
        .connect_memory_stick(controller.clone());
    let stick = memory_stick::Stick::new(Box::new(EmptyStorage));
    controller.borrow_mut().insert(stick);
    assert!(!has_answer(&controller));
    for value in [1, 0, 1] {
        let received = machine.exchange(&[0x4C, 3, value]);
        assert_eq!(received, answer(&[]));
        assert_eq!(has_answer(&controller), value == 1);
    }
}

#[test]
fn a_bit_of_the_buttons_shows_the_memory_stick() {
    let mut machine = Machine::new();
    let controller = Rc::new(RefCell::new(MemoryStick::default()));
    machine
        .1
        .borrow_mut()
        .connect_memory_stick(controller.clone());
    let without_stick = machine.exchange(&[0x07, 2]);
    assert_eq!(without_stick, answer(&0x020F_7FFF_u32.to_le_bytes()));
    let stick = memory_stick::Stick::new(Box::new(EmptyStorage));
    controller.borrow_mut().insert(stick);
    let with_stick = machine.exchange(&[0x07, 2]);
    assert_eq!(with_stick, answer(&0x022F_7FFF_u32.to_le_bytes()));
}

#[test]
fn an_unknown_command_is_a_fault() {
    let fault = Machine::new().request_fault(&with_checksum(&[0x99, 2]));
    assert_eq!(fault, unsupported("the command", 0x99));
}

#[test]
fn a_known_command_with_an_incorrect_length_is_a_fault() {
    let fault = Machine::new().request_fault(&with_checksum(&[0x01, 3, 0]));
    assert_eq!(fault, unsupported("this data length for command", 0x01));
}

#[test]
fn an_incorrect_checksum_is_a_fault() {
    let fault = Machine::new().request_fault(&[0x01, 2, 0]);
    assert_eq!(fault, unsupported("the damaged command", 0x01));
}

#[test]
fn a_request_with_no_command_is_a_fault() {
    let fault = Machine::new().request_fault(&[]);
    assert_eq!(
        fault,
        unsupported("a request with this number of bytes:", 0)
    );
}

#[test]
fn a_request_while_the_port_is_off_is_a_fault() {
    let mut machine = Machine::new();
    machine.put(&with_checksum(&[0x01, 2]));
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "a request with control value",
        value: PORT_OFF,
    };
    assert_eq!(machine.write_fault(PIN_SET, REQUEST), fault);
}

#[test]
fn the_port_status_shows_the_two_queues() {
    let mut machine = Machine::new();
    assert_eq!(machine.read(STATUS), 0b0011);
    machine.write(DATA, 0);
    assert_eq!(machine.read(STATUS), 0b0010);
    for _ in 1..8 {
        machine.write(DATA, 0);
    }
    assert_eq!(machine.read(STATUS), 0b0000);
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "data for a full queue:",
        value: 7,
    };
    assert_eq!(machine.write_fault(DATA, 7), fault);
}

#[test]
fn old_data_in_the_port_makes_an_overrun() {
    let mut machine = Machine::new();
    for _ in 0..2 {
        machine.put(&with_checksum(&[0x11, 2]));
        machine.write(CONTROL_1, PORT_ON);
        machine.write(PIN_SET, REQUEST);
        machine.write(PIN_CLEAR, REQUEST);
    }
    assert_eq!(machine.read(RAW_INTERRUPTS) & OVERRUN, OVERRUN);
    assert_eq!(machine.take().len(), 16);
    machine.write(INTERRUPT_CLEAR, 3);
    assert_eq!(machine.read(RAW_INTERRUPTS) & OVERRUN, 0);
}

#[test]
fn a_different_port_mode_is_a_fault() {
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "the control 0 value",
        value: 0xC7,
    };
    assert_eq!(Machine::new().write_fault(CONTROL_0, 0xC7), fault);
}

#[test]
fn a_program_can_change_the_scratchpad() {
    let mut machine = Machine::new();
    for (selection, data) in [
        (0x7C, &[0xA0][..]),
        (0x09, &[0xA1, 0xA2]),
        (0x22, &[0xA3, 0xA4, 0xA5, 0xA6]),
        (0x43, &[1, 2, 3, 4, 5, 6, 7, 8]),
    ] {
        let length = data.len() as u8 + 3;
        let request = [&[0x23, length, selection], data].concat();
        assert_eq!(machine.exchange(&request), answer(&[]), "{selection:#x}");
        let received = machine.exchange(&[0x24, 3, selection]);
        assert_eq!(received, answer(data), "{selection:#x}");
    }
    assert_eq!(machine.exchange(&[0x24, 3, 0x04]), answer(&[1]));
}

/// The program can then see that there is new data for the next run.
#[test]
fn syscon_counts_only_the_commands_that_change_its_kept_data() {
    let mut machine = Machine::new();
    let write = [0x23, 4, 0x7C, 5];
    let set_clock = [0x20, 6, 0x10, 0x32, 0x54, 0x76];
    let set_alarm = [0x22, 6, 0x10, 0x32, 0x54, 0x76];
    for (count, command) in (1..).zip([&write[..], &set_clock, &set_alarm]) {
        machine.exchange(command);
        assert_eq!(machine.1.borrow().write_count(), count, "{command:x?}");
    }
    machine.0.advance(2 * HALF_SECOND);
    machine.exchange(&write);
    machine.exchange(&[0x24, 3, 0x7C]);
    assert_eq!(machine.1.borrow().write_count(), 3);
}

#[test]
fn an_incorrect_scratchpad_write_is_a_fault() {
    let fault = Machine::new().request_fault(&with_checksum(&[0x23, 4, 0x80, 1]));
    let expected = unsupported("a scratchpad access with the selection", 0x80);
    assert_eq!(fault, expected);
    let fault = Machine::new().request_fault(&with_checksum(&[0x23, 4, 0x09, 1]));
    let expected = unsupported("this data length for command", 0x23);
    assert_eq!(fault, expected);
}

const HALF_SECOND: u32 = 111_000_000;
const NO_ALARM: [u8; 4] = [0xFF; 4];

#[test]
fn the_clock_counts_half_seconds() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x09, 2]), answer(&[0; 4]));
    machine.0.advance(HALF_SECOND - 1);
    assert_eq!(machine.exchange(&[0x09, 2]), answer(&[0; 4]));
    machine.0.advance(1);
    assert_eq!(machine.exchange(&[0x09, 2]), answer(&[1, 0, 0, 0]));
    machine.0.advance(3 * HALF_SECOND);
    assert_eq!(machine.exchange(&[0x09, 2]), answer(&[4, 0, 0, 0]));
}

#[test]
fn a_new_clock_value_continues_from_there() {
    let mut machine = Machine::new();
    machine.0.advance(HALF_SECOND - 1);
    let request = [0x20, 6, 0xFF, 0xFF, 0x34, 0x12];
    assert_eq!(machine.exchange(&request), answer(&[]));
    machine.0.advance(HALF_SECOND - 1);
    let same = answer(&[0xFF, 0xFF, 0x34, 0x12]);
    assert_eq!(machine.exchange(&[0x09, 2]), same);
    machine.0.advance(1);
    let next = answer(&[0x00, 0x00, 0x35, 0x12]);
    assert_eq!(machine.exchange(&[0x09, 2]), next);
}

fn save(mut state: KeptState) -> Vec<u8> {
    let mut section = Section::save("syscon");
    section.value(&mut state).unwrap();
    section.into_bytes()
}

fn load(bytes: &[u8]) -> Result<KeptState, StateError> {
    let mut state = KeptState::default();
    let mut section = Section::load("syscon", bytes);
    section.value(&mut state)?;
    section.end()?;
    Ok(state)
}

/// See docs/formats/syscon-state.md
#[test]
fn a_different_console_continues_from_the_kept_state() {
    let mut first = Machine::new();
    first.exchange(&[0x20, 6, 7, 0, 0, 0]);
    first.exchange(&[0x22, 6, 9, 0, 0, 0]);
    first.exchange(&[0x23, 4, 0, 0x5A]);
    first.0.advance(HALF_SECOND - 1);
    first.exchange(&[0x09, 2]);

    let bytes = save(first.1.borrow().kept_state());
    let mut second = Machine::new();
    let state = load(&bytes).unwrap();
    second.1.borrow_mut().restore(&state);
    assert_eq!(second.exchange(&[0x09, 2]), answer(&[7, 0, 0, 0]));
    assert_eq!(second.exchange(&[0x0A, 2]), answer(&[9, 0, 0, 0]));
    assert_eq!(second.exchange(&[0x24, 3, 0]), answer(&[0x5A]));
    second.0.advance(1);
    assert_eq!(second.exchange(&[0x09, 2]), answer(&[8, 0, 0, 0]));
}

#[test]
fn the_kept_clock_can_move_while_the_console_is_off() {
    let state = |half_seconds: u32, cycles: u32| {
        let mut bytes = [0xFF; 44];
        bytes[..4].copy_from_slice(&half_seconds.to_le_bytes());
        bytes[4..8].copy_from_slice(&cycles.to_le_bytes());
        load(&bytes).unwrap()
    };
    let last = HALF_SECOND - 222;
    for (before, micros, after) in [
        (state(7, 5), 0, state(7, 5)),
        (state(7, last), 1, state(8, 0)),
        (state(7, last), 1_500_002, state(11, 222)),
        (state(u32::MAX, 0), 500_000, state(0, 0)),
    ] {
        let mut moved = before;
        moved.add_time(Duration::from_micros(micros));
        assert_eq!(moved, after, "{micros} microseconds");
    }
}

#[test]
fn a_kept_state_has_less_than_a_full_half_second() {
    let state = |cycles: u32| {
        let mut bytes = [0; 44];
        bytes[4..8].copy_from_slice(&cycles.to_le_bytes());
        load(&bytes).map(|state| save(state) == bytes)
    };
    assert_eq!(state(HALF_SECOND - 1), Ok(true));
    let error = state(HALF_SECOND).unwrap_err();
    assert!(error.to_string().contains("a part of a half second"));
}

#[test]
fn the_alarm_is_off_until_a_program_sets_it() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x0A, 2]), answer(&NO_ALARM));
    let off = [&[0x22, 6], &NO_ALARM[..]].concat();
    assert_eq!(machine.exchange(&off), answer(&[]));
    assert_eq!(machine.0.warnings(), []);
    assert_eq!(machine.exchange(&[0x22, 6, 8, 0, 0, 0]), answer(&[]));
    assert_eq!(machine.exchange(&[0x0A, 2]), answer(&[8, 0, 0, 0]));
    let warning = Warning {
        device: "syscon",
        what: "the alarm does not ring at".into(),
        value: 8,
        count: 1,
    };
    assert_eq!(machine.0.warnings(), [warning]);
}

/// See docs/hardware/syscon.md#power-of-the-parts
#[test]
fn syscon_accepts_the_power_command_with_three_bytes() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x45, 5, 2, 0, 0x80]), answer(&[]));
    assert_eq!(machine.exchange(&[0x45, 5, 2, 0, 0]), answer(&[]));
    let fault = Machine::new().request_fault(&with_checksum(&[0x45, 3, 1]));
    assert_eq!(fault, unsupported("this data length for command", 0x45));
}
