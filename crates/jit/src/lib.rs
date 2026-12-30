//! Runs frequent code of the main CPU as machine code of the host. See docs/jit.md

mod block;
mod calculation;
mod compiler;
mod context;
mod emitter;
mod host;
mod links;
mod runner;

pub use host::Unavailable;
pub use runner::{Counts, Runner};
