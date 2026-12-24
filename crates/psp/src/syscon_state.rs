//! Keeps the clock and the memory of syscon in a file. See docs/formats/syscon-state.md

use crate::kept_file::{Format, KeptFile, Result};
use psp_core::syscon::KeptState;

const FORMAT: Format = Format {
    magic: *b"PSPCLOCK",
    version: 1,
    data: "syscon state",
};

pub struct SysconState {
    file: KeptFile,
    state: Option<KeptState>,
}

impl SysconState {
    pub fn open(file: &str) -> Result<Self> {
        let (file, state) = KeptFile::open(file, FORMAT, decode)?;
        Ok(Self { file, state })
    }

    /// The state at the end of the last run. If there is no file, there is no state.
    pub fn state(&self) -> Option<&KeptState> {
        self.state.as_ref()
    }

    pub fn save(&self, state: &KeptState) -> Result<()> {
        self.file.save(&state.to_bytes())
    }
}

fn decode(data: &[u8]) -> Result<KeptState> {
    data.try_into()
        .ok()
        .and_then(KeptState::from_bytes)
        .ok_or("the state is damaged".into())
}
