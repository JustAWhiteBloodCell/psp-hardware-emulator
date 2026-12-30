//! The commands of syscon. See docs/hardware/syscon.md#commands.

use super::{Power, clock::Clock};
use crate::{
    ata_drive::AtaDrive,
    buttons::{Button, Buttons, Stick},
    fault::Fault,
    memory_stick::MemoryStick,
    saved_state::{Section, StateError, Value},
};
use std::{cell::RefCell, rc::Rc};

const GET_VERSION: u8 = 0x01;
const GET_TEMPERATURE: u8 = 0x05;
const GET_BUTTONS: u8 = 0x07;
const GET_BUTTONS_AND_STICK: u8 = 0x08;
const GET_CLOCK: u8 = 0x09;
const GET_ALARM: u8 = 0x0A;
const GET_POWER_SUPPLY: u8 = 0x0B;
const GET_START_REASON: u8 = 0x0E;
const GET_START_REQUEST: u8 = 0x0F;
const GET_BUILD_TIME: u8 = 0x11;
const SET_CLOCK: u8 = 0x20;
const SET_ALARM: u8 = 0x22;
const WRITE_SCRATCHPAD: u8 = 0x23;
const READ_SCRATCHPAD: u8 = 0x24;
const SET_PARAMETER: u8 = 0x25;
const GET_PARAMETER: u8 = 0x26;
const SET_WATCHDOG: u8 = 0x31;
const RESET_DEVICE: u8 = 0x32;
const SET_STICK_POLLING: u8 = 0x33;
const SET_REMOTE_POWER: u8 = 0x34;
const SWITCH_OFF: u8 = 0x35;
const SLEEP: u8 = 0x36;
const GET_POMMEL_VERSION: u8 = 0x40;
const SET_VOLTAGE: u8 = 0x42;
const SET_POWER: u8 = 0x45;
const GET_POWER_STATUS: u8 = 0x46;
const SET_LEDS: u8 = 0x47;
const SET_UMD_POWER: u8 = 0x4B;
const SET_MEMORY_STICK_POWER: u8 = 0x4C;
const GET_BATTERY_CAPACITY: u8 = 0x61;
/// See docs/hardware/syscon.md#battery-memory
const READ_BATTERY_MEMORY: u8 = 0x74;
const GET_FULL_CAPACITY: u8 = 0x67;

/// Bit 0 without and with bit 6. See docs/hardware/syscon.md#reset-of-the-main-chip
const RESET_MAIN_CHIP: [u8; 2] = [0x01, 0x41];
const RESET_UMD: u8 = 1 << 1;
/// The drive stays in its reset until the next command with `RESET_UMD` only.
const HOLD_UMD: u8 = RESET_MODE | RESET_UMD;
const RESET_MODE: u8 = 1 << 7;
const LED_BITS: u8 = 0xF0;
const WATCHDOG_OFF: u8 = 0;
const WATCHDOG_ON: u8 = 1 << 7;

const HEADER_SIZE: usize = 2;
const ANSWER_HEADER_SIZE: u8 = 3;
const SUCCESS: u8 = 0x82;
const ERROR: u8 = 0x83;
const PADDING: u8 = 0xFF;

/// This bit of the status byte is 1 while the user holds the power switch.
const POWER_SWITCH_ON: u8 = 1 << 4;

/// A pressed button is 0.
const NO_BUTTONS: u32 = 0x020F_7FFF;
/// The bit is 1 if there is a stick.
const HAS_MEMORY_STICK: u32 = 1 << 21;
const RESUME: u16 = 1 << 7;
const AFTER_RESET: u16 = 1 << 2;
/// A game uses the first one, and the menu the second one. The menu of 3.52 uses the bits of the two.
/// We do not know the difference.
/// See docs/hardware/syscon.md#sleep
const SLEEP_CONDITIONS: [u8; 3] = [0x08, 0x20, 0x28];
const NO_POWER_STATUS: u32 = 0;
const NO_TEMPERATURE: u16 = 0;
const NO_START_REQUEST: u8 = 0xFF;
const NO_BATTERY: u8 = 0;
/// The status and the capacity.
const NO_CAPACITY: [u8; 3] = [0; 3];
const NO_FULL_CAPACITY: [u8; 2] = [0; 2];

