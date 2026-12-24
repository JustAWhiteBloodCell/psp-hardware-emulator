/// The 32 general registers, and the result registers of the multiplier.
#[derive(Default)]
pub(super) struct Registers {
    general: [u32; 32],
    pub hi: u32,
    pub lo: u32,
}

impl Registers {
    pub fn get(&self, number: usize) -> u32 {
        self.general[number]
    }

    pub fn set(&mut self, number: usize, value: u32) {
        if number != 0 {
            self.general[number] = value;
        }
    }
}
