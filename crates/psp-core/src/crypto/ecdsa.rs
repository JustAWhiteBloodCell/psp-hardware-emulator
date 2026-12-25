//! The check of an ECDSA signature, from FIPS 186. It cannot make a signature.

use super::modular::{Modulus, Number};

const HALF: usize = 20;
pub const SIGNATURE_SIZE: usize = 2 * HALF;
pub const POINT_SIZE: usize = 2 * HALF;
pub const GROUP_SIZE: usize = 5 * Number::MAX_SIZE;
pub const KEY_SIZE: usize = GROUP_SIZE + 2 * Number::MAX_SIZE;

/// A curve y² = x³ + ax + b, its base point and the order of this point.
#[derive(Clone, Copy)]
pub struct Group {
    curve: Curve,
    order: Modulus,
    base: Point,
}

/// The public key of one signer.
pub struct PublicKey {
    group: Group,
    public: Point,
}

impl Group {
    /// The numbers are the prime, `a`, the order and the base point. `None` tells that they do
    /// not agree with each other.
    pub fn parse(bytes: &[u8; GROUP_SIZE]) -> Option<Self> {
        let [prime, a, order, x, y] = numbers(bytes)?;
        let field = Modulus::new(prime)?;
        let group = Self {
            curve: Curve { field, a },
            order: Modulus::new(order)?,
            base: Point { x, y },
        };
        group.is_possible().then_some(group)
    }

    fn is_possible(&self) -> bool {
        let Self { curve, order, base } = self;
        curve.field.contains(curve.a)
            && curve.permits(*base)
            && curve.multiply(*base, order.number()).is_none()
    }

    /// The point is `x` and then `y`. `None` tells that it is not on the curve.
    pub fn public_key(&self, point: &[u8; POINT_SIZE]) -> Option<PublicKey> {
        let (x, y) = point.split_at(HALF);
        self.with_public(Point {
            x: Number::from_bytes(x)?,
            y: Number::from_bytes(y)?,
        })
    }

    fn with_public(self, public: Point) -> Option<PublicKey> {
        let Self { curve, base, .. } = self;
        let is_on_curve = curve.permits(public) && curve.b(public) == curve.b(base);
        is_on_curve.then_some(PublicKey {
            group: self,
            public,
        })
    }
}

fn numbers<const N: usize>(bytes: &[u8]) -> Option<[Number; N]> {
    let mut numbers = [Number::ZERO; N];
    for (number, bytes) in numbers.iter_mut().zip(bytes.chunks(Number::MAX_SIZE)) {
        *number = Number::from_bytes(bytes)?;
    }
    Some(numbers)
}

impl PublicKey {
    /// See firmware/README.md#keys for the sequence of the numbers. `None` tells that they
    /// do not agree with each other.
    pub fn parse(bytes: &[u8; KEY_SIZE]) -> Option<Self> {
        let (group, public) = bytes.split_first_chunk()?;
        let [x, y] = numbers(public)?;
        Group::parse(group)?.with_public(Point { x, y })
    }

    /// The signature is `r` and then `s`.
    pub fn accepts(&self, hash: &[u8; 20], signature: &[u8; SIGNATURE_SIZE]) -> bool {
        let (r, s) = signature.split_at(HALF);
        self.examine(hash, r, s).unwrap_or(false)
    }

    /// `None` tells that a step has no answer, such as the point at infinity.
    fn examine(&self, hash: &[u8], r: &[u8], s: &[u8]) -> Option<bool> {
        let Group { curve, order, base } = self.group;
        let (r, s) = (Number::from_bytes(r)?, Number::from_bytes(s)?);
        if r == Number::ZERO || !order.contains(r) || !order.contains(s) {
            return Some(false);
        }
        let inverse = order.inverse(s)?;
        let hash = Number::from_bytes(hash)?;
        let base_factor = order.multiply(inverse, hash);
        let public_factor = order.multiply(inverse, r);
        let sum = curve.add(
            curve.multiply(base, base_factor),
            curve.multiply(self.public, public_factor),
        )?;
        Some(order.reduce(sum.x) == r)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Point {
    x: Number,
    y: Number,
}

#[derive(Clone, Copy)]
struct Curve {
    field: Modulus,
    a: Number,
}

/// In these functions, `None` is the point at infinity.
impl Curve {
    /// This examines only the size of the two numbers.
    fn permits(&self, Point { x, y }: Point) -> bool {
        self.field.contains(x) && self.field.contains(y)
    }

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