/// The parts of the console that syscon reads and controls.
#[derive(Default)]
pub(crate) struct Connections {
    pub buttons: Buttons,
    pub stick: Stick,
    pub umd_has_power: bool,
    pub(super) memory_stick: Rc<RefCell<MemoryStick>>,
    pub(super) umd_drive: Rc<RefCell<AtaDrive>>,
    pub(super) clock: Clock,
    power: Power,
    /// The user still holds the switch that started the console. The main CPU does not see it.
    hides_switch: bool,
    /// The machine must do the reset before the end of the step.
    must_reset: bool,
    /// 0 is a cold start.
    start_reason: u16,
}

impl Connections {
    pub fn power(&self) -> Power {
        self.power
    }

    /// Tells the machine one time that it must reset the main chip.
    pub(super) fn take_reset(&mut self) -> bool {
        std::mem::take(&mut self.must_reset)
    }

    /// The main chip has no power, or it must start again.
    pub(super) fn stops_main_chip(&self) -> bool {
        self.power != Power::On || self.must_reset
    }

    /// The result code of a real syscon is different, but the program does not get it.
    fn reset_main_chip(&mut self, mode: u8) {
        self.must_reset = true;
        self.start_reason = AFTER_RESET;
        let what = "guessed which memories keep their data in the reset";
        self.clock.warn(what, mode.into());
    }

    /// Without power, only a new press of the power switch starts the console.
    pub fn set_buttons(&mut self, buttons: Buttons) {
        let is_press = buttons.has(Button::Power) && !self.buttons.has(Button::Power);
        self.buttons = buttons;
        self.hides_switch &= buttons.has(Button::Power);
        if self.power != Power::On && is_press {
            if self.power == Power::Asleep {
                self.start_reason = RESUME;
            }
            self.power = Power::On;
            self.hides_switch = true;
        }
    }

    /// The parts of the console stay, but `KeptState` has all other data that syscon keeps.
    pub(super) fn forget(&mut self) {
        *self = Self {
            buttons: self.buttons,
            stick: self.stick,
            memory_stick: self.memory_stick.clone(),
            umd_drive: self.umd_drive.clone(),
            power: self.power,
            ..Self::default()
        };
    }

    fn buttons(&self) -> [u8; 4] {
        let memory_stick = if self.memory_stick.borrow().has_stick() {
            HAS_MEMORY_STICK
        } else {
            0
        };
        (NO_BUTTONS & !self.buttons.bits() | memory_stick).to_le_bytes()
    }

    /// The first byte of each answer.
    fn status(&self) -> u8 {
        if self.buttons.has(Button::Power) && !self.hides_switch {
            POWER_SWITCH_ON
        } else {
            0
        }
    }

    /// Changes a part that we emulate. `execute` already refused the unknown commands.
    fn switch(&mut self, command: u8, data: &[u8]) {
        match (command, data) {
            (SET_UMD_POWER, &[0]) => {
                self.umd_has_power = false;
                self.umd_drive.borrow_mut().reset();
            }
            (SET_UMD_POWER, _) => self.umd_has_power = true,
            (RESET_DEVICE, &[HOLD_UMD]) => self.umd_drive.borrow_mut().reset(),
            (SET_MEMORY_STICK_POWER, &[0]) => self.memory_stick.borrow_mut().switch_off(),
            (SET_MEMORY_STICK_POWER, _) => self.memory_stick.borrow_mut().switch_on(),
            (RESET_DEVICE, &[mode]) if RESET_MAIN_CHIP.contains(&mode) => {
                self.reset_main_chip(mode);
            }
            (SWITCH_OFF, _) => self.power = Power::Off,
            (SLEEP, _) => self.power = Power::Asleep,
            _ => {}
        }
    }
}

/// The data that is different between models of the console.
pub struct Syscon {
    pub version: u32,
    /// The year, month, day, hour and minute as digits.
    pub build_time: [u8; 12],
    /// The chip that controls the power supply.
    pub pommel_version: u32,
    /// Memory that keeps its contents while the console is off.
    pub scratchpad: [u8; 32],
    /// The settings of the battery. The firmware reads them again before a sleep.
    pub parameter: [u8; 8],
}

impl Syscon {
    /// `KeptState` has all data that the chip keeps, and the model stays.
    pub(super) fn forget(&mut self) {
        let Self {
            version: _,
            build_time: _,
            pommel_version: _,
            scratchpad,
            parameter,
        } = self;
        *scratchpad = [0; 32];
        *parameter = [0; 8];
    }

