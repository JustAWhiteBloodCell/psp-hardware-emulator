//! The check of an ECDSA signature, from FIPS 186. It cannot make a signature.

use super::modular::{Modulus, Number};

const PARTS: usize = 7;
pub const KEY_SIZE: usize = PARTS * Number::MAX_SIZE;
const HALF: usize = 20;
pub const SIGNATURE_SIZE: usize = 2 * HALF;

/// A curve y² = x³ + ax + b, and the public key of one signer.
pub struct PublicKey {
    curve: Curve,
    order: Modulus,
    base: Point,
    public: Point,
}

impl PublicKey {
    /// See firmware/README.md#keys for the sequence of the numbers. `None` tells that they
    /// do not agree with each other.
    pub fn parse(bytes: &[u8; KEY_SIZE]) -> Option<Self> {
        let mut numbers = [Number::ZERO; PARTS];
        for (number, bytes) in numbers.iter_mut().zip(bytes.chunks(Number::MAX_SIZE)) {
            *number = Number::from_bytes(bytes)?;
        }
        let [prime, a, order, base_x, base_y, public_x, public_y] = numbers;
        let field = Modulus::new(prime)?;
        let key = Self {
            curve: Curve { field, a },
            order: Modulus::new(order)?,
            base: Point {
                x: base_x,
                y: base_y,
            },
            public: Point {
                x: public_x,
                y: public_y,
            },
        };
        key.is_possible().then_some(key)
    }

    fn is_possible(&self) -> bool {
        let Self {
            curve,
            order,
            base,
            public,
        } = self;
        [curve.a, base.x, base.y, public.x, public.y]
            .into_iter()
            .all(|number| curve.field.contains(number))
            && curve.b(*base) == curve.b(*public)
            && curve.multiply(*base, order.number()).is_none()
    }

    /// The signature is `r` and then `s`.
    pub fn accepts(&self, hash: &[u8; 20], signature: &[u8; SIGNATURE_SIZE]) -> bool {
        let (r, s) = signature.split_at(HALF);
        self.examine(hash, r, s).unwrap_or(false)
    }

    /// `None` tells that a step has no answer, such as the point at infinity.
    fn examine(&self, hash: &[u8], r: &[u8], s: &[u8]) -> Option<bool> {
        let order = self.order;
        let (r, s) = (Number::from_bytes(r)?, Number::from_bytes(s)?);
        if r == Number::ZERO || !order.contains(r) || !order.contains(s) {
            return Some(false);
        }
        let inverse = order.inverse(s)?;
        let hash = Number::from_bytes(hash)?;
        let base_factor = order.multiply(inverse, hash);
        let public_factor = order.multiply(inverse, r);
        let sum = self.curve.add(
            self.curve.multiply(self.base, base_factor),
            self.curve.multiply(self.public, public_factor),
        )?;
        Some(order.reduce(sum.x) == r)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Point {
    x: Number,
    y: Number,
}

struct Curve {
    field: Modulus,
    a: Number,
}

/// In these functions, `None` is the point at infinity.
impl Curve {
    /// The value of `b` for a curve that goes through this point.
    fn b(&self, Point { x, y }: Point) -> Number {
        let field = self.field;
        let slope_part = field.add(field.multiply(x, x), self.a);
        field.subtract(field.multiply(y, y), field.multiply(slope_part, x))
    }

    fn add(&self, left: Option<Point>, right: Option<Point>) -> Option<Point> {
        let (Some(left), Some(right)) = (left, right) else {
            return left.or(right);
        };
        let field = self.field;
        let (rise, run) = if left == right {
            let square = field.multiply(left.x, left.x);
            let triple = field.add(field.add(square, square), square);
            (field.add(triple, self.a), field.add(left.y, left.y))
        } else {
            (
                field.subtract(right.y, left.y),
                field.subtract(right.x, left.x),
            )
        };
        // The line is vertical if `run` is 0. Then the sum is the point at infinity.
        let slope = field.multiply(rise, field.inverse(run)?);
        let x = field.subtract(field.multiply(slope, slope), field.add(left.x, right.x));
        let y = field.subtract(field.multiply(slope, field.subtract(left.x, x)), left.y);
        Some(Point { x, y })
    }

    fn multiply(&self, point: Point, factor: Number) -> Option<Point> {
        factor.bits().fold(None, |total, bit| {
            let double = self.add(total, total);
            if bit {
                self.add(double, Some(point))
            } else {
                double
            }
        })
    }
}
