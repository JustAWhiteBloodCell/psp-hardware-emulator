//! AES-128 from FIPS 197. It is simple, not fast, and not safe against timing attacks.

pub const BLOCK_SIZE: usize = 16;
pub type Block = [u8; BLOCK_SIZE];

const ROUNDS: usize = 10;
const S_BOX: [u8; 256] = make_s_box();
const INVERSE_S_BOX: [u8; 256] = invert(&S_BOX);

pub struct Aes128 {
    round_keys: [Block; ROUNDS + 1],
}

impl Aes128 {
    pub fn new(key: &Block) -> Self {
        let mut round_keys = [*key; ROUNDS + 1];
        let mut round_constant = 1;
        for round in 1..=ROUNDS {
            round_keys[round] = next_round_key(&round_keys[round - 1], round_constant);
            round_constant = double(round_constant);
        }
        Self { round_keys }
    }

    pub fn encrypt(&self, mut block: Block) -> Block {
        let [first, middle @ .., last] = &self.round_keys;
        add_key(&mut block, first);
        for key in middle {
            block = shift_rows(block.map(|byte| S_BOX[byte as usize]));
            mix_columns(&mut block);
            add_key(&mut block, key);
        }
        block = shift_rows(block.map(|byte| S_BOX[byte as usize]));
        add_key(&mut block, last);
        block
    }

    pub fn decrypt(&self, mut block: Block) -> Block {
        let [first, middle @ .., last] = &self.round_keys;
        add_key(&mut block, last);
        block = unshift_rows(block).map(|byte| INVERSE_S_BOX[byte as usize]);
        for key in middle.iter().rev() {
            add_key(&mut block, key);
            unmix_columns(&mut block);
            block = unshift_rows(block).map(|byte| INVERSE_S_BOX[byte as usize]);
        }
        add_key(&mut block, first);
        block
    }
}

fn next_round_key(previous: &Block, round_constant: u8) -> Block {
    let mut key = *previous;
    for i in 0..4 {
        key[i] ^= S_BOX[previous[12 + (i + 1) % 4] as usize];
    }
    key[0] ^= round_constant;
    for i in 4..BLOCK_SIZE {
        key[i] ^= key[i - 4];
    }
    key
}

fn add_key(block: &mut Block, key: &Block) {
    for (byte, key) in block.iter_mut().zip(key) {
        *byte ^= key;
    }
}

/// The block has four columns of four bytes. Row `r` moves left by `r` columns.
fn shift_rows(block: Block) -> Block {
    std::array::from_fn(|i| block[(i + 4 * (i % 4)) % BLOCK_SIZE])
}

fn unshift_rows(block: Block) -> Block {
    std::array::from_fn(|i| block[(i + 12 * (i % 4)) % BLOCK_SIZE])
}

fn mix_columns(block: &mut Block) {
    for column in block.as_chunks_mut::<4>().0 {
        let all = column.iter().fold(0, |sum, byte| sum ^ byte);
        let old = *column;
        for row in 0..4 {
            column[row] ^= all ^ double(old[row] ^ old[(row + 1) % 4]);
        }
    }
}

/// This step and then `mix_columns` is the same as the inverse matrix.
fn unmix_columns(block: &mut Block) {
    for column in block.as_chunks_mut::<4>().0 {
        let even = double(double(column[0] ^ column[2]));
        let odd = double(double(column[1] ^ column[3]));
        for (row, byte) in column.iter_mut().enumerate() {
            *byte ^= if row % 2 == 0 { even } else { odd };
        }
    }
    mix_columns(block);
}

/// Multiply by 2 in the finite field of AES.
const fn double(value: u8) -> u8 {
    let reduction = if value & 0x80 == 0 { 0 } else { 0x1B };
    value << 1 ^ reduction
}

/// `power` goes through all values that are not zero, and `inverse` is always its inverse.
const fn make_s_box() -> [u8; 256] {
    let mut table = [0x63; 256];
    let (mut power, mut inverse) = (1u8, 1u8);
    loop {
        power ^= double(power);
        inverse = divide_by_3(inverse);
        table[power as usize] = 0x63
            ^ inverse
            ^ inverse.rotate_left(1)
            ^ inverse.rotate_left(2)
            ^ inverse.rotate_left(3)
            ^ inverse.rotate_left(4);
        if power == 1 {
            return table;
        }
    }
}

const fn divide_by_3(mut value: u8) -> u8 {
    value ^= value << 1;
    value ^= value << 2;
    value ^= value << 4;
    if value & 0x80 == 0 {
        value
    } else {
        value ^ 0x09
    }
}

const fn invert(table: &[u8; 256]) -> [u8; 256] {
    let mut inverse = [0; 256];
    let mut i = 0;
    while i < 256 {
        inverse[table[i] as usize] = i as u8;
        i += 1;
    }
    inverse
}