    /// The answer always has an even number of bytes.
    pub(super) fn exchange(
        &mut self,
        request: &[u8],
        connections: &mut Connections,
    ) -> Result<Vec<u8>, Fault> {
        let (command, data) = parse(request)?;
        if let (READ_BATTERY_MEMORY, &[address]) = (command, data) {
            let what = "gave an error for the memory of an absent battery, at";
            connections.clock.warn(what, address.into());
            return Ok(pack(connections.status(), ERROR, &[]));
        }
        let answer = self.execute(command, data, connections)?;
        connections.switch(command, data);
        Ok(pack(connections.status(), SUCCESS, &answer))
    }

    fn execute(
        &mut self,
        command: u8,
        data: &[u8],
        connections: &mut Connections,
    ) -> Result<Vec<u8>, Fault> {
        match (command, data) {
            (GET_VERSION, []) => Ok(self.version.to_le_bytes().to_vec()),
            (GET_BUTTONS, []) => Ok(connections.buttons().to_vec()),
            (GET_BUTTONS_AND_STICK, []) => {
                let Stick { x, y } = connections.stick;
                Ok([&connections.buttons()[..], &[x, y]].concat())
            }
            (GET_START_REASON, []) => Ok(connections.start_reason.to_le_bytes().to_vec()),
            (GET_START_REQUEST, []) => Ok(vec![NO_START_REQUEST]),
            (GET_POMMEL_VERSION, []) => Ok(self.pommel_version.to_le_bytes().to_vec()),
            (GET_BUILD_TIME, []) => Ok(self.build_time.to_vec()),
            (GET_TEMPERATURE, []) => Ok(NO_TEMPERATURE.to_le_bytes().to_vec()),
            (GET_CLOCK, []) => Ok(connections.clock.half_seconds().to_le_bytes().to_vec()),
            (GET_ALARM, []) => Ok(connections.clock.alarm().to_le_bytes().to_vec()),
            (SET_CLOCK, &[a, b, c, d]) => {
                connections.clock.set(u32::from_le_bytes([a, b, c, d]));
                Ok(Vec::new())
            }
            (SET_ALARM, &[a, b, c, d]) => {
                connections
                    .clock
                    .set_alarm(u32::from_le_bytes([a, b, c, d]));
                Ok(Vec::new())
            }
            (GET_POWER_SUPPLY, []) => Ok(vec![NO_BATTERY]),
            (GET_BATTERY_CAPACITY, []) => Ok(NO_CAPACITY.to_vec()),
            (GET_FULL_CAPACITY, []) => Ok(NO_FULL_CAPACITY.to_vec()),
            (READ_SCRATCHPAD, &[selection]) => Ok(self.scratchpad(selection)?.to_vec()),
            (WRITE_SCRATCHPAD, [selection, bytes @ ..]) => self.write_scratchpad(*selection, bytes),
            (GET_POWER_STATUS, []) => Ok(NO_POWER_STATUS.to_le_bytes().to_vec()),
            // We have no battery, so its limits have no effect.
            (SET_PARAMETER, bytes) if bytes.len() == self.parameter.len() => {
                self.parameter.copy_from_slice(bytes);
                Ok(Vec::new())
            }
            (GET_PARAMETER, []) => Ok(self.parameter.to_vec()),
            (SWITCH_OFF, []) => Ok(Vec::new()),
            // The voltage has no effect on the emulator.
            (SET_VOLTAGE, [_, _, _]) => Ok(Vec::new()),
            // The parts always have power. See docs/hardware/syscon.md#power-of-the-parts
            (SET_POWER, [_, _, _]) => Ok(Vec::new()),
            (
                SET_WATCHDOG
                | RESET_DEVICE
                | SET_STICK_POLLING
                | SET_REMOTE_POWER
                | SLEEP
                | SET_LEDS
                | SET_UMD_POWER
                | SET_MEMORY_STICK_POWER,
                &[value],
            ) => accept_switch(command, value),
            (
                GET_VERSION
                | GET_TEMPERATURE
                | GET_BUTTONS
                | GET_BUTTONS_AND_STICK
                | GET_CLOCK
                | GET_ALARM
                | SET_CLOCK
                | SET_ALARM
                | GET_POWER_SUPPLY
                | GET_START_REASON
                | GET_START_REQUEST
                | GET_BATTERY_CAPACITY
                | GET_FULL_CAPACITY
                | GET_BUILD_TIME
                | GET_POMMEL_VERSION
                | WRITE_SCRATCHPAD
                | READ_SCRATCHPAD
                | SET_PARAMETER
                | GET_PARAMETER
                | SWITCH_OFF
                | SET_WATCHDOG
                | RESET_DEVICE
                | SET_STICK_POLLING
                | SET_REMOTE_POWER
                | SLEEP
                | SET_VOLTAGE
                | SET_POWER
                | GET_POWER_STATUS
                | SET_LEDS
                | SET_UMD_POWER
                | SET_MEMORY_STICK_POWER,
                _,
            ) => Err(incorrect_length(command)),
            _ => Err(unsupported("the command", command.into())),
        }
    }

