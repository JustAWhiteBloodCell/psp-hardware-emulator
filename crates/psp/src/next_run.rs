//! The files that keep data of the console for the next run.

use crate::{
    nand_changes::NandChanges,
    syscon_state::{LastRun, SysconState},
};
use psp_core::{machine::Machine, syscon::KeptState};
use std::{error::Error, fs, time::SystemTime};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The options of the user.
#[derive(Default)]
pub struct Options<'a> {
    /// The file that keeps the changes to the NAND.
    pub nand_changes: Option<&'a str>,
    /// The file that keeps the clock and the memory of syscon.
    pub syscon_state: Option<&'a str>,
    pub adds_closed_time: bool,
}

/// The run writes these files at its end.
pub struct NextRun {
    nand_changes: Option<NandChanges>,
    syscon_state: Option<SysconState>,
}

impl Options<'_> {
    pub fn examine(&self) -> Result<()> {
        if self.adds_closed_time && self.syscon_state.is_none() {
            return Err("--add-closed-time needs --syscon-state".into());
        }
        Ok(())
    }

    /// A saved state already has the data of these files, so the two together are an error.
    pub fn examine_with_state(&self) -> Result<()> {
        let files = [
            ("--nand-changes", self.nand_changes),
            ("--syscon-state", self.syscon_state),
        ];
        for (option, file) in files {
            if let Some(file) = file
                && fs::exists(file)?
            {
                let reason = "because the state already has this data";
                return Err(format!("{file}: {option} needs a new file, {reason}").into());
            }
        }
        Ok(())
    }

    /// Gives the data of the last run to the machine. `nand` is the image.
    pub fn continue_last_run(&self, nand: &str, machine: &mut Machine) -> Result<NextRun> {
        let open = |file| NandChanges::open(file, nand);
        let nand_changes = self.nand_changes.map(open).transpose()?;
        if let Some(changes) = &nand_changes {
            machine.nand.apply(changes.pages());
        }
        let syscon_state = self.syscon_state.map(SysconState::open).transpose()?;
        if let Some(last_run) = syscon_state.as_ref().and_then(SysconState::last_run) {
            machine.set_syscon_state(&self.state_at_start(last_run));
        }
        Ok(NextRun {
            nand_changes,
            syscon_state,
        })
    }

    /// The time of the host changes the run only with the option of the user.
    fn state_at_start(&self, last_run: &LastRun) -> KeptState {
        let mut state = last_run.state.clone();
        if self.adds_closed_time {
            match last_run.closed_time(SystemTime::now()) {
                Ok(time) => state.add_time(time),
                Err(difference) => eprintln!(
                    "warning: the time of the host went back by {} seconds, so the clock of \
                     the console continues from the last run",
                    difference.as_secs()
                ),
            }
        }
        state
    }
}

impl NextRun {
    /// Writes each file, also after an error of a different one.
    pub fn save(&self, machine: &mut Machine) -> Vec<Result<()>> {
        let nand = self.nand_changes.as_ref();
        let syscon = self.syscon_state.as_ref();
        vec![
            nand.map_or(Ok(()), |file| file.save(&machine.nand.changes())),
            syscon.map_or(Ok(()), |file| {
                file.save(&machine.syscon_state(), SystemTime::now())
            }),
        ]
    }
}
