use crate::crypto::{aes::Block, ecdsa::PublicKey};

/// How command 1 examines its input.
pub enum Signer<'a> {
    Cmac(Block),
    Ecdsa(&'a PublicKey),
}

/// The offset of a signature in each mode. See docs/hardware/kirk.md#data-layout-of-command-1
#[derive(Clone, Copy)]
pub struct Place {
    pub cmac: u32,
    pub ecdsa: u32,
}

pub const HEADER: Place = Place {
    cmac: 0x20,
    ecdsa: 0x10,
};

pub const DATA: Place = Place {
    cmac: 0x30,
    ecdsa: 0x38,
};
