/// The PSP has two CPUs of the same type. See docs/hardware/media-engine.md
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    Main,
    MediaEngine,
}
