//! The commands of syscon. See docs/hardware/syscon.md#commands.

use crate::fault::Fault;

const GET_VERSION: u8 = 0x01;
const GET_BUTTONS: u8 = 0x07;
const GET_START_REASON: u8 = 0x0E;
const GET_BUILD_TIME: u8 = 0x11;
const SET_VOLTAGE: u8 = 0x42;
const GET_POWER_STATUS: u8 = 0x46;

const HEADER_SIZE: usize = 2;
const ANSWER_HEADER_SIZE: u8 = 3;
const NO_STATUS: u8 = 0;
const SUCCESS: u8 = 0x82;
const PADDING: u8 = 0xFF;

/// Most buttons are 0 when a person presses them.
const NO_BUTTONS: u32 = 0x020F_7FFF;
const COLD_START: u16 = 0;
const NO_POWER_STATUS: u32 = 0;

/// The data that is different between models of the console.
pub struct Syscon {
    pub version: u32,
    /// The year, month, day, hour and minute as digits.
    pub build_time: [u8; 12],
    /// Memory that keeps its contents while the console is off.
    pub scratchpad: [u8; 32],
}

impl Syscon {
    /// The answer always has an even number of bytes.
    pub(super) fn exchange(&self, request: &[u8]) -> Result<Vec<u8>, Fault> {
        let (command, data) = parse(request)?;
        let answer = self.execute(command, data)?;
        Ok(pack(&answer))
    }

    fn execute(&self, command: u8, data: &[u8]) -> Result<Vec<u8>, Fault> {
        match (command, data) {
            (GET_VERSION, []) => Ok(self.version.to_le_bytes().to_vec()),
            (GET_BUTTONS, []) => Ok(NO_BUTTONS.to_le_bytes().to_vec()),
            (GET_START_REASON, []) => Ok(COLD_START.to_le_bytes().to_vec()),
            (GET_BUILD_TIME, []) => Ok(self.build_time.to_vec()),
            (GET_POWER_STATUS, []) => Ok(NO_POWER_STATUS.to_le_bytes().to_vec()),
            // The voltage has no effect on the emulator.
            (SET_VOLTAGE, [_, _, _]) => Ok(Vec::new()),
            (
                GET_VERSION | GET_BUTTONS | GET_START_REASON | GET_BUILD_TIME | GET_POWER_STATUS
                | SET_VOLTAGE,
                _,
            ) => Err(unsupported("this data length for command", command.into())),
            _ => Err(unsupported("the command", command.into())),
        }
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

fn pack(data: &[u8]) -> Vec<u8> {
    let length = ANSWER_HEADER_SIZE + data.len() as u8;
    let mut answer = vec![NO_STATUS, length, SUCCESS];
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

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "syscon",
        what,
        value,
    }
}
