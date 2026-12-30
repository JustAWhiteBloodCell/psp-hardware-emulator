//! The emulator waits for the main thread, and the main thread possibly waits for the GPU. If the main
//! thread completes nothing, the program cannot end this wait, so it tells the user.
//! See docs/design.md#a-gpu-that-does-not-answer

use std::{
    sync::{
        Condvar, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvError, RecvTimeoutError},
    },
    time::Duration,
};

/// Without completed work in this time, the user gets the warning. One wait for a slow driver can need
/// 7 s.
const TIME: Duration = Duration::from_secs(20);

/// Counts the completed work of the other thread. A wait can be long only because there is much work.
#[derive(Debug, Default)]
pub struct Progress(AtomicU64);

impl Progress {
    pub fn add(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn count(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

fn warn() {
    eprintln!(
        "warning: the GPU does not answer. The program continues to wait. \
         Ctrl+\\ stops it immediately, without a save"
    );
}

/// Waits for an answer.
pub fn receive<T>(answer: &Receiver<T>, progress: &Progress) -> Result<T, RecvError> {
    receive_with(answer, progress, TIME, warn)
}

/// Waits while the condition is true.
pub fn wait_while<'a, T>(
    changed: &Condvar,
    contents: MutexGuard<'a, T>,
    is_early: impl FnMut(&mut T) -> bool,
    progress: &Progress,
) -> MutexGuard<'a, T> {
    wait_while_with(changed, contents, is_early, progress, TIME, warn)
}

/// Calls `tell` one time if the other thread completes nothing in one full `time`, and then waits
/// without a limit.
pub fn receive_with<T>(
    answer: &Receiver<T>,
    progress: &Progress,
    time: Duration,
    tell: impl FnOnce(),
) -> Result<T, RecvError> {
    loop {
        let count = progress.count();
        match answer.recv_timeout(time) {
            Ok(value) => return Ok(value),
            Err(RecvTimeoutError::Disconnected) => return Err(RecvError),
            Err(RecvTimeoutError::Timeout) if progress.count() != count => {}
            Err(RecvTimeoutError::Timeout) => {
                tell();
                return answer.recv();
            }
        }
    }
}

/// The same for a condition.
pub fn wait_while_with<'a, T>(
    changed: &Condvar,
    mut contents: MutexGuard<'a, T>,
    mut is_early: impl FnMut(&mut T) -> bool,
    progress: &Progress,
    time: Duration,
    tell: impl FnOnce(),
) -> MutexGuard<'a, T> {
    loop {
        let count = progress.count();
        let waited = changed.wait_timeout_while(contents, time, &mut is_early);
        let (now, result) = waited.unwrap_or_else(PoisonError::into_inner);
        contents = now;
        if !result.timed_out() {
            return contents;
        }
        if progress.count() == count {
            break;
        }
    }
    tell();
    let waited = changed.wait_while(contents, is_early);
    waited.unwrap_or_else(PoisonError::into_inner)
}