    /// Bits 0 and 1 of the selection give the size, and the other bits give the first byte.
    fn scratchpad(&mut self, selection: u8) -> Result<&mut [u8], Fault> {
        let start = usize::from(selection >> 2);
        let end = start + (1 << (selection & 3));
        self.scratchpad.get_mut(start..end).ok_or(unsupported(
            "a scratchpad access with the selection",
            selection.into(),
        ))
    }

    fn write_scratchpad(&mut self, selection: u8, bytes: &[u8]) -> Result<Vec<u8>, Fault> {
        let cells = self.scratchpad(selection)?;
        if cells.len() != bytes.len() {
            return Err(incorrect_length(WRITE_SCRATCHPAD));
        }
        cells.copy_from_slice(bytes);
        Ok(Vec::new())
    }
}

/// The two switches for the UMD and the Memory Stick change a part that we emulate. Only the
/// known bits are correct.
fn accept_switch(command: u8, value: u8) -> Result<Vec<u8>, Fault> {
    let is_known = match command {
        RESET_DEVICE => RESET_MAIN_CHIP.contains(&value) || value & !RESET_MODE == RESET_UMD,
        SET_WATCHDOG => value == WATCHDOG_OFF || value > WATCHDOG_ON,
        SET_LEDS => value & !LED_BITS == 0,
        SLEEP => SLEEP_CONDITIONS.contains(&value),
        _ => value <= 1,
    };
    if is_known {
        Ok(Vec::new())
    } else {
        let command_and_value = u32::from(command) << 8 | u32::from(value);
        Err(unsupported(
            "the switch command and value",
            command_and_value,
        ))
    }
}

/// Examine the length and the checksum, and give the command and its data.
fn parse(request: &[u8]) -> Result<(u8, &[u8]), Fault> {
    let &[command, length, ..] = request else {
        return Err(unsupported(
            "a request with this number of bytes:",
            request.len() as u32,
        ));
    };
    let length = usize::from(length);
    let is_correct = length >= HEADER_SIZE
        && request
            .get(length)
            .is_some_and(|&sum| sum == checksum(&request[..length]));
    if is_correct {
        Ok((command, &request[HEADER_SIZE..length]))
    } else {
        Err(unsupported("the damaged command", command.into()))
    }
}

fn pack(status: u8, result: u8, data: &[u8]) -> Vec<u8> {
    let length = ANSWER_HEADER_SIZE + data.len() as u8;
    let mut answer = vec![status, length, result];
    answer.extend(data);
    answer.push(checksum(&answer));
    if answer.len() % 2 == 1 {
        answer.push(PADDING);
    }
    answer
}

fn checksum(bytes: &[u8]) -> u8 {
    !bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte))
}

fn incorrect_length(command: u8) -> Fault {
    unsupported("this data length for command", command.into())
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "syscon",
        what,
        value,
    }
}

impl Value for Syscon {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The model of the console gives these three.
            version: _,
            build_time: _,
            pommel_version: _,
            scratchpad,
            parameter,
        } = self;
        section.value(scratchpad)?;
        section.value(parameter)
    }
}

impl Value for Connections {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            buttons,
            stick,
            umd_has_power,
            // The slots on the bus save them.
            memory_stick: _,
            umd_drive: _,
            clock,
            power,
            hides_switch,
            // It is always false between two steps.
            must_reset: _,
            start_reason,
        } = self;
        section.value(buttons)?;
        section.value(stick)?;
        section.value(umd_has_power)?;
        section.value(clock)?;
        section.value(power)?;
        section.value(hides_switch)?;
        section.value(start_reason)
    }
}
