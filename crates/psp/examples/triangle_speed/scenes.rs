//! Invented triangles on a screen with 480 x 272 pixels.

pub const WIDTH: u16 = 480;
pub const HEIGHT: u16 = 272;

/// X and Y in pixels.
type Point = [u16; 2];

#[derive(Clone, Copy, Debug)]
pub enum Scene {
    /// Layers of a net. The triangles of one layer have only edges in common.
    Nets { layers: u16 },
    /// Triangles of approximately 20 pixels at random places.
    Small,
}

impl Scene {
    pub fn name(self) -> String {
        match self {
            Self::Nets { layers } => format!("nets, layers: {layers}"),
            Self::Small => "small, random".into(),
        }
    }

    /// The corners of approximately `count` triangles.
    pub fn corners(self, count: u16) -> Vec<Point> {
        match self {
            Self::Nets { layers } => net((count / layers / 2).max(1)).repeat(layers.into()),
            Self::Small => {
                let mut random = Random(7);
                (0..count).flat_map(|_| random.triangle()).collect()
            }
        }
    }
}

/// A net over the full screen. Each square has two triangles.
fn net(squares: u16) -> Vec<Point> {
    let rows = (u32::from(squares) * u32::from(HEIGHT) / u32::from(WIDTH)).isqrt() as u16;
    let rows = rows.max(1);
    let columns = squares / rows;
    let part = |at: u16, count: u16, size: u16| {
        (u32::from(at) * u32::from(size) / u32::from(count)) as u16
    };
    let corner = |x, y| [part(x, columns, WIDTH), part(y, rows, HEIGHT)];
    let squares = (0..rows).flat_map(|y| (0..columns).map(move |x| (x, y)));
    squares
        .flat_map(|(x, y)| {
            let [right, below] = [corner(x + 1, y), corner(x, y + 1)];
            [
                corner(x, y),
                right,
                below,
                right,
                below,
                corner(x + 1, y + 1),
            ]
        })
        .collect()
}

pub struct Random(pub u32);

impl Random {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, end: u16) -> u16 {
        ((self.next() >> 8) % u32::from(end)) as u16
    }

    fn triangle(&mut self) -> [Point; 3] {
        let place = [WIDTH, HEIGHT].map(|end| self.below(end - 20));
        [(); 3].map(|()| place.map(|at| at + self.below(20)))
    }
}
