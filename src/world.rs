pub const DIR: [(isize, isize); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Tile {
    #[default]
    Empty,
    Bot(u32),
    Food(u8, u8, u32),
}
pub struct World {
    pub w: usize,
    pub h: usize,
    pub tiles: Vec<Tile>,
    pub neighbors: Vec<u8>,
}
impl World {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            tiles: vec![Tile::Empty; w * h],
            neighbors: vec![0; w * h],
        }
    }
    pub fn target(&self, p: usize, d: usize, wrap_x: bool, wrap_y: bool) -> usize {
        let (dx, dy) = DIR[d % 8];
        let shift = |v: usize, delta: isize, n: usize, wrap: bool| {
            let q = v.wrapping_add_signed(delta);
            if q < n {
                q
            } else if !wrap {
                v
            } else if delta < 0 {
                n - 1
            } else {
                0
            }
        };
        shift(p % self.w, dx, self.w, wrap_x) + self.w * shift(p / self.w, dy, self.h, wrap_y)
    }
    pub fn set(&mut self, p: usize, t: Tile) {
        let prev = std::mem::replace(&mut self.tiles[p], t);
        let delta = matches!(t, Tile::Bot(_)) as i8 - matches!(prev, Tile::Bot(_)) as i8;
        if delta == 0 {
            return;
        }
        let (x, y) = (p % self.w, p / self.w);
        for j in y.saturating_sub(1)..=(y + 1).min(self.h - 1) {
            for i in x.saturating_sub(1)..=(x + 1).min(self.w - 1) {
                let q = j * self.w + i;
                if q != p {
                    self.neighbors[q] = self.neighbors[q].wrapping_add_signed(delta)
                }
            }
        }
    }
}
