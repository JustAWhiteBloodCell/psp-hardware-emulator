//! A queue between two threads that has a limit for its items and for their bytes.
//! See docs/design.md#queue-of-the-renderer

use crate::long_wait::{self, Progress};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// The largest contents of a queue. An item that is larger than the bytes gets an empty queue.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub items: usize,
    pub bytes: usize,
}

pub struct Sender<T>(Arc<Queue<T>>);

pub struct Receiver<T>(Arc<Queue<T>>);

/// The other end does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closed;

#[derive(Debug, PartialEq, Eq)]
pub enum Received<T> {
    Item(T),
    /// No item came in the time.
    Nothing,
    /// The sender does not exist, and the queue is empty.
    Closed,
}

struct Queue<T> {
    contents: Mutex<Contents<T>>,
    limits: Limits,
    /// The sender waits for this.
    has_space: Condvar,
    /// The receiver waits for this.
    has_item: Condvar,
    progress: Arc<Progress>,
}

struct Contents<T> {
    items: VecDeque<(T, usize)>,
    bytes: usize,
    is_closed: bool,
}

pub fn bounded<T>(limits: Limits) -> (Sender<T>, Receiver<T>) {
    let queue = Arc::new(Queue {
        contents: Mutex::new(Contents {
            items: VecDeque::new(),
            bytes: 0,
            is_closed: false,
        }),
        limits,
        has_space: Condvar::new(),
        has_item: Condvar::new(),
        progress: Arc::default(),
    });
    (Sender(queue.clone()), Receiver(queue))
}

impl<T> Sender<T> {
    /// The work that the receiver completed.
    pub fn progress(&self) -> &Arc<Progress> {
        &self.0.progress
    }

    /// Waits while the queue has no space.
    pub fn send(&self, item: T, bytes: usize) -> Result<(), Closed> {
        let queue = &self.0;
        let is_full = |contents: &mut Contents<T>| {
            !contents.is_closed && !contents.has_space(bytes, queue.limits)
        };
        let mut contents =
            long_wait::wait_while(&queue.has_space, queue.lock(), is_full, &queue.progress);
        if contents.is_closed {
            return Err(Closed);
        }
        contents.items.push_back((item, bytes));
        contents.bytes += bytes;
        drop(contents);
        queue.has_item.notify_one();
        Ok(())
    }
}

impl<T> Receiver<T> {
    /// Each received item is progress. If the work for one item is long, count its parts too.
    pub fn progress(&self) -> &Arc<Progress> {
        &self.0.progress
    }

    /// Waits for an item, but not longer than this time.
    pub fn receive(&self, time: Duration) -> Received<T> {
        let queue = &self.0;
        let end = Instant::now() + time;
        let mut contents = queue.lock();
        loop {
            if let Some((item, bytes)) = contents.items.pop_front() {
                contents.bytes -= bytes;
                drop(contents);
                queue.progress.add();
                queue.has_space.notify_one();
                return Received::Item(item);
            }
            if contents.is_closed {
                return Received::Closed;
            }
            let rest = end.saturating_duration_since(Instant::now());
            if rest.is_zero() {
                return Received::Nothing;
            }
            let waited = queue.has_item.wait_timeout(contents, rest);
            contents = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl<T> Queue<T> {
    /// No code that has the lock can panic between two changes, so the contents are always correct.
    fn lock(&self) -> MutexGuard<'_, Contents<T>> {
        self.contents.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn close(&self) -> MutexGuard<'_, Contents<T>> {
        let mut contents = self.lock();
        contents.is_closed = true;
        self.has_space.notify_all();
        self.has_item.notify_all();
        contents
    }
}

impl<T> Contents<T> {
    fn has_space(&self, bytes: usize, limits: Limits) -> bool {
        self.items.is_empty()
            || self.items.len() < limits.items && self.bytes + bytes <= limits.bytes
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        drop(self.0.close());
    }
}

impl<T> Drop for Receiver<T> {
    /// An item can have a sender for an answer, so the items must go away too. If not, the other
    /// thread waits without an end.
    fn drop(&mut self) {
        let items = std::mem::take(&mut self.0.close().items);
        drop(items);
    }
}
