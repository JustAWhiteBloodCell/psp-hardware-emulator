//! Keeps the clock and the memory of syscon in a file. See docs/formats/syscon-state.md

use console_files::kept_file::{Format, KeptFile, Result};
use psp_core::{
    saved_state::{Section, StateError},
    syscon::KeptState,
};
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
        let mut section = Section::save(FORMAT.data);
        transfer(
            &mut section,
            &mut state.clone(),
            &mut (time.as_micros() as u64),
        )?;
        self.file.save(&section.into_bytes())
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

fn decode(data: &[u8]) -> Result<LastRun> {
    let mut section = Section::load(FORMAT.data, data);
    let (mut state, mut time) = Default::default();
    transfer(&mut section, &mut state, &mut time)?;
    section.end()?;
    let end = UNIX_EPOCH
        .checked_add(Duration::from_micros(time))
        .ok_or("the time of the host is too large")?;
    Ok(LastRun { state, end })
}

/// Saves or loads the data. `time` is in microseconds.
fn transfer(
    section: &mut Section<'_>,
    state: &mut KeptState,
    time: &mut u64,
) -> std::result::Result<(), StateError> {
    section.value(state)?;
    section.value(time)
}
