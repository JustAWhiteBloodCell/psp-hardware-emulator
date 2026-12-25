//! Selects the frames in which the program writes a file during a run.
//! See docs/design.md#files-during-the-run

use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Two seconds of the console.
const QUIET_FRAMES: u32 = 120;
/// Thirty seconds, for a device that always gets new writes.
const MOST_FRAMES: u32 = 1800;

/// A file with the data of one device.
pub struct LiveFile<F> {
    file: F,
    write_count: u64,
    has_new_data: bool,
    wait: Option<Wait>,
    /// The last write of the file had this error.
    error: Option<String>,
}

/// The frames after the first write and after the last write.
#[derive(Clone, Copy, Default)]
struct Wait {
    all: u32,
    quiet: u32,
}

impl<F> LiveFile<F> {
    /// The file already has the data of these writes.
    pub fn new(file: F, write_count: u64) -> Self {
        Self {
            file,
            write_count,
            has_new_data: false,
            wait: None,
            error: None,
        }
    }

    pub fn file(&self) -> &F {
        &self.file
    }

    /// The device has different data, also if its number of writes is the same.
    pub fn replace_data(&mut self) {
        self.has_new_data = true;
    }

    /// Gives an error only one time, until the next correct write of the file.
    pub fn end_frame(
        &mut self,
        write_count: u64,
        save: impl FnOnce(&F) -> Result<()>,
    ) -> Result<()> {
        self.has_new_data |= write_count != self.write_count;
        self.write_count = write_count;
        self.wait = Wait::after_frame(self.wait, self.has_new_data);
        self.has_new_data = false;
        if self.wait.is_some_and(Wait::is_complete) {
            self.wait = None;
            let result = save(&self.file);
            self.examine(result)
        } else {
            Ok(())
        }
    }

    /// After an error, the program tries again.
    fn examine(&mut self, result: Result<()>) -> Result<()> {
        let last = self.error.take();
        let Err(error) = result else {
            return Ok(());
        };
        self.has_new_data = true;
        let text = error.to_string();
        let is_known = last.as_ref() == Some(&text);
        self.error = Some(text);
        if is_known { Ok(()) } else { Err(error) }
    }
}

impl Wait {
    fn after_frame(wait: Option<Self>, has_new_data: bool) -> Option<Self> {
        match wait {
            None => has_new_data.then(Self::default),
            Some(Self { all, quiet }) => Some(Self {
                all: all + 1,
                quiet: if has_new_data { 0 } else { quiet + 1 },
            }),
        }
    }

    fn is_complete(self) -> bool {
        self.quiet >= QUIET_FRAMES || self.all >= MOST_FRAMES
    }
}
