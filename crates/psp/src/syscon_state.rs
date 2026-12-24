//! Keeps the clock and the memory of syscon in a file. See docs/formats/syscon-state.md

use crate::kept_file::{Format, KeptFile, Result, take};
use psp_core::syscon::KeptState;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FORMAT: Format = Format {
    magic: *b"PSPCLOCK",
    version: 1,
    data: "syscon state",
};

pub struct SysconState {
    file: KeptFile,
    last_run: Option<LastRun>,
}

pub struct LastRun {
    pub state: KeptState,
    /// The time of the host at the end.
    end: SystemTime,
}

impl SysconState {
    pub fn open(file: &str) -> Result<Self> {
        let decode = |data: &[u8]| decode(data).ok_or("the state is damaged".into());
        let (file, last_run) = KeptFile::open(file, FORMAT, decode)?;
        Ok(Self { file, last_run })
    }

    /// If there is no file, there was no last run.
    pub fn last_run(&self) -> Option<&LastRun> {
        self.last_run.as_ref()
    }

    /// `now` is the time of the host.
    pub fn save(&self, state: &KeptState, now: SystemTime) -> Result<()> {
        let time = now
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "the syscon state is not saved: the time of the host is before 1970")?;
        let time = (time.as_micros() as u64).to_le_bytes();
        self.file.save(&[&state.to_bytes()[..], &time].concat())
    }
}

impl LastRun {
    /// The time from the end of the run until `now`. If the time of the host went back, the
    /// error has the difference.
    pub fn closed_time(&self, now: SystemTime) -> std::result::Result<Duration, Duration> {
        now.duration_since(self.end)
            .map_err(|error| error.duration())
    }
}

fn decode(mut data: &[u8]) -> Option<LastRun> {
    let state = KeptState::from_bytes(&take(&mut data)?)?;
    let time = Duration::from_micros(u64::from_le_bytes(take(&mut data)?));
    let end = UNIX_EPOCH.checked_add(time)?;
    data.is_empty().then_some(LastRun { state, end })
}
