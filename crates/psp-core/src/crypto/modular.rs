//! Arithmetic with a modulus, for the numbers of a signature.

/// The first word is the highest one, so the derived order is the order of the numbers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Number([u64; 3]);

impl Number {
    pub const ZERO: Self = Self([0; 3]);
    pub const ONE: Self = Self([0, 0, 1]);
    /// This limit keeps the sum of two numbers below 192 bits.
    pub const MAX_SIZE: usize = 21;

    /// The high byte is first. More than `MAX_SIZE` bytes give `None`.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut padded = [0; 24];
        let start = Self::MAX_SIZE.checked_sub(bytes.len())?;
        padded[24 - Self::MAX_SIZE + start..].copy_from_slice(bytes);
        let words = padded.as_chunks().0;
        Some(Self(std::array::from_fn(|i| u64::from_be_bytes(words[i]))))
    }

    fn is_odd(self) -> bool {
        self.0[2] & 1 != 0
    }

    /// The bits, with the highest one first.
    pub fn bits(self) -> impl Iterator<Item = bool> {
        let [high, middle, low] = self.0;
        [high, middle, low]
            .into_iter()
            .flat_map(|word| (0..64).rev().map(move |bit| word >> bit & 1 != 0))
    }

    fn half(self) -> Self {
        let [high, middle, low] = self.0;
        Self([high >> 1, high << 63 | middle >> 1, middle << 63 | low >> 1])
    }

    fn plus(self, other: Self) -> Self {
        let mut carry = false;
        self.each_word(other, |a, b| {
            let (sum, first) = a.overflowing_add(b);
            let (sum, second) = sum.overflowing_add(carry.into());
            carry = first || second;
            sum
        })
    }

    fn minus(self, other: Self) -> Self {
        let mut borrow = false;
        self.each_word(other, |a, b| {
            let (rest, first) = a.overflowing_sub(b);
            let (rest, second) = rest.overflowing_sub(borrow.into());
            borrow = first || second;
            rest
        })
    }

    /// Starts with the lowest word, because a carry goes to the next higher one.
    fn each_word(self, other: Self, mut operation: impl FnMut(u64, u64) -> u64) -> Self {
        let mut words = self.0;
        for (word, other) in words.iter_mut().zip(other.0).rev() {
            *word = operation(*word, other);
        }
        Self(words)
    }
}

/// All operations need numbers below the modulus, and they give such numbers.
#[derive(Clone, Copy)]
pub struct Modulus(Number);

impl Modulus {
    /// The inverse needs an odd modulus.
    pub fn new(number: Number) -> Option<Self> {
        (number.is_odd() && number > Number::ONE).then_some(Self(number))
    }

    pub fn number(self) -> Number {
        self.0
    }

    pub fn contains(self, number: Number) -> bool {
        number < self.0
    }

    /// Permits each number.
    pub fn reduce(self, number: Number) -> Number {
        self.multiply(Number::ONE, number)
    }

    pub fn add(self, a: Number, b: Number) -> Number {
        let sum = a.plus(b);
        if sum < self.0 { sum } else { sum.minus(self.0) }
    }

    pub fn subtract(self, a: Number, b: Number) -> Number {
        if a < b {
            a.plus(self.0).minus(b)
        } else {
            a.minus(b)
        }
    }

    /// The factor can be larger than the modulus.
    pub fn multiply(self, a: Number, factor: Number) -> Number {
        factor.bits().fold(Number::ZERO, |total, bit| {
            let double = self.add(total, total);
            if bit { self.add(double, a) } else { double }
        })
    }

    /// The binary form of the algorithm of Euclid. Zero has no inverse.
    pub fn inverse(self, number: Number) -> Option<Number> {
        let (mut a, mut b) = (number, self.0);
        // Each factor multiplied by `number` gives `a` or `b`.
        let (mut factor_a, mut factor_b) = (Number::ONE, Number::ZERO);
        while a != Number::ZERO {
            while !a.is_odd() {
                a = a.half();
                factor_a = self.half(factor_a);
            }
            if a < b {
                (a, b) = (b, a);
                (factor_a, factor_b) = (factor_b, factor_a);
            }
            a = a.minus(b);
            factor_a = self.subtract(factor_a, factor_b);
        }
        (b == Number::ONE).then_some(factor_b)
    }

    fn half(self, number: Number) -> Number {
        if number.is_odd() {
            number.plus(self.0).half()
        } else {
            number.half()
        }
    }
}
