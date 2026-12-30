//! Runs frequent code of the main CPU as machine code of the host. See docs/jit.md

mod block;
mod calculation;
mod context;
mod emitter;
mod host;
mod links;

pub use host::Unavailable;
